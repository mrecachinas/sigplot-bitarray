use js_sys::{
    ArrayBuffer, Object, RangeError, Reflect, TypeError, Uint8Array, WebAssembly::Memory,
};
use wasm_bindgen::prelude::*;

// wasm32 integer parameters wrap JS numbers before we can check them, so
// exported functions take f64 and convert it here.
fn checked_integer(value: f64, max: u64, name: &str) -> Result<u64, RangeError> {
    let integer = value as u64;
    if integer > max || integer as f64 != value {
        return Err(RangeError::new(&format!(
            "{name} must be an integer between 0 and {max}"
        )));
    }
    Ok(integer)
}

fn checked_size(value: f64, name: &str) -> Result<usize, RangeError> {
    checked_integer(value, u32::MAX.into(), name).map(|size| size as usize)
}

fn is_attached_array_buffer(buffer: &ArrayBuffer) -> bool {
    buffer.is_instance_of::<ArrayBuffer>() && !buffer.detached()
}

fn is_own_memory(buffer: &ArrayBuffer) -> bool {
    let memory = wasm_bindgen::memory().unchecked_into::<Memory>();
    Object::is(buffer, &memory.buffer())
}

// A trap inside a method would leave its object borrowed, and so impossible to
// free. Report allocation failure as an exception instead.
fn zeroed(len: usize) -> Result<Vec<u8>, RangeError> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(len)
        .map_err(|_| RangeError::new(&format!("Could not allocate {len} bytes")))?;
    bytes.resize(len, 0);
    Ok(bytes)
}

fn copy_bytes(source: &Uint8Array) -> Result<Vec<u8>, RangeError> {
    let mut bytes = zeroed(source.length() as usize)?;
    source.copy_to(&mut bytes);
    Ok(bytes)
}

/// Packed bits in WebAssembly memory, most significant bit first.
#[wasm_bindgen]
pub struct BitArray {
    bytes: Vec<u8>,
    bit_len: usize,
}

#[wasm_bindgen]
impl BitArray {
    /// Copies whole bytes starting at byte `offset`, rounding `length` in
    /// bits down to a multiple of eight and stopping at the end of `buf`.
    pub fn new_with_offset_and_length(
        buf: ArrayBuffer,
        offset: f64,
        length: f64,
    ) -> Result<BitArray, JsValue> {
        let length = checked_size(length, "length")?;
        Self::copy_from(&buf, offset, length / 8 * 8)
    }

    /// Copies up to `length` bits from byte `offset`, including a partial
    /// final byte and stopping at the end of `buf`.
    pub fn new_with_offset_and_exact_length(
        buf: ArrayBuffer,
        offset: f64,
        length: f64,
    ) -> Result<BitArray, JsValue> {
        let length = checked_size(length, "length")?;
        Self::copy_from(&buf, offset, length)
    }

    /// Creates a zero-filled BitArray with `length` bits, rounded down
    /// to a multiple of eight.
    pub fn new_with_length(length: f64) -> Result<BitArray, RangeError> {
        Self::zero_filled(checked_size(length, "length")? / 8 * 8)
    }

    /// Creates a zero-filled BitArray with exactly `length` bits.
    pub fn new_with_exact_length(length: f64) -> Result<BitArray, RangeError> {
        Self::zero_filled(checked_size(length, "length")?)
    }

    /// Number of bits.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.bit_len
    }

    /// Number of bytes used to store the bits.
    #[wasm_bindgen(getter)]
    pub fn byte_length(&self) -> usize {
        self.bytes.len()
    }

    /// Returns the bit at `idx`, or zero if `idx` is not an integer inside
    /// the array.
    pub fn get_bit(&self, idx: f64) -> u8 {
        match self.index(idx) {
            Some(idx) => (self.bytes[idx / 8] >> (7 - idx % 8)) & 1,
            None => 0,
        }
    }

    /// Clears bit `idx` if `val` is zero or NaN and sets it otherwise. Has no
    /// effect if `idx` is not an integer inside the array.
    pub fn set_bit(&mut self, idx: f64, val: f64) {
        let Some(idx) = self.index(idx) else {
            return;
        };
        let byte = &mut self.bytes[idx / 8];
        let mask = 0x80 >> (idx % 8);
        if val == 0.0 || val.is_nan() {
            *byte &= !mask;
        } else {
            *byte |= mask;
        }
    }

    /// Writes one bit per input byte starting at bit zero, leaving the
    /// remaining bits unchanged. Excess input is ignored.
    // A `&mut` slice would make wasm-bindgen copy the bytes back over the
    // caller's array, corrupting any typed array with wider elements.
    pub fn set(&mut self, array: &[u8]) {
        let input = &array[..array.len().min(self.bit_len)];
        for (byte, bits) in self.bytes.iter_mut().zip(input.chunks(8)) {
            let packed = bits
                .iter()
                .fold(0u8, |value, &bit| (value << 1) | u8::from(bit != 0));
            // A partial write replaces only the high bits of the last byte.
            let keep = 8 - bits.len();
            *byte = (packed << keep) | (*byte & ((1 << keep) - 1));
        }
    }

    /// Copies bits from `start` (inclusive) to `stop` (exclusive), one byte
    /// per bit. Both are clamped to the array; empty or reversed ranges
    /// return an empty array. Throws RangeError if the result does not fit
    /// in memory.
    pub fn subarray(&self, start: f64, stop: f64) -> Result<Vec<u8>, RangeError> {
        // Float casts saturate, so only the upper bound needs clamping.
        let stop = (stop as usize).min(self.bit_len);
        let start = (start as usize).min(stop);
        unpack(&self.bytes, start, stop)
    }
}

impl BitArray {
    fn copy_from(buf: &ArrayBuffer, offset: f64, length: usize) -> Result<BitArray, JsValue> {
        let offset = checked_size(offset, "offset")?;
        if !is_attached_array_buffer(buf) {
            return Err(TypeError::new("Expected an attached ArrayBuffer").into());
        }
        let start = offset as u32;
        let end = offset.saturating_add(length.div_ceil(8)) as u32;
        // Allocating the copy can grow our own memory and detach its buffer.
        let source = if is_own_memory(buf) {
            Uint8Array::new(&buf.slice_with_end(start, end))
        } else {
            Uint8Array::new(buf).subarray(start, end)
        };
        let bytes = copy_bytes(&source)?;
        let bit_len = length.min(bytes.len().saturating_mul(8));
        Ok(Self { bytes, bit_len })
    }

    fn zero_filled(bit_len: usize) -> Result<BitArray, RangeError> {
        let bytes = zeroed(bit_len.div_ceil(8))?;
        Ok(Self { bytes, bit_len })
    }

    fn index(&self, idx: f64) -> Option<usize> {
        let index = idx as usize;
        (index < self.bit_len && index as f64 == idx).then_some(index)
    }
}

// Spreads a byte into eight 0/1 bytes, most significant bit first. The
// multiplication puts bit 7 - n at the top of byte n; the shift and mask
// isolate it.
fn spread(byte: u8) -> [u8; 8] {
    let copies = u64::from(byte).wrapping_mul(0x8040_2010_0804_0201);
    ((copies >> 7) & 0x0101_0101_0101_0101).to_le_bytes()
}

fn unpack(bytes: &[u8], start: usize, stop: usize) -> Result<Vec<u8>, RangeError> {
    // Unpack every byte the range touches, then trim the bits outside it.
    // Fixed-size writes keep this several times faster than going bit by bit.
    let bytes = &bytes[start / 8..stop.div_ceil(8)];
    let mut bits = zeroed(bytes.len().saturating_mul(8))?;
    for (out, &byte) in bits.as_chunks_mut().0.iter_mut().zip(bytes) {
        *out = spread(byte);
    }
    let first = start % 8;
    bits.truncate(first + (stop - start));
    bits.drain(..first);
    Ok(bits)
}

const MAX_WINDOW_BITS: u64 = 1 << 20;

/// A read-only, MSB-first view of packed bits in a JavaScript ArrayBuffer.
#[wasm_bindgen]
pub struct BitArrayView {
    bytes: Uint8Array,
    bit_len: u64,
}

impl BitArrayView {
    fn checked_index(&self, value: f64, name: &str) -> Result<u64, RangeError> {
        checked_integer(value, self.bit_len, name)
    }

    fn check_buffer(&self) -> Result<(), RangeError> {
        if self.bytes.length() != self.byte_length() {
            return Err(RangeError::new("ArrayBuffer was detached"));
        }
        Ok(())
    }
}

#[wasm_bindgen]
impl BitArrayView {
    /// Retains a fixed-length ArrayBuffer without copying its contents into WASM.
    #[wasm_bindgen(constructor)]
    pub fn new(buffer: ArrayBuffer) -> Result<BitArrayView, JsValue> {
        if !is_attached_array_buffer(&buffer) || buffer.resizable() {
            return Err(TypeError::new("Expected an attached, fixed-length ArrayBuffer").into());
        }
        // Any allocation can grow our own memory, which detaches its buffer.
        if is_own_memory(&buffer) {
            return Err(TypeError::new("Cannot view this module's own memory").into());
        }
        let bytes = Uint8Array::new(&buffer);
        // Uint8Array::length() would narrow to u32 before the range check.
        let length = Reflect::get(&bytes, &"length".into())?
            .as_f64()
            .ok_or_else(|| TypeError::new("Expected a numeric buffer length"))?;
        let byte_length = checked_size(length, "buffer byte length")?;
        Ok(Self {
            bytes,
            bit_len: byte_length as u64 * 8,
        })
    }

    /// Number of bits, including indices beyond the wasm32 range.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        self.bit_len as f64
    }

    #[wasm_bindgen(getter)]
    pub fn byte_length(&self) -> u32 {
        (self.bit_len / 8) as u32
    }

    /// Reads one bit, throwing RangeError for an invalid index.
    pub fn get_bit(&self, idx: f64) -> Result<u8, RangeError> {
        let idx = self.checked_index(idx, "idx")?;
        if idx == self.bit_len {
            return Err(RangeError::new("idx must be less than length"));
        }
        self.check_buffer()?;
        Ok((self.bytes.get_index((idx / 8) as u32) >> (7 - idx % 8)) & 1)
    }

    /// Copies [start, stop) into a Uint8Array, at most 1,048,576 bits per call.
    pub fn subarray(&self, start: f64, stop: f64) -> Result<Vec<u8>, RangeError> {
        let start = self.checked_index(start, "start")?;
        let stop = self.checked_index(stop, "stop")?;
        if start > stop {
            return Err(RangeError::new("start must not exceed stop"));
        }
        if stop - start > MAX_WINDOW_BITS {
            return Err(RangeError::new("Window exceeds 1048576 bits"));
        }
        self.check_buffer()?;
        if start == stop {
            return Ok(Vec::new());
        }
        // Only byte offsets and window-relative bit indices fit in wasm32.
        let bytes = copy_bytes(
            &self
                .bytes
                .subarray((start / 8) as u32, stop.div_ceil(8) as u32),
        )?;
        let first = (start % 8) as usize;
        unpack(&bytes, first, first + (stop - start) as usize)
    }
}

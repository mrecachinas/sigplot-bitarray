use js_sys::{ArrayBuffer, Number, RangeError, Reflect, TypeError, Uint8Array};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct BitArray {
    bytes: Vec<u8>,
    // The public length fields remain writable for compatibility.
    bit_len: usize,
    pub length: usize,
    pub byte_length: usize,
}

impl BitArray {
    fn from_bytes(bytes: Vec<u8>, requested_bits: usize) -> Self {
        #[cfg(all(target_arch = "wasm32", feature = "console_error_panic_hook"))]
        console_error_panic_hook::set_once();

        let byte_length = bytes.len();
        let bit_len = requested_bits.min(byte_length.saturating_mul(8));
        Self {
            bytes,
            bit_len,
            length: bit_len,
            byte_length,
        }
    }

    /// Copies whole bytes from an `ArrayBuffer`, starting at a byte offset.
    ///
    /// `length` is in bits, rounded down to a multiple of eight. The copy
    /// stops at the end of `buf`. Bit zero is the first byte's high bit.
    pub fn new_with_offset_and_length(buf: ArrayBuffer, offset: usize, length: usize) -> BitArray {
        Self::new_with_offset_and_exact_length(buf, offset, length / 8 * 8)
    }

    /// Copies up to `length` bits from byte `offset`, including any partial
    /// final byte. Bits past the end of `buf` are not included.
    pub fn new_with_offset_and_exact_length(
        buf: ArrayBuffer,
        offset: usize,
        length: usize,
    ) -> BitArray {
        let end = offset.saturating_add(length.div_ceil(8)) as u32;
        let memory = wasm_bindgen::memory().unchecked_into::<js_sys::WebAssembly::Memory>();
        // Allocating the Vec can grow our own memory and detach its current buffer.
        let bytes = if js_sys::Object::is(&buf, &memory.buffer()) {
            Uint8Array::new(&buf.slice_with_end(offset as u32, end))
        } else {
            Uint8Array::new(&buf).subarray(offset as u32, end)
        };
        Self::from_bytes(bytes.to_vec(), length)
    }

    /// Creates a zero-filled BitArray with `length` bits, rounded down
    /// to a multiple of eight.
    pub fn new_with_length(length: usize) -> BitArray {
        Self::new_with_exact_length(length / 8 * 8)
    }

    /// Creates a zero-filled BitArray with exactly `length` bits.
    pub fn new_with_exact_length(length: usize) -> BitArray {
        Self::from_bytes(vec![0; length.div_ceil(8)], length)
    }
}

// A wasm32 usize parameter would wrap the JS number before we could check it.
fn checked_size(value: f64, name: &str) -> Result<usize, RangeError> {
    if !(0.0..=f64::from(u32::MAX)).contains(&value) || value.trunc() != value {
        return Err(RangeError::new(&format!(
            "{name} must be an integer between 0 and 4294967295"
        )));
    }
    Ok(value as usize)
}

#[wasm_bindgen]
impl BitArray {
    /// Copies whole bytes starting at byte `offset`, rounding `length` in
    /// bits down to a multiple of eight and stopping at the end of `buf`.
    #[wasm_bindgen(js_name = new_with_offset_and_length)]
    pub fn js_new_with_offset_and_length(
        buf: ArrayBuffer,
        offset: f64,
        length: f64,
    ) -> Result<BitArray, RangeError> {
        Ok(Self::new_with_offset_and_length(
            buf,
            checked_size(offset, "offset")?,
            checked_size(length, "length")?,
        ))
    }

    /// Copies up to `length` bits from byte `offset`, including a partial
    /// final byte and stopping at the end of `buf`.
    #[wasm_bindgen(js_name = new_with_offset_and_exact_length)]
    pub fn js_new_with_offset_and_exact_length(
        buf: ArrayBuffer,
        offset: f64,
        length: f64,
    ) -> Result<BitArray, RangeError> {
        Ok(Self::new_with_offset_and_exact_length(
            buf,
            checked_size(offset, "offset")?,
            checked_size(length, "length")?,
        ))
    }

    /// Creates a zero-filled BitArray with `length` bits, rounded down
    /// to a multiple of eight.
    #[wasm_bindgen(js_name = new_with_length)]
    pub fn js_new_with_length(length: f64) -> Result<BitArray, RangeError> {
        Ok(Self::new_with_length(checked_size(length, "length")?))
    }

    /// Creates a zero-filled BitArray with exactly `length` bits.
    #[wasm_bindgen(js_name = new_with_exact_length)]
    pub fn js_new_with_exact_length(length: f64) -> Result<BitArray, RangeError> {
        Ok(Self::new_with_exact_length(checked_size(length, "length")?))
    }

    /// Returns the bit at `idx`, or zero outside the array.
    pub fn get_bit(&self, idx: usize) -> u8 {
        if idx >= self.bit_len {
            return 0;
        }
        (self.bytes[idx / 8] >> (7 - idx % 8)) & 1
    }

    /// Clears bit `idx` for zero and sets it for any nonzero `val`.
    /// Writes outside the array have no effect.
    pub fn set_bit(&mut self, idx: usize, val: u8) {
        if idx >= self.bit_len {
            return;
        }
        let byte = &mut self.bytes[idx / 8];
        let mask = 0x80 >> (idx % 8);
        if val != 0 {
            *byte |= mask;
        } else {
            *byte &= !mask;
        }
    }

    /// Writes one bit per input byte starting at bit zero, leaving the
    /// remaining bits unchanged. Excess input is ignored.
    pub fn set(&mut self, array: &mut [u8]) {
        let input = &array[..array.len().min(self.bit_len)];
        for (byte, bits) in self.bytes.iter_mut().zip(input.chunks(8)) {
            let packed = bits
                .iter()
                .fold(0u8, |value, &bit| (value << 1) | u8::from(bit != 0));
            // A partial write replaces only the high bits of the last byte.
            let keep = 8 - bits.len();
            *byte = (packed << keep) | (*byte & ((1 << keep) - 1));
        }
        self.length = self.bit_len;
        self.byte_length = self.bytes.len();
    }

    /// Copies bits from `start` (inclusive) to `stop` (exclusive), one
    /// byte per bit. `stop` is capped at `length`; empty or reversed
    /// ranges return an empty array.
    pub fn subarray(&self, start: usize, stop: usize) -> Vec<u8> {
        let stop = stop.min(self.length).min(self.bit_len);
        if start >= stop {
            return Vec::new();
        }
        unpack(&self.bytes, start, stop)
    }
}

fn unpack(bytes: &[u8], start: usize, stop: usize) -> Vec<u8> {
    let mut bits = Vec::with_capacity(stop - start);
    for (index, &byte) in bytes[..stop.div_ceil(8)].iter().enumerate().skip(start / 8) {
        let base = index * 8;
        let first = start.saturating_sub(base);
        let end = (stop - base).min(8);
        bits.extend((first..end).map(|bit| (byte >> (7 - bit)) & 1));
    }
    bits
}

const MAX_WINDOW_BITS: u64 = 1 << 20;

/// A read-only, MSB-first view of packed bits in a JavaScript ArrayBuffer.
#[wasm_bindgen]
pub struct BitArrayView {
    bytes: Uint8Array,
    bit_len: u64,
}

impl BitArrayView {
    fn checked_index(&self, value: Number, name: &str) -> Result<u64, RangeError> {
        // Even the largest supported buffer has fewer than 2^35 bits, so
        // every integer in this range is exactly representable in JS.
        match value.as_f64() {
            Some(n) if (0.0..=self.length()).contains(&n) && n.trunc() == n => Ok(n as u64),
            _ => Err(RangeError::new(&format!(
                "{name} must be an integer between 0 and {}",
                self.bit_len
            ))),
        }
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
        if !buffer.is_instance_of::<ArrayBuffer>() || buffer.detached() || buffer.resizable() {
            return Err(TypeError::new("Expected an attached, fixed-length ArrayBuffer").into());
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
    pub fn get_bit(&self, idx: Number) -> Result<u8, RangeError> {
        let idx = self.checked_index(idx, "idx")?;
        if idx == self.bit_len {
            return Err(RangeError::new("idx must be less than length"));
        }
        self.check_buffer()?;
        Ok((self.bytes.get_index((idx / 8) as u32) >> (7 - idx % 8)) & 1)
    }

    /// Copies [start, stop) into a Uint8Array, at most 1,048,576 bits per call.
    pub fn subarray(&self, start: Number, stop: Number) -> Result<Vec<u8>, RangeError> {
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
        let bytes = self
            .bytes
            .subarray((start / 8) as u32, stop.div_ceil(8) as u32)
            .to_vec();
        let first = (start % 8) as usize;
        Ok(unpack(&bytes, first, first + (stop - start) as usize))
    }
}

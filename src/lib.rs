use js_sys::{ArrayBuffer, RangeError, Uint8Array};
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
        let end = offset.saturating_add(length.div_ceil(8));
        let bytes = Uint8Array::new(&buf)
            .subarray(offset as u32, end as u32)
            .to_vec();
        Self::from_bytes(bytes, length)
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
        let mut bits = Vec::with_capacity(stop - start);
        let bytes = &self.bytes[..stop.div_ceil(8)];
        for (index, &byte) in bytes.iter().enumerate().skip(start / 8) {
            let base = index * 8;
            let first = start.saturating_sub(base);
            let end = (stop - base).min(8);
            bits.extend((first..end).map(|bit| (byte >> (7 - bit)) & 1));
        }
        bits
    }
}

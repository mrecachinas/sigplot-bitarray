//! Test suite for the Web and headless browsers.

#![cfg(target_arch = "wasm32")]

use js_sys::{ArrayBuffer, Uint8Array};
use sigplot_bitarray::{BitArray, BitArrayView};
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn test_new_with_length() {
    let arr = BitArray::new_with_length(256);
    assert_eq!(arr.length, 256);
    assert_eq!(arr.byte_length, 32);
}

#[wasm_bindgen_test]
fn constructors_keep_only_complete_bytes() {
    let source = Uint8Array::new_with_length(2);
    for (requested, expected) in [(0, 0), (7, 0), (9, 8), (15, 8), (16, 16)] {
        for arr in [
            BitArray::new_with_length(requested),
            BitArray::new_with_offset_and_length(source.buffer(), 0, requested),
        ] {
            assert_eq!(arr.length, expected, "requested {} bits", requested);
            assert_eq!(arr.byte_length, expected / 8);
            assert_eq!(arr.subarray(0, requested), vec![0; expected]);
        }
    }
}

#[wasm_bindgen_test]
fn exact_lengths_keep_the_last_bit_but_hide_padding() {
    for (length, bytes) in [(0, 0), (1, 1), (7, 1), (8, 1), (9, 2), (17, 3)] {
        let mut arr = BitArray::new_with_exact_length(length);
        assert_eq!((arr.length, arr.byte_length), (length, bytes));
        assert_eq!(arr.subarray(0, usize::MAX), vec![0; length]);
        if length > 0 {
            arr.set_bit(length - 1, 1);
            assert_eq!(arr.get_bit(length - 1), 1);
        }
        arr.set_bit(length, 1);
        assert_eq!(arr.get_bit(length), 0);
        arr.set(&mut [1; 20]);
        assert_eq!(arr.subarray(0, usize::MAX), vec![1; length]);
        assert_eq!((arr.length, arr.byte_length), (length, bytes));
    }
}

#[wasm_bindgen_test]
fn exact_offset_copy_hides_trailing_bits_and_clamps_to_source() {
    let source = Uint8Array::from(&[0, 0x01, 0xff][..]);
    let arr = BitArray::new_with_offset_and_exact_length(source.buffer(), 1, 9);
    assert_eq!((arr.length, arr.byte_length), (9, 2));
    assert_eq!(arr.subarray(6, 16), [0, 1, 1]);
    assert_eq!(arr.get_bit(9), 0);

    let tail = BitArray::new_with_offset_and_exact_length(source.buffer(), 2, usize::MAX);
    assert_eq!((tail.length, tail.byte_length), (8, 1));
    assert_eq!(tail.subarray(0, 9), [1; 8]);
}

#[wasm_bindgen_test]
fn offset_is_in_bytes_and_bits_are_most_significant_first() {
    let source = Uint8Array::from(&[0xff, 0x96, 0x41, 0xff][..]);
    let arr = BitArray::new_with_offset_and_length(source.buffer(), 1, 16);
    assert_eq!((arr.length, arr.byte_length), (16, 2));
    assert_eq!(
        arr.subarray(0, 16),
        [1, 0, 0, 1, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1]
    );
}

#[wasm_bindgen_test]
fn offset_constructor_copies_instead_of_sharing_storage() {
    let source = Uint8Array::from(&[0, 0x80][..]);
    let mut arr = BitArray::new_with_offset_and_length(source.buffer(), 1, 8);
    source.set_index(1, 0);
    assert_eq!(arr.get_bit(0), 1);
    arr.set_bit(7, 1);
    assert_eq!(source.get_index(1), 0);
}

#[wasm_bindgen_test]
fn offset_constructors_snapshot_wasm_memory_before_growth() {
    static MARKER: [u8; 1] = [0x96];
    let memory = wasm_bindgen::memory().unchecked_into::<js_sys::WebAssembly::Memory>();
    for copy in [
        BitArray::new_with_offset_and_length,
        BitArray::new_with_offset_and_exact_length,
    ] {
        let source = memory.buffer().unchecked_into::<ArrayBuffer>();
        // Copy almost the entire linear memory so the destination cannot fit without growth.
        let length = (source.byte_length() as usize - 1) * 8 - 1;
        let arr = copy(source.clone(), 1, length);
        assert_eq!(source.byte_length(), 0, "growth should detach the source");
        let start = (MARKER.as_ptr() as usize - 1) * 8;
        assert_eq!(arr.subarray(start, start + 8), [1, 0, 0, 1, 0, 1, 1, 0]);
    }
}

#[wasm_bindgen_test]
fn offset_constructor_clamps_to_available_bytes() {
    let source = Uint8Array::from(&[0, 0xff][..]);
    let tail = BitArray::new_with_offset_and_length(source.buffer(), 1, 24);
    assert_eq!((tail.length, tail.byte_length), (8, 1));
    assert_eq!(tail.subarray(0, 24), [1; 8]);

    for offset in [2, 3, usize::MAX] {
        let past_end = BitArray::new_with_offset_and_length(source.buffer(), offset, 8);
        assert_eq!((past_end.length, past_end.byte_length), (0, 0));
        assert!(past_end.subarray(0, 8).is_empty());
    }
}

#[wasm_bindgen_test]
fn out_of_bounds_reads_are_zero_and_writes_are_ignored() {
    let mut arr = BitArray::new_with_length(8);
    arr.set(&mut [1, 0, 0, 0, 0, 0, 0, 1, 1]);
    for index in [8, 9, usize::MAX] {
        arr.set_bit(index, 1);
        assert_eq!(arr.get_bit(index), 0);
    }
    assert_eq!(arr.subarray(0, usize::MAX), [1, 0, 0, 0, 0, 0, 0, 1]);
}

#[wasm_bindgen_test]
fn test_get_bit_empty() {
    let arr = BitArray::new_with_length(32);
    assert_eq!(arr.get_bit(0), 0);
}

#[wasm_bindgen_test]
fn test_set_bit_get_bit() {
    let mut arr = BitArray::new_with_length(32);
    arr.set_bit(0, 1);
    arr.set_bit(1, 0);
    arr.set_bit(2, 1);
    arr.set_bit(3, 1);
    assert_eq!(arr.get_bit(0), 1);
    assert_eq!(arr.get_bit(1), 0);
    assert_eq!(arr.get_bit(2), 1);
    assert_eq!(arr.get_bit(3), 1);
}

#[wasm_bindgen_test]
fn writes_across_byte_boundary_preserve_neighboring_bits() {
    let source = Uint8Array::from(&[0xff, 0x40][..]);
    let mut arr = BitArray::new_with_offset_and_length(source.buffer(), 0, 16);
    arr.set_bit(7, 0);
    arr.set_bit(8, 1);
    arr.set_bit(15, 255);
    assert_eq!(arr.subarray(0, 8), [1, 1, 1, 1, 1, 1, 1, 0]);
    assert_eq!(arr.subarray(8, 16), [1, 1, 0, 0, 0, 0, 0, 1]);
}

#[wasm_bindgen_test]
fn test_set() {
    let mut arr = BitArray::new_with_length(32);
    arr.set(&mut [1, 0, 1, 1]);
    assert_eq!(arr.get_bit(0), 1);
    assert_eq!(arr.get_bit(1), 0);
    assert_eq!(arr.get_bit(2), 1);
    assert_eq!(arr.get_bit(3), 1);
}

#[wasm_bindgen_test]
fn set_overwrites_only_the_supplied_prefix() {
    let mut arr = BitArray::new_with_length(16);
    arr.set(&mut [1; 16]);
    arr.set(&mut [0, 2, 0, 1, 0, 0, 0, 1, 0]);
    arr.set(&mut []);
    assert_eq!(arr.subarray(0, 8), [0, 1, 0, 1, 0, 0, 0, 1]);
    assert_eq!(arr.subarray(8, 16), [0, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!((arr.length, arr.byte_length), (16, 2));
}

#[wasm_bindgen_test]
fn bulk_operations_match_individual_bits_for_unaligned_ranges() {
    let mut input = [1, 0, 2, 0, 0, 1, 1, 0, 1, 0, 255, 1, 0, 0, 0, 1, 0, 1, 0];
    let expected = input.map(|value| u8::from(value != 0));
    let mut arr = BitArray::new_with_exact_length(input.len());
    for count in 0..=input.len() {
        arr.set(&mut [1; 19]);
        arr.set(&mut input[..count]);
        for (i, &bit) in expected.iter().enumerate() {
            assert_eq!(arr.get_bit(i), if i < count { bit } else { 1 });
        }
    }
    for start in 0..=input.len() {
        for stop in start..=input.len() {
            assert_eq!(arr.subarray(start, stop), expected[start..stop]);
        }
    }
}

#[wasm_bindgen_test]
fn test_subarray() {
    let mut arr = BitArray::new_with_length(32);
    arr.set(&mut [1, 0, 1, 1]);
    let result = arr.subarray(0, 2);
    assert_eq!(result, vec![1, 0]);
}

#[wasm_bindgen_test]
fn subarray_is_half_open_and_clamps_stop() {
    let source = Uint8Array::from(&[0x01, 0x81][..]);
    let arr = BitArray::new_with_offset_and_length(source.buffer(), 0, 16);
    assert_eq!(arr.subarray(6, 10), [0, 1, 1, 0]);
    assert_eq!(arr.subarray(14, 20), [0, 1]);
    assert!(arr.subarray(7, 7).is_empty());
    assert!(arr.subarray(9, 5).is_empty());
    assert!(arr.subarray(17, 20).is_empty());
}

#[wasm_bindgen(inline_js = r#"
    export function checkExports(bits) {
        const BitArray = bits.constructor;
        const copy = BitArray.new_with_offset_and_length(Uint8Array.of(0x80).buffer, 0, 8);
        const dest = BitArray.new_with_length(copy.length);
        dest.set(copy.subarray(0, 8));
        dest.set_bit(7, 1);
        const result = dest.subarray(0, dest.length);
        if (!(result instanceof Uint8Array) || dest.byte_length !== 1 ||
            dest.get_bit(0) !== 1 || result[7] !== 1) {
            throw new Error("Unexpected BitArray JavaScript API result");
        }
        const exact = BitArray.new_with_offset_and_exact_length(Uint8Array.of(0xff).buffer, 0, 3);
        exact.length = 100;
        exact.byte_length = 100;
        if (exact.subarray(0, 100).length !== 3 || exact.get_bit(3) !== 0) {
            throw new Error("Changing metadata exposed padding");
        }
        exact.set(Uint8Array.of(0, 1, 0, 1));
        if (exact.length !== 3 || exact.byte_length !== 1 || exact.get_bit(3) !== 0) {
            throw new Error("Bulk write did not respect the original capacity");
        }
        exact.free();
        copy.free();
        dest.free();
        bits.free();
    }

    export function checkConstructorRanges(bits) {
        const BitArray = bits.constructor;
        bits.free();
        const buf = Uint8Array.of(0, 0xff).buffer;
        const constructors = {
            whole: n => BitArray.new_with_length(n),
            exact: n => BitArray.new_with_exact_length(n),
            copyLength: n => BitArray.new_with_offset_and_length(buf, 0, n),
            exactCopyLength: n => BitArray.new_with_offset_and_exact_length(buf, 0, n),
            copyOffset: n => BitArray.new_with_offset_and_length(buf, n, 8),
            exactCopyOffset: n => BitArray.new_with_offset_and_exact_length(buf, n, 8),
        };
        for (const n of [2 ** 33, 2 ** 32, 8_000_000_000, -1, 1.5, NaN, Infinity, -Infinity]) {
            for (const [name, create] of Object.entries(constructors)) {
                try {
                    create(n).free();
                } catch (error) {
                    if (error instanceof RangeError) continue;
                    throw error;
                }
                throw new Error(`${name} accepted ${n}`);
            }
        }

        const max = 2 ** 32 - 1;
        for (const copy of [BitArray.new_with_offset_and_length, BitArray.new_with_offset_and_exact_length]) {
            const tail = copy(buf, 1, max);
            const empty = copy(buf, max, 8);
            if (tail.length !== 8 || tail.get_bit(0) !== 1 || empty.length !== 0) {
                throw new Error("Valid maximum length or offset did not clamp to the source");
            }
            tail.free();
            empty.free();
        }
        const whole = BitArray.new_with_length(9);
        const exact = BitArray.new_with_exact_length(9);
        if (whole.length !== 8 || exact.length !== 9) {
            throw new Error("Unexpected JavaScript constructor rounding");
        }
        whole.free();
        exact.free();
    }

    export function checkView(empty) {
        const BitArrayView = empty.constructor;
        if (empty.length !== 0 || empty.subarray(0, 0).length !== 0) {
            throw new Error("Expected an empty view");
        }
        empty.free();

        const source = Uint8Array.of(0x96, 0x41, 0x81);
        const view = new BitArrayView(source.buffer);
        const expected = "100101100100000110000001";
        if (view.length !== expected.length || view.byte_length !== source.length) {
            throw new Error("Wrong view dimensions");
        }
        for (let start = 0; start <= view.length; start++) {
            if (start < view.length && view.get_bit(start) !== Number(expected[start])) {
                throw new Error(`Wrong bit at ${start}`);
            }
            for (let stop = start; stop <= view.length; stop++) {
                const bits = view.subarray(start, stop);
                if (!(bits instanceof Uint8Array) || bits.join("") !== expected.slice(start, stop)) {
                    throw new Error(`Wrong window [${start}, ${stop})`);
                }
            }
        }
        const snapshot = view.subarray(7, 10);
        source[1] = 0x80;
        if (view.get_bit(8) !== 1 || view.subarray(7, 10).join("") !== "010" ||
            snapshot.join("") !== "001") {
            throw new Error("View must alias the source but not previous results");
        }
        view.free();
    }

    export function checkViewRanges(empty) {
        const BitArrayView = empty.constructor;
        function expectError(read, errorType = RangeError) {
            try {
                read();
            } catch (error) {
                if (error instanceof errorType) return;
                throw error;
            }
            throw new Error(`Expected ${errorType.name} from ${read}`);
        }
        expectError(() => empty.get_bit(0));
        empty.free();

        const max = 2 ** 20;
        const source = new Uint8Array(max / 8 + 1);
        expectError(() => new BitArrayView(source), TypeError);
        if ("resizable" in ArrayBuffer.prototype) {
            expectError(() => new BitArrayView(new ArrayBuffer(1, { maxByteLength: 2 })), TypeError);
        }
        const view = new BitArrayView(source.buffer);
        for (const n of [-1, 0.5, NaN, Infinity, null, "0", 2 ** 32, 2 ** 33 + 1, 2 ** 53]) {
            expectError(() => view.get_bit(n));
            expectError(() => view.subarray(n, 2));
            expectError(() => view.subarray(0, n));
        }
        expectError(() => view.get_bit(view.length));
        expectError(() => view.subarray(2, 1));
        expectError(() => view.subarray(view.length, view.length + 1));
        expectError(() => view.subarray(1, max + 2));

        source[0] = 0x40;
        source[max / 8] = 0x80;
        const bits = view.subarray(1, max + 1);
        if (bits.length !== max || bits[0] !== 1 || bits[max - 1] !== 1) {
            throw new Error("Wrong maximum-sized unaligned window");
        }
        structuredClone(source.buffer, { transfer: [source.buffer] });
        expectError(() => new BitArrayView(source.buffer), TypeError);
        expectError(() => view.get_bit(0));
        expectError(() => view.subarray(0, 1));
        view.free();
    }
"#)]
extern "C" {
    #[wasm_bindgen(catch, js_name = checkExports)]
    fn check_exports(bits: BitArray) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkConstructorRanges)]
    fn check_constructor_ranges(bits: BitArray) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkView)]
    fn check_view(empty: BitArrayView) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkViewRanges)]
    fn check_view_ranges(empty: BitArrayView) -> Result<(), JsValue>;
}

#[wasm_bindgen_test]
fn javascript_can_use_the_exported_api() -> Result<(), JsValue> {
    check_exports(BitArray::new_with_length(0))
}

#[wasm_bindgen_test]
fn javascript_checks_constructor_ranges_before_narrowing() -> Result<(), JsValue> {
    check_constructor_ranges(BitArray::new_with_length(0))
}

#[wasm_bindgen_test]
fn javascript_view_aliases_packed_bytes_and_copies_windows() -> Result<(), JsValue> {
    check_view(BitArrayView::new(ArrayBuffer::new(0))?)
}

#[wasm_bindgen_test]
fn javascript_view_rejects_invalid_indices_and_oversized_windows() -> Result<(), JsValue> {
    check_view_ranges(BitArrayView::new(ArrayBuffer::new(0))?)
}

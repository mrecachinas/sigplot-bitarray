//! Test suite for the Web and headless browsers.

#![cfg(target_arch = "wasm32")]

use js_sys::{ArrayBuffer, Uint8Array, WebAssembly::Memory};
use sigplot_bitarray::{BitArray, BitArrayView};
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const MAX_SIZE: usize = u32::MAX as usize;

fn whole(length: usize) -> BitArray {
    BitArray::new_with_length(length as f64).unwrap()
}

fn exact(length: usize) -> BitArray {
    BitArray::new_with_exact_length(length as f64).unwrap()
}

fn copy_whole(source: &Uint8Array, offset: usize, length: usize) -> BitArray {
    BitArray::new_with_offset_and_length(source.buffer(), offset as f64, length as f64).unwrap()
}

fn copy_exact(source: &Uint8Array, offset: usize, length: usize) -> BitArray {
    BitArray::new_with_offset_and_exact_length(source.buffer(), offset as f64, length as f64)
        .unwrap()
}

fn read(arr: &BitArray, start: usize, stop: usize) -> Vec<u8> {
    arr.subarray(start as f64, stop as f64).unwrap()
}

#[wasm_bindgen_test]
fn constructors_keep_only_complete_bytes() {
    let source = Uint8Array::new_with_length(2);
    for (requested, expected) in [(0, 0), (7, 0), (9, 8), (15, 8), (16, 16)] {
        for arr in [whole(requested), copy_whole(&source, 0, requested)] {
            assert_eq!(arr.length(), expected, "requested {} bits", requested);
            assert_eq!(arr.byte_length(), expected / 8);
            assert_eq!(read(&arr, 0, requested), vec![0; expected]);
        }
    }
}

#[wasm_bindgen_test]
fn exact_lengths_keep_the_last_bit_but_hide_padding() {
    for (length, bytes) in [(0, 0), (1, 1), (7, 1), (8, 1), (9, 2), (17, 3)] {
        let mut arr = exact(length);
        assert_eq!((arr.length(), arr.byte_length()), (length, bytes));
        assert_eq!(read(&arr, 0, MAX_SIZE), vec![0; length]);
        if length > 0 {
            let last = (length - 1) as f64;
            arr.set_bit(last, 1.0);
            assert_eq!(arr.get_bit(last), 1);
        }
        arr.set_bit(length as f64, 1.0);
        assert_eq!(arr.get_bit(length as f64), 0);
        arr.set(&[1; 20]);
        assert_eq!(read(&arr, 0, MAX_SIZE), vec![1; length]);
        assert_eq!((arr.length(), arr.byte_length()), (length, bytes));
    }
}

#[wasm_bindgen_test]
fn exact_offset_copy_hides_trailing_bits_and_clamps_to_source() {
    let source = Uint8Array::from(&[0, 0x01, 0xff][..]);
    let arr = copy_exact(&source, 1, 9);
    assert_eq!((arr.length(), arr.byte_length()), (9, 2));
    assert_eq!(read(&arr, 6, 16), [0, 1, 1]);
    assert_eq!(arr.get_bit(9.0), 0);

    let tail = copy_exact(&source, 2, MAX_SIZE);
    assert_eq!((tail.length(), tail.byte_length()), (8, 1));
    assert_eq!(read(&tail, 0, 9), [1; 8]);
}

#[wasm_bindgen_test]
fn offset_is_in_bytes_and_bits_are_most_significant_first() {
    let source = Uint8Array::from(&[0xff, 0x96, 0x41, 0xff][..]);
    let arr = copy_whole(&source, 1, 16);
    assert_eq!((arr.length(), arr.byte_length()), (16, 2));
    assert_eq!(
        read(&arr, 0, 16),
        [1, 0, 0, 1, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1]
    );
}

#[wasm_bindgen_test]
fn offset_constructor_copies_instead_of_sharing_storage() {
    let source = Uint8Array::from(&[0, 0x80][..]);
    let mut arr = copy_whole(&source, 1, 8);
    source.set_index(1, 0);
    assert_eq!(arr.get_bit(0.0), 1);
    arr.set_bit(7.0, 1.0);
    assert_eq!(source.get_index(1), 0);
}

#[wasm_bindgen_test]
fn offset_constructors_snapshot_wasm_memory_before_growth() {
    static MARKER: [u8; 1] = [0x96];
    let memory = wasm_bindgen::memory().unchecked_into::<Memory>();
    for copy in [copy_whole, copy_exact] {
        let source = Uint8Array::new(&memory.buffer());
        // Copy almost the entire linear memory so the destination cannot fit without growth.
        let length = (source.length() as usize - 1) * 8 - 1;
        let arr = copy(&source, 1, length);
        assert_eq!(source.length(), 0, "growth should detach the source");
        let start = (MARKER.as_ptr() as usize - 1) * 8;
        assert_eq!(read(&arr, start, start + 8), [1, 0, 0, 1, 0, 1, 1, 0]);
    }
}

#[wasm_bindgen_test]
fn view_rejects_wasm_memory_that_growth_would_detach() {
    let memory = wasm_bindgen::memory().unchecked_into::<Memory>();
    let buffer = memory.buffer().unchecked_into::<ArrayBuffer>();
    assert!(BitArrayView::new(buffer)
        .err()
        .unwrap()
        .is_instance_of::<js_sys::TypeError>());
}

#[wasm_bindgen_test]
fn offset_constructor_clamps_to_available_bytes() {
    let source = Uint8Array::from(&[0, 0xff][..]);
    let tail = copy_whole(&source, 1, 24);
    assert_eq!((tail.length(), tail.byte_length()), (8, 1));
    assert_eq!(read(&tail, 0, 24), [1; 8]);

    for offset in [2, 3, MAX_SIZE] {
        let past_end = copy_whole(&source, offset, 8);
        assert_eq!((past_end.length(), past_end.byte_length()), (0, 0));
        assert!(read(&past_end, 0, 8).is_empty());
    }
}

#[wasm_bindgen_test]
fn indices_outside_the_array_read_zero_and_ignore_writes() {
    let mut arr = whole(16);
    arr.set(&[1; 17]);
    let two_32 = 2f64.powi(32);
    for index in [
        16.0,
        two_32 - 1.0,
        two_32,
        two_32 + 1.0,
        2f64.powi(53),
        f64::INFINITY,
        -1.0,
        -two_32,
        0.5,
        f64::NAN,
    ] {
        assert_eq!(arr.get_bit(index), 0, "read bit {index}");
        arr.set_bit(index, 0.0);
        assert_eq!(read(&arr, 0, 16), [1; 16], "wrote bit {index}");
    }
}

#[wasm_bindgen_test]
fn set_bit_treats_every_nonzero_number_as_one() {
    let mut arr = whole(8);
    for value in [1.0, 255.0, 256.0, 2f64.powi(32), 0.5, -1.0, f64::INFINITY] {
        arr.set_bit(0.0, 0.0);
        arr.set_bit(0.0, value);
        assert_eq!(arr.get_bit(0.0), 1, "{value} should set the bit");
    }
    for value in [0.0, -0.0, f64::NAN] {
        arr.set_bit(0.0, 1.0);
        arr.set_bit(0.0, value);
        assert_eq!(arr.get_bit(0.0), 0, "{value} should clear the bit");
    }
}

#[wasm_bindgen_test]
fn writes_across_byte_boundary_preserve_neighboring_bits() {
    let source = Uint8Array::from(&[0xff, 0x40][..]);
    let mut arr = copy_whole(&source, 0, 16);
    arr.set_bit(7.0, 0.0);
    arr.set_bit(8.0, 1.0);
    arr.set_bit(15.0, 1.0);
    assert_eq!(read(&arr, 0, 8), [1, 1, 1, 1, 1, 1, 1, 0]);
    assert_eq!(read(&arr, 8, 16), [1, 1, 0, 0, 0, 0, 0, 1]);
}

#[wasm_bindgen_test]
fn set_overwrites_only_the_supplied_prefix() {
    let mut arr = whole(16);
    arr.set(&[1; 16]);
    arr.set(&[0, 2, 0, 1, 0, 0, 0, 1, 0]);
    arr.set(&[]);
    assert_eq!(read(&arr, 0, 8), [0, 1, 0, 1, 0, 0, 0, 1]);
    assert_eq!(read(&arr, 8, 16), [0, 1, 1, 1, 1, 1, 1, 1]);
    assert_eq!((arr.length(), arr.byte_length()), (16, 2));
}

#[wasm_bindgen_test]
fn bulk_operations_match_individual_bits_for_unaligned_ranges() {
    let input = [1, 0, 2, 0, 0, 1, 1, 0, 1, 0, 255, 1, 0, 0, 0, 1, 0, 1, 0];
    let expected = input.map(|value| u8::from(value != 0));
    let mut arr = exact(input.len());
    for count in 0..=input.len() {
        arr.set(&[1; 19]);
        arr.set(&input[..count]);
        for (i, &bit) in expected.iter().enumerate() {
            assert_eq!(arr.get_bit(i as f64), if i < count { bit } else { 1 });
        }
    }
    for start in 0..=input.len() {
        for stop in start..=input.len() {
            assert_eq!(read(&arr, start, stop), expected[start..stop]);
        }
    }
}

#[wasm_bindgen_test]
fn subarray_is_half_open_and_clamps_both_ends() {
    let source = Uint8Array::from(&[0x01, 0x81][..]);
    let arr = copy_whole(&source, 0, 16);
    assert_eq!(read(&arr, 6, 10), [0, 1, 1, 0]);
    assert_eq!(read(&arr, 14, 20), [0, 1]);
    assert!(read(&arr, 7, 7).is_empty());
    assert!(read(&arr, 9, 5).is_empty());
    assert!(read(&arr, 17, 20).is_empty());

    let two_32 = 2f64.powi(32);
    for stop in [two_32, two_32 + 4.0, f64::INFINITY] {
        assert_eq!(arr.subarray(14.0, stop).unwrap(), [0, 1]);
        assert!(arr.subarray(stop, 16.0).unwrap().is_empty());
    }
    assert_eq!(arr.subarray(-1.0, 8.0).unwrap(), read(&arr, 0, 8));
    assert!(arr.subarray(0.0, -1.0).unwrap().is_empty());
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
        copy.free();
        dest.free();
        bits.free();
    }

    export function checkSetInput(bits) {
        for (const type of [Array, Uint8Array, Uint16Array, Int32Array, Float32Array]) {
            const input = type.of(0, 1, 1, 0, 1);
            bits.set(Uint8Array.of(1, 0, 0, 1, 0));
            bits.set(input);
            if (bits.subarray(0, 5).join() !== "0,1,1,0,1") {
                throw new Error(`Wrong bits after setting from ${type.name}`);
            }
            if (input.join() !== "0,1,1,0,1") {
                throw new Error(`set changed its ${type.name} input to ${input.join()}`);
            }
        }
        bits.free();
    }

    export function checkConstructorBuffers(bits) {
        const BitArray = bits.constructor;
        bits.free();
        const detached = new ArrayBuffer(1);
        structuredClone(detached, { transfer: [detached] });
        for (const copy of [BitArray.new_with_offset_and_length, BitArray.new_with_offset_and_exact_length]) {
            for (const buf of [Uint8Array.of(1), [1], 5, "1", null, undefined, detached]) {
                try {
                    copy(buf, 0, 8).free();
                } catch (error) {
                    if (error instanceof TypeError) continue;
                    throw error;
                }
                throw new Error(`Accepted ${Object.prototype.toString.call(buf)} as an ArrayBuffer`);
            }
        }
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
        for (const n of [-1, 0.5, NaN, Infinity, undefined, 2 ** 32, 2 ** 33 + 1, 2 ** 53]) {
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

    #[wasm_bindgen(catch, js_name = checkSetInput)]
    fn check_set_input(bits: BitArray) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkConstructorBuffers)]
    fn check_constructor_buffers(bits: BitArray) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkConstructorRanges)]
    fn check_constructor_ranges(bits: BitArray) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkView)]
    fn check_view(empty: BitArrayView) -> Result<(), JsValue>;

    #[wasm_bindgen(catch, js_name = checkViewRanges)]
    fn check_view_ranges(empty: BitArrayView) -> Result<(), JsValue>;
}

#[wasm_bindgen_test]
fn javascript_can_use_the_exported_api() -> Result<(), JsValue> {
    check_exports(whole(0))
}

#[wasm_bindgen_test]
fn javascript_set_accepts_array_likes_without_changing_them() -> Result<(), JsValue> {
    check_set_input(whole(8))
}

#[wasm_bindgen_test]
fn javascript_offset_constructors_accept_only_array_buffers() -> Result<(), JsValue> {
    check_constructor_buffers(whole(0))
}

#[wasm_bindgen_test]
fn javascript_checks_constructor_ranges_before_narrowing() -> Result<(), JsValue> {
    check_constructor_ranges(whole(0))
}

#[wasm_bindgen_test]
fn javascript_view_aliases_packed_bytes_and_copies_windows() -> Result<(), JsValue> {
    check_view(BitArrayView::new(ArrayBuffer::new(0))?)
}

#[wasm_bindgen_test]
fn javascript_view_rejects_invalid_indices_and_oversized_windows() -> Result<(), JsValue> {
    check_view_ranges(BitArrayView::new(ArrayBuffer::new(0))?)
}

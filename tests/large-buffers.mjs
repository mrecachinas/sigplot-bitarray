// Run after building the web target. Reserves large buffers but touches few pages.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { BitArray, BitArrayView, initSync } from "../pkg/web/sigplot_bitarray.js";

const module = readFileSync(new URL("../pkg/web/sigplot_bitarray_bg.wasm", import.meta.url));
const { memory } = initSync({ module });
const initial = memory.buffer.byteLength;
const source = new Uint8Array(2 ** 30);
const view = new BitArrayView(source.buffer);
const afterConstruction = memory.buffer.byteLength;
assert.equal(view.byte_length, 2 ** 30);
assert.equal(view.length, 2 ** 33);

const boundary = 2 ** 32;
source[boundary / 8 - 1] = 0x05;
source[boundary / 8] = 0xc0;
source[source.length - 1] = 0x09;
assert.equal(view.get_bit(boundary + 1), 1);
assert.equal(view.get_bit(view.length - 1), 1);
assert.deepEqual(view.subarray(boundary - 3, boundary + 3), Uint8Array.of(1, 0, 1, 1, 1, 0));
assert.deepEqual(view.subarray(view.length - 4, view.length), Uint8Array.of(1, 0, 0, 1));
assert.throws(() => view.subarray(0, view.length), RangeError);
assert.throws(() => view.get_bit(view.length), RangeError);

const afterSmallReads = memory.buffer.byteLength;
const start = boundary + 1;
for (let i = 0; i < 16; i++) {
    const window = view.subarray(start, start + 2 ** 20);
    assert.equal(window.length, 2 ** 20);
    assert.equal(window[0], 1);
}
view.free();
const afterMaxReads = memory.buffer.byteLength;
console.log("WASM bytes:", { initial, afterConstruction, afterSmallReads, afterMaxReads });
assert.ok(afterMaxReads - initial <= 4 * 2 ** 20, "WASM grew by more than 4 MiB");

// Nearly exhaust WASM memory, leaving 16 MiB. Failed allocations must throw
// RangeError and leave the array usable; a trap would keep it borrowed forever.
const bits = BitArray.new_with_exact_length(2 ** 28);
memory.grow(2 ** 16 - 2 ** 8 - memory.buffer.byteLength / 2 ** 16);
assert.throws(() => bits.subarray(0, bits.length), RangeError);
assert.throws(() => BitArray.new_with_exact_length(2 ** 32 - 1), RangeError);
assert.throws(() => BitArray.new_with_offset_and_length(source.buffer, 0, 2 ** 32 - 1), RangeError);
bits.set_bit(bits.length - 1, 1);
assert.deepEqual(bits.subarray(bits.length - 2, bits.length), Uint8Array.of(0, 1));
bits.free();

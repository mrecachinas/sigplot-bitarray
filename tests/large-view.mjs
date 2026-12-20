// Opt in locally after building the web target. Only touch a few source pages.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { BitArrayView, initSync } from "../pkg/web/sigplot_bitarray.js";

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

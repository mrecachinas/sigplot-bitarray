// Usage: node benches/js-api.mjs [package directory, default pkg/web]
// Reports medians, with plain JavaScript equivalents for comparison.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const pkg = pathToFileURL(resolve(process.argv[2] ?? "pkg/web") + "/");
const { BitArray, BitArrayView, initSync } = await import(new URL("sigplot_bitarray.js", pkg));
initSync({ module: readFileSync(new URL("sigplot_bitarray_bg.wasm", pkg)) });

const WINDOW = 2 ** 20;
const source = new Uint8Array(WINDOW / 8 + 1);
for (let i = 0, x = 1; i < source.length; i++) {
    x = (x * 48271) % 2147483647;
    source[i] = x >> 8;
}
const js = {
    get_bit: i => i >= 0 && i < source.length * 8 ? (source[i >>> 3] >> (7 - (i & 7))) & 1 : 0,
    subarray(start, stop) {
        const bits = new Uint8Array(stop - start);
        for (let i = start; i < stop; i++) bits[i - start] = (source[i >>> 3] >> (7 - (i & 7))) & 1;
        return bits;
    },
    set(bits) {
        for (let i = 0; i < bits.length; i++) {
            const mask = 0x80 >> (i & 7);
            if (bits[i]) packed[i >>> 3] |= mask;
            else packed[i >>> 3] &= ~mask;
        }
    },
};
const packed = new Uint8Array(WINDOW / 8);
const array = BitArray.new_with_offset_and_length(source.buffer, 0, source.length * 8);
const view = new BitArrayView(source.buffer);
const input = js.subarray(3, WINDOW + 3);
assert.deepEqual(array.subarray(3, WINDOW + 3), input);
assert.deepEqual(view.subarray(3, WINDOW + 3), input);

let sink = 0;
function median(run, calls) {
    const times = [];
    for (let i = 0; i < 80; i++) {
        const start = performance.now();
        for (let call = 0; call < calls; call++) sink += run(call);
        times.push((performance.now() - start) / calls);
    }
    // Skip warm-up rounds.
    return times.slice(20).sort((a, b) => a - b)[30];
}
const printRow = (name, cells) => console.log(name.padEnd(20) + cells.map(cell => cell.padStart(14)).join(""));
function report(name, unit, scale, calls, runs) {
    const digits = unit === "ms" ? 3 : 1;
    printRow(name, runs.map(run => run ? `${(median(run, calls) * scale).toFixed(digits)} ${unit}` : "-"));
}
const targets = [array, view, js];
printRow("", ["BitArray", "BitArrayView", "plain JS"]);
report("get_bit", "ns", 1e6, 1e5, targets.map(target => i => target.get_bit(i)));
report("subarray, 2048 bits", "us", 1e3, 200, targets.map(target => i => target.subarray(i, i + 2048)[0]));
report("subarray, 1M bits", "ms", 1, 1, targets.map(target => () => target.subarray(3, WINDOW + 3)[0]));
const dest = BitArray.new_with_length(WINDOW);
report("set, 1M bits", "ms", 1, 1, [dest, null, js].map(target => target && (() => (target.set(input), 0))));
assert.deepEqual(dest.subarray(0, WINDOW), input);
assert.ok(sink > 0);

# `sigplot-bitarray`

A bit array for [SigPlot](https://github.com/spectriclabs/sigplot), based on the `BitArray` in its `bluefile.js` and written in Rust. It is compiled to WebAssembly with [wasm-pack](https://github.com/wasm-bindgen/wasm-pack).

![Rust](https://github.com/mrecachinas/sigplot-bitarray/workflows/Rust/badge.svg)

## JavaScript API

This is not a drop-in replacement for the JavaScript `BitArray`. Create arrays with the named constructors below rather than `new BitArray(...)`, use `get_bit` and `set_bit` rather than `arr[i]`, `getBit` and `setBit`, and always pass both arguments to `subarray`. A `BitArray` also copies its source buffer instead of sharing it.

```js
import { BitArray } from "sigplot-bitarray";

const source = Uint8Array.of(0xff, 0x81);
const bits = BitArray.new_with_offset_and_length(source.buffer, 1, 8);
bits.get_bit(0);       // 1 (most significant bit)
bits.set_bit(1, 1);
bits.subarray(0, 3);   // Uint8Array [1, 1, 0]
bits.set(Uint8Array.of(0, 1));
bits.get_bit(7);       // 1 (the rest of the byte is unchanged)
bits.free();
```

Lengths are in **bits** and offsets are in **bytes**. The original constructors keep only whole bytes for compatibility. Use the exact-length variants to keep a partial final byte.

| Starting data | Whole bytes (15 bits becomes 8) | Exact length (15 bits stays 15) |
| --- | --- | --- |
| Zeroes | `new_with_length(length)` | `new_with_exact_length(length)` |
| Copy of an `ArrayBuffer` | `new_with_offset_and_length(buffer, offset, length)` | `new_with_offset_and_exact_length(buffer, offset, length)` |

All four `BitArray` JavaScript constructors require integer bit lengths and byte offsets from **0 through 4,294,967,295** (the wasm32 limit). Invalid values throw `RangeError` before rounding or copying. For larger datasets, use `BitArrayView` below. Copying from anything other than an attached `ArrayBuffer`, including a typed array, throws `TypeError`. For a typed array, pass its `buffer` and add its `byteOffset` to `offset`.

Copies stop at the end of the source. An offset within the supported range but at or past the end gives an empty array. Within each byte, the most significant bit comes first.

- `get_bit` returns zero and `set_bit` does nothing when the index is not an integer inside the array. `set_bit` clears the bit for zero and sets it for any other number.
- `set` writes one bit per element of a `Uint8Array` or plain array, starting at bit zero. Elements are converted to bytes first, then zero clears a bit and any other byte sets it. Short writes preserve the remaining bits and excess input is ignored.
- `subarray(start, stop)` returns one byte per bit, excluding `stop`. Both ends are truncated to integers and clamped to the array. Empty or reversed ranges return an empty `Uint8Array`.
- `length` (bits) and `byte_length` (storage bytes) are read-only.

### Memory use

Each `BitArray` owns a packed copy in WebAssembly memory. Call `bits.free()` when finished. The allocator can reuse that space, but the WebAssembly instance's linear memory does not shrink, so its size can stay at the high-water mark. Large requests still depend on available memory, especially `subarray`, which returns one byte per bit. A request that does not fit throws `RangeError` and leaves existing arrays usable.

If you pass this module's own `memory.buffer` to an offset constructor, it snapshots the requested bytes before allocating the copy. That allocation can detach the original buffer, so read `memory.buffer` again before reusing it.

### Plotting large buffers with `BitArrayView`

`new BitArrayView(buffer)` reads directly from your packed `ArrayBuffer`. Unlike `BitArray`, the view is read-only and **shares the source**: edits through another typed array appear on the next read. Each returned `Uint8Array` is an independent snapshot, one byte per bit, most significant bit first.

```js
import { BitArrayView } from "sigplot-bitarray";

// buffer is an existing 1 GiB ArrayBuffer (8,589,934,592 bits).
const view = new BitArrayView(buffer);
const start = 2 ** 32 - 1024;
const samples = view.subarray(start, start + 2048); // crosses the 32-bit boundary
const last = view.get_bit(view.length - 1);
view.free(); // releases the view, not the caller's buffer or samples
```

- Use a fixed-length `ArrayBuffer` of at most **4,294,967,295 bytes**, subject to runtime limits. Do not transfer or detach it while in use. Typed arrays, resizable buffers, detached inputs and this module's own `memory.buffer` throw `TypeError`.
- `length` (bits) and `byte_length` (bytes) are read-only. Use JavaScript `number` indices, not `BigInt` or 32-bit bitwise arithmetic. `get_bit(i)` requires `0 <= i < length`; `subarray(start, stop)` requires `0 <= start <= stop <= length` and excludes `stop`.
- Read at most **1,048,576 bits per window**. Non-integer indices, invalid ranges, oversized buffers and oversized windows throw `RangeError` rather than wrapping or clamping.

Only the packed bytes covering the window enter WebAssembly (at most 128 KiB plus one byte), and the unpacked output is at most 1 MiB. For wider ranges, process successive windows and discard each result instead of collecting them all.

Each `get_bit` call on a view crosses between JavaScript and WebAssembly several times, making it roughly ten times slower than reading a typed array directly. To loop over bits, fetch a window with `subarray` and loop over the result.

## Upgrading from 0.1.0

- `length` and `byte_length` are read-only. Assigning to them throws in strict mode, which includes ES modules.
- The constructors throw `RangeError` for negative, fractional or oversized numbers, which used to wrap or round silently. They throw `TypeError` for typed arrays, which used to be accepted.
- Bits are stored in WebAssembly memory instead of a JavaScript buffer, so call `free()` on arrays you no longer need.
- `get_bit` and `set_bit` treat negative, fractional and oversized indices as outside the array instead of wrapping them onto real bits.
- `set` no longer writes to the array you pass in, and accepts plain arrays.

## 🚴 Usage

### 🐑 Use `git` to Clone this Repository

```
git clone https://github.com/mrecachinas/sigplot-bitarray.git sigplot-bitarray
cd sigplot-bitarray
```

### 🛠️ Build with `wasm-pack build`

```
wasm-pack build
```

### 🔬 Test in Headless Browsers with `wasm-pack test`

Run with an installed browser. Native `cargo test` skips the WebAssembly suite.

```sh
wasm-pack test --headless --chrome
# or
wasm-pack test --headless --firefox
```

Pull requests run release-mode Firefox and Chrome tests and the Node large-buffer test on Linux. Pushes to `master` that touch Rust code, tests, or the workflow, pushes of `v*` release tags, and manual runs also test Firefox in debug mode and Chrome in release mode on Windows and macOS.

CI restores Cargo build artifacts and wasm-pack downloads from a cache scoped to the runner OS and architecture. Only runs on `master` save caches.

The Node test covers large indices, WebAssembly memory growth and allocation failure. It reserves a 1 GiB `ArrayBuffer` and most of the 4 GiB WebAssembly address space, but touches little of either.

```sh
wasm-pack build --target web --out-dir pkg/web
node tests/large-buffers.mjs
```

### ⏱️ Benchmark

Compares both classes with plain JavaScript in Node. Pass another package directory to measure a different build.

```sh
wasm-pack build --target web --out-dir pkg/web
node benches/js-api.mjs
```

### 🎁 Publish to NPM with `wasm-pack publish`

```
wasm-pack publish
```

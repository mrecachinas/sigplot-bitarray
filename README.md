# `sigplot-bitarray`

SigPlot's `bluefile.js` BitArray implemented in Rust and compiled to WebAssembly with [wasm-pack](https://github.com/rustwasm/wasm-pack).

![Rust](https://github.com/mrecachinas/sigplot-bitarray/workflows/Rust/badge.svg)

## JavaScript API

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

All four JavaScript constructors require integer bit lengths and byte offsets from **0 through 4,294,967,295** (the wasm32 limit). Invalid values throw `RangeError` before rounding or copying. For example, a 1 GiB packed buffer contains 8,589,934,592 bits, so process it in smaller ranges rather than requesting all its bits at once.

Copies stop at the end of the source. An offset within the supported range but at or past the end gives an empty array. Within each byte, the most significant bit comes first.

- `get_bit` returns zero outside the array. `set_bit` ignores out-of-range writes.
- `set` writes one bit per `Uint8Array` element starting at bit zero. Zero clears a bit; any nonzero byte sets it. Short writes preserve the remaining bits and excess input is ignored.
- `subarray(start, stop)` returns one byte per bit, excluding `stop` and clamping it to the array length. Empty or reversed ranges return an empty `Uint8Array`.

Treat `length` (bits) and `byte_length` (storage bytes) as read-only. They remain writable for compatibility, but assignments cannot resize the array or expose padding. Lowering `length` limits `subarray` until `set` restores both fields.

### Memory use

Each `BitArray` owns a packed copy in WebAssembly memory. Call `bits.free()` when finished. The allocator can reuse that space, but the WebAssembly instance's linear memory does not shrink, so its size can stay at the high-water mark. Large requests still depend on available memory, especially `subarray`, which returns one byte per bit.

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

### 🎁 Publish to NPM with `wasm-pack publish`

```
wasm-pack publish
```

## 🔋 Batteries Included

* [`wasm-bindgen`](https://github.com/rustwasm/wasm-bindgen) for communicating
  between WebAssembly and JavaScript.
* [`console_error_panic_hook`](https://github.com/rustwasm/console_error_panic_hook)
  for logging panic messages to the developer console.

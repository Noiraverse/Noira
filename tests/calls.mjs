// The same as calls.py for a library that was built with `--for web`: node calls.mjs LIBRARY
import fs from "node:fs";

const memory = new WebAssembly.Memory({ initial: 40 });
const view = new DataView(memory.buffer);
const bytes = new Uint8Array(memory.buffer);
const module = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
const size = Number(Buffer.from(WebAssembly.Module.customSections(module, "noira")[0]).toString());
// The library is anywhere but at 0, then what this lends to it for one call, and then its own memory.
const base = 4096;
const table = (base + size + 15) & ~15;
const lent = table + 256;
const start = lent + 4096;
const library = new WebAssembly.Instance(module, {
  engine: { memory, base: new WebAssembly.Global({ value: "i32", mutable: false }, base) },
}).exports;

const get = (at) => Number(view.getBigInt64(at, true));
const set = (at, n) => view.setBigInt64(at, BigInt(n), true);

function call(name, ...given) {
  set(table, start);
  set(table + 8, start + (1 << 20));
  set(table + 16, 0);
  let word = table + 48;
  let place = lent;
  const buffers = [];
  for (const value of given) {
    if (value instanceof Uint8Array) {
      bytes.set(value, place);
      buffers.push([value, place]);
      set(word, place);
      // Nobody may write to what comes as a `Buffer`.
      set(word + 8, Buffer.isBuffer(value) ? -1 - value.length : value.length);
      word += 16;
      place += (value.length + 15) & ~15;
    } else {
      if (value instanceof Float32Array) view.setFloat32(word, value[0], true);
      else set(word, value);
      word += 8;
    }
  }
  try {
    library[name](table);
  } catch (trap) {
    if (!(trap instanceof WebAssembly.RuntimeError)) throw trap;
    const said = get(table + 40);
    return said === 0 ? "ended" : Buffer.from(bytes.slice(said + 8, said + 8 + get(said))).toString();
  }
  for (const [value, at] of buffers) value.set(bytes.subarray(at, at + value.length));
  return get(table + 24);
}

const walls = Uint8Array.from("0000011110000000111100000", Number);
const path = new Uint8Array(100);
let far;
for (let i = 0; i < 2000; i++) far = call("find", walls, 5, 0, 24, path);
console.log(far, [...new Int32Array(path.buffer, 0, 16)].join(" "));
console.log(call("find", walls, 5, 0, 99, path), call("find_nothing"));
call("half", Float32Array.of(5), -3);
console.log(view.getFloat32(table + 24, true), call("is_not", 0), call("is_not", 1));
console.log(call("too_large", -5), call("too_large", 2 ** 40));
console.log(call("grow", 1000), call("grow", 1000000), call("grow", 1000));
console.log(call("deep", 0));
console.log(call("stops", 3), call("reads"));
const few = Uint8Array.of(1, 2, 3);
console.log(call("sum", Buffer.of(1, 2), few), call("sum", Buffer.of(), Buffer.of(7)), call("double", Buffer.of(1, 2), few), few.join(" "));
console.log(call("double", few, Buffer.of(1, 2)), call("other_name", Buffer.of()), call("other_name", few));

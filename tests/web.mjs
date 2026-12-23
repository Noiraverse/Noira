// Runs a program that `noira build --for web` made, with Node: node tests/web.mjs PROGRAM.wasm [WORD...]
//
// It has the ten functions that `compiler/builtins.na` lists in `web`, and the program can use any file. A page
// needs the same ten. Those for files can just give back 8, which means that there is no such file.
import fs from "node:fs";

const [file, ...given] = process.argv.slice(2);
const words = ["program", ...given].map((word) => Buffer.from(word + "\0"));
const files = new Map();
let memory;

const view = () => new DataView(memory.buffer);
const bytes = (at, size) => new Uint8Array(memory.buffer, at >>> 0, size);

const placed = (at, size) => Buffer.from(bytes(at, size)).toString();

// WASI has a number for each mistake. Noira only needs to know whether there was one.
const tried = (what) => (...values) => {
  try {
    what(...values);
    return 0;
  } catch {
    return 8;
  }
};

// Goes through the parts of memory that something is read into or written from, and says how many bytes that were.
const through = (parts, count, done, move) => {
  let sum = 0;
  for (let i = 0; i < count; i++) {
    const size = move(bytes(view().getUint32(parts + i * 8, true), view().getUint32(parts + i * 8 + 4, true)));
    sum += size;
  }
  view().setUint32(done, sum, true);
};

class Ended {
  constructor(code) {
    this.code = code;
  }
}

const system = {
  args_sizes_get: tried((count, size) => {
    view().setUint32(count, words.length, true);
    view().setUint32(size, words.reduce((sum, word) => sum + word.length, 0), true);
  }),
  args_get: tried((list, at) => {
    for (const word of words) {
      view().setUint32(list, at, true);
      bytes(at, word.length).set(word);
      list += 4;
      at += word.length;
    }
  }),
  clock_time_get: tried((clock, exact, out) => view().setBigUint64(out, process.hrtime.bigint(), true)),
  fd_close: tried((id) => {
    fs.closeSync(files.get(id));
    files.delete(id);
  }),
  fd_read: tried((id, parts, count, done) => through(parts, count, done, (to) => fs.readSync(id === 0 ? 0 : files.get(id), to))),
  fd_write: tried((id, parts, count, done) =>
    through(parts, count, done, (from) => fs.writeSync(id < 3 ? id : files.get(id), from)),
  ),
  path_filestat_get: tried((folder, follow, at, size, out) => {
    const about = fs.statSync(placed(at, size), { bigint: true });
    view().setUint8(out + 16, about.isDirectory() ? 3 : 4);
    view().setBigUint64(out + 32, about.size, true);
    view().setBigUint64(out + 48, about.mtimeNs, true);
  }),
  path_open: tried((folder, follow, at, size, how, can, later, flags, out) => {
    const opened = fs.openSync(placed(at, size), how & 1 ? "w" : "r");
    // 0 to 2 are for output, and 3 is the folder.
    let id = 4;
    while (files.has(id)) id++;
    files.set(id, opened);
    view().setUint32(out, id, true);
  }),
  poll_oneoff: tried((what, out, count, done) => {
    const nanoseconds = view().getBigUint64(what + 24, true);
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, Number(nanoseconds) / 1e6);
    view().setUint32(done, 1, true);
  }),
  proc_exit: (code) => {
    throw new Ended(code);
  },
};

const { instance } = await WebAssembly.instantiate(fs.readFileSync(file), { wasi_snapshot_preview1: system });
memory = instance.exports.memory;
try {
  instance.exports._start();
} catch (end) {
  if (!(end instanceof Ended)) throw end;
  process.exitCode = end.code;
}

# Benchmarks

One small game and four single rules, written in Noira and other languages. A frame of a game at 60 frames a second has 16.7 ms for everything.

`game` is the one that counts most, because it has everything at once: 10,000 enemies hunt the player and slow down in a crowd, the player fires 100 shots a frame, and an enemy dies after three hits, scores a point, bursts into eight sparks and comes back somewhere else. About 8,700 shots and 1,500 sparks are in the air. It's written in Noira, Rust, C++ and Zig. The [Noira version](rules/game/main.noira) is 86 lines.

The four rules are in ten other languages:

- `chase`: 10,000 enemies walk toward the player.
- `follow`: 10,000 enemies each walk toward another enemy.
- `hits`: 1,000 moving shots look for enemies within 8 pixels, out of 10,000.
- `spray`: a gun fires 100 shots a frame, and each disappears after one or two seconds. About 9,500 are alive at once.

Milliseconds per frame on a Core i7-14700K, lower is better:

| | `game` | `chase` | `follow` | `hits` | `spray` |
|---|---:|---:|---:|---:|---:|
| C++ (Clang), tuned by hand | 0.256 | 0.0061 | 0.0073 | 0.043 | 0.0069 |
| Rust, tuned by hand | 0.316 | 0.0059 | 0.0072 | 0.054 | 0.0074 |
| C++ (Clang), plain | 0.578 | 0.015 | 0.015 | 3.64 | 0.036 |
| Rust, plain | 0.656 | 0.016 | 0.015 | 3.21 | 0.035 |
| **Noira 0.0.11** | **1.46** | **0.01** | **0.018** | **0.089** | **0.0094** |
| C#, plain | | 0.042 | 0.041 | 7.2 | 0.065 |
| GDScript, plain | | 3.48 | 4.73 | 743 | 2.55 |

In the game, Noira takes 2.5 times as long as plain C++ and almost 6 times as long as tuned C++. Most of that is one loop, where each enemy counts the others around it: 1.12 ms in Noira and 0.46 ms in plain C++.

The single rules look better. Noira beats plain C++ and Rust in all of them except `follow`, and by a lot in `hits`, because it builds a grid by itself. Code tuned by an expert is still up to 2.5 times faster.

[Results on the i7-14700K](results/i7-14700k-noira-0.0.11.md) has every language, including how slow Noira is when you run a file without compiling it. [The same for Noira 0.0.10](results/i7-14700k-noira-0.0.10.md), without the game, shows what 0.0.11 improved.

## Run them yourself

```
python benchmarks/run.py
```

You need Python 3 and [Rust](https://rustup.rs). Every other language is tested when its compiler is on the `PATH`, and named at the end when it isn't: `clang++`, `zig`, `odin`, `go`, `dotnet`, `node`, `bun`, `luajit` and `luau`. Microsoft's C++ compiler and Steam's Godot are found where they install themselves. For another Godot, set `GODOT` to its path. Go only works on Windows here, because its own clock is too coarse and the benchmark asks Windows instead.

Five rounds take about six minutes, most of it for GDScript, Lua and Noira without compiling. `--rounds 1` is quicker, and `--only noira,rust` tests just those. A full run saves its tables in [results/](results), named after the processor and the version of Noira, so you can compare versions. It exits with 1 if a language doesn't build or gives a different answer.

On processors with fast and slow cores, Windows moves programs between them and the times can double. So the script keeps every program on the fast cores. Close other programs first anyway.

## What every version does

Each version runs a rule as a whole frame: the rule first, then every moving thing moves by its speed. It plays 600 frames (120 for `hits`) and reports the median of the second half. The tables show the median of all rounds, but a program that needs more than 20 seconds runs only once.

The plain version is what most people would write first: a list of structs or objects and a simple loop. In `hits` it compares every shot with every enemy. In `game` it uses a simple grid, because no one would ship that many comparisons.

The tuned version is what an expert would write for speed. Each field has its own list, `hits` and `game` use a grid sorted by place, and languages with SIMD work on four numbers at a time (C# uses as many as the processor allows). A removed shot is replaced by the last one. Each compiler gets its fastest release settings; they are in [run.py](run.py). All programs are built for any 64-bit PC, so none uses newer instructions such as AVX, except where C#, JavaScript and LuaJIT compile for the processor they run on. One extra row shows C++ built for only the processor it runs on.

Noira has one version, because its compiler does the tuning. It is in both tables.

At the end, each program adds up a hash of every entity's exact numbers. Noira, Rust, C++, Zig, Odin, Go and C# must give the same hash. TypeScript, Lua, Luau and GDScript count with 64-bit numbers and round differently, so for them the sum of all numbers has to agree to one part in a million.

## Limits

- Nothing here draws, plays sound or uses a physics engine, and those take most of the time in many games.
- Swift is missing, because it needs a large install on Windows.
- Godot runs from its editor program, whose scripts can be slower than in an exported game.
- We wrote all versions and know some of these languages better than others. If you can make one faster and it still gives the same answer, please send it.

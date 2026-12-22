# Benchmarks

One small game and four single rules, written in Noira and other languages. A frame of a game at 60 frames a second has 16.7 ms for everything.

`game` is the one that counts most, because it has everything at once: 10,000 enemies hunt the player and slow down in a crowd, the player fires 100 shots a frame, and an enemy dies after three hits, scores a point, bursts into eight sparks and comes back somewhere else. About 8,700 shots and 1,500 sparks are in the air. It's written in Noira, Rust, C++, C, Zig and Odin. The [Noira version](rules/game/main.noira) is 86 lines.

The four rules are in thirteen other languages:

- `chase`: 10,000 enemies walk toward the player.
- `follow`: 10,000 enemies each walk toward another enemy.
- `hits`: 1,000 moving shots look for enemies within 8 pixels, out of 10,000.
- `spray`: a gun fires 100 shots a frame, and each disappears after one or two seconds. About 9,500 are alive at once.

Lower is better in all of these. They were measured on a Core i7-14700K, and **★** marks the best in each row:

| ms per frame, ↓ lower is better | Noira | C | C++ (AVX2) | Rust | Zig | Odin | C# | TypeScript | GDScript |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Whole game, tuned by hand | 0.538 | 0.189 | **0.133 ★** | 0.199 | 0.187 | 0.192 |  |  |  |
| Whole game, plain code | **0.538 ★** | 0.581 | 0.572 | 0.656 | 0.582 | 0.607 |  |  |  |
| 10,000 enemies walk to the player, tuned by hand | 0.0063 | **0.0057 ★** | 0.0061 | 0.0059 | 0.0058 | 0.006 | 0.027 | 0.04 | 0.907 |
| 10,000 enemies walk to the player, plain code | **0.0063 ★** | 0.017 | 0.01 | 0.017 | 0.015 | 0.017 | 0.041 | 0.041 | 3.47 |
| 10,000 enemies walk to each other, tuned by hand | 0.014 | **0.0067 ★** | 0.0075 | 0.0072 | 0.0068 | 0.0074 | 0.039 | 0.04 | 1.07 |
| 10,000 enemies walk to each other, plain code | **0.014 ★** | 0.015 | 0.015 | 0.015 | 0.015 | 0.015 | 0.042 | 0.041 | 4.74 |
| 1,000 shots look for enemies, tuned by hand | 0.097 | 0.043 | **0.041 ★** | 0.057 | 0.043 | 0.042 | 0.069 | 0.068 | 1.35 |
| 1,000 shots look for enemies, plain code | **0.097 ★** | 3.3 | 5.63 | 3.2 | 3.62 | 3.32 | 7.22 | 8.31 | 742 |
| 100 new shots a frame, tuned by hand | 0.0084 | **0.0049 ★** | 0.0063 | 0.0073 | 0.0055 | 0.0071 | 0.019 | 0.021 | 0.561 |
| 100 new shots a frame, plain code | 0.0084 | 0.01 | 0.037 | 0.036 | **0.0073 ★** | 0.011 | 0.065 | 0.078 | 2.54 |

"Plain code" is what most people would write first, and "tuned by hand" is what an expert would write for speed. Noira has only one version, because its compiler does the tuning, so it has the same number in both rows. C++ (AVX2) is built for only this processor. An empty cell means that nobody has written the game in that language yet.

In plain code, Noira 0.0.14 has the fastest game: 0.54 ms, where C++ needs 0.57 and Rust 0.66. It also wins three of the four rules. The compiler lays out the data, builds a grid and works on eight entities at a time without being asked.

Tuned by hand, the game is still far ahead of Noira: 0.13 ms in C++ with AVX2, a quarter of Noira's time, and 0.19 to 0.2 in C, Zig, Odin and Rust without it. In the rules, the best tuned version is between 1.1 and 2.4 times as fast as Noira.

## Charts

Noira is orange, and the best result is on top with a gold band. An axis is logarithmic, and says so, when the slowest takes more than ten times as long as the fastest.

### Whole game

![Whole game, plain code: Noira is first with 0.538 ms](charts/game_plain.svg)

![Whole game, tuned by hand: C++ with AVX2 is first with 0.133 ms, and Noira last with 0.538](charts/game_tuned.svg)

Version 0.0.12 took 1.46 ms here. The tuned versions got faster too, because we rewrote them: C++ with AVX2 went from 0.25 to 0.13.

### Plain code

![10,000 enemies walk to the player, plain code](charts/chase_plain.svg)

![10,000 enemies walk to each other, plain code](charts/follow_plain.svg)

![1,000 shots look for enemies, plain code](charts/hits_plain.svg)

![100 new shots a frame, plain code](charts/spray_plain.svg)

Noira's lead in the third one comes from its grid. The others compare every shot with every enemy.

### Tuned by hand

![10,000 enemies walk to the player, tuned by hand](charts/chase_tuned.svg)

![10,000 enemies walk to each other, tuned by hand](charts/follow_tuned.svg)

![1,000 shots look for enemies, tuned by hand](charts/hits_tuned.svg)

![100 new shots a frame, tuned by hand](charts/spray_tuned.svg)

[The results for 0.0.14](results/i7-14700k-noira-0.0.14.md) have every number. There are also some for [0.0.12](results/i7-14700k-noira-0.0.12.md), [0.0.11](results/i7-14700k-noira-0.0.11.md) and [0.0.10](results/i7-14700k-noira-0.0.10.md). `hits` got a little slower since 0.0.12, from 0.088 to 0.097 ms, because its grid now holds more to make searches in a crowd fast.

## Run them yourself

```
python benchmarks/run.py
```

You need Python 3 and [Rust](https://rustup.rs). Every other language is tested when its compiler is on the `PATH`, and named at the end when it isn't: `clang` (for C++, C and Nim), `zig`, `odin`, `ldc2` (for D), `nim`, `go`, `dotnet`, `node`, `bun`, `luajit` and `luau`. Microsoft's C++ compiler and Steam's Godot are found where they install themselves. For another Godot, set `GODOT` to its path. Go only works on Windows here, because its own clock is too coarse and the benchmark asks Windows instead.

Five rounds take about six minutes, most of it for GDScript, Lua and Noira without compiling. `--rounds 1` is quicker, and `--only noira,rust` tests just those. A full run saves its tables in [results/](results), named after the processor and the version of Noira, so you can compare versions. `python benchmarks/charts.py benchmarks/results/NAME.json` draws the charts from one of them and prints the first table. It exits with 1 if a language doesn't build or gives a different answer.

On processors with fast and slow cores, Windows moves programs between them and the times can double. So the script keeps every program on the fast cores. Close other programs first anyway.

## What every version does

Each version runs a rule as a whole frame: the rule first, then every moving thing moves by its speed. It plays 600 frames (120 for `hits`) and reports the median of the second half. The tables show the median of all rounds, but a program that needs more than 20 seconds runs only once.

The plain version is what most people would write first: a list of structs or objects and a simple loop. In `hits` it compares every shot with every enemy. In `game` it uses a simple grid, because no one would ship that many comparisons.

The tuned version is what an expert would write for speed. Each field has its own list, `hits` and `game` use a grid sorted by place, and languages with SIMD work on four numbers at a time (C# uses as many as the processor allows). A removed shot is replaced by the last one. Each compiler gets its fastest release settings; they are in [run.py](run.py). All programs are built for any 64-bit PC, so none uses newer instructions such as AVX, except where C#, JavaScript and LuaJIT compile for the processor they run on. A Noira program has both kinds of code and picks AVX2 when the processor has it. One extra row shows C++ built for only the processor it runs on.

The tuned `game` goes furthest, because it's the one Noira has to beat:

- The enemies are sorted again in every frame, so that those close together on the map are close together in memory.
- The map is divided into squares a little wider than 16 pixels. Everyone within 16 is then always in 3 by 3 squares, and everyone within 8 in 2 by 2.
- A search always tests eight enemies in every line of squares, and masks out those that don't belong. Asking how many there are first is slower, because the processor often guesses the answer wrong.
- Whether an enemy is dead or touches the player is tested for four at once, and only those enemies get any more attention.
- On a processor with AVX2, C++ and C take eight at a time instead of four. The row for this processor only shows it for C++.

At the end, each program adds up a hash of every entity's exact numbers. Noira, Rust, C++, C, Zig, Odin, D, Nim, Go and C# must give the same hash. TypeScript, Lua, Luau and GDScript count with 64-bit numbers and round differently, so for them the sum of all numbers has to agree to one part in a million.

## Limits

- Nothing here draws, plays sound or uses a physics engine, and those take most of the time in many games.
- Swift is missing, because it needs a large install on Windows. [Jai](https://en.wikipedia.org/wiki/Jai_(programming_language)) is missing because its compiler is a closed beta, and [Mojo](https://mojolang.org/docs/faq/) because it only runs on Windows inside Linux (WSL).
- Godot runs from its editor program, whose scripts can be slower than in an exported game.
- We wrote all versions and know some of these languages better than others. If you can make one faster and it still gives the same answer, please send it.

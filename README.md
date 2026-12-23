<p align="center"><img src="https://raw.githubusercontent.com/kynthesis/Noira/main/assets/logo/noira_logo.png" alt="Noira logo: a cream cat sitting between two grey curly braces" width="320"></p>

# Noira

An open-source, AI-first programming language for games, built on Rust for [NoirEngine](https://github.com/kynthesis/NoirEngine). Designed for less code, instant reloads and fast native builds.

**Status:** early design, not usable yet. Noira can check a game file, run its rules without a window and compile them to a program. It can't draw or play sound yet. The syntax will change.

## What it looks like

Every enemy walks toward the player and stops when it gets close:

```
noira 1
component Enemy speed=30

on tick
  for enemy in all Enemy
    let dx = player.x - enemy.x
    let dy = player.y - enemy.y
    let far = sqrt(dx * dx + dy * dy)
    if far > 4
      enemy.vx = dx / far * enemy.speed
      enemy.vy = dy / far * enemy.speed
    else
      enemy.vx = 0
      enemy.vy = 0
```

[examples/](https://github.com/kynthesis/Noira/tree/main/examples) has this file, three small games ([Asteroids](https://github.com/kynthesis/Noira/blob/main/examples/asteroids/main.na), [Flappy](https://github.com/kynthesis/Noira/blob/main/examples/flappy/main.na) and [Swarm](https://github.com/kynthesis/Noira/blob/main/examples/swarm/main.na)) and two more short rules.

## Install

You need [Rust](https://rustup.rs) 1.88 or newer.

```
cargo install noira
```

The examples are in [the repository](https://github.com/kynthesis/Noira), so clone it to try the commands below.

## Check a file

```
noira check examples/flappy/main.na
```

The name of a Noira file can end in `.na`, `.noi` or `.noira`, and they all mean the same. If you don't name a file, `noira` looks for `main` in the current folder with each of those endings, in that order.

Noira also reads the `main.scene` next to the file, so it knows which entities exist and what they have. It lists every mistake with its line and column, and suggests a fix when it can:

```
main.na:10:35: a thing with `Enemy` has no field `sped`. Did you mean `speed`? Its fields are speed, vx, vy, x, y.
main.na:13:18: expected a number, but this is text.
```

If the file has syntax errors, it lists all of those first, and checks names and types once they are fixed. Programs still stop at the first syntax error. The exit code is 0 when the file is fine, 1 when it has mistakes and 2 when a file can't be read.

## Run a file

```
noira run examples/chase/main.na
```

This plays the game at 60 frames a second, without a window and without input, and prints a hash of its state once a second. Edit `main.na` or `main.scene` while it runs, and the game picks up the change when you save. Values the game has changed stay as they are, such as an enemy's position. Values it hasn't touched follow the file, so a new `speed=60` works at once. If the new version has a mistake, Noira prints it and the game plays on with the old one.

To test a game, play recorded input as fast as possible:

```
noira run examples/flappy/main.na --replay examples/flappy/exam.replay
```

At the end it prints a hash of the game's state and what each text in the scene says:

```
1125 frames, hash ff058efabd128894
score: SCORE 10
```

When two runs end with different hashes, add `--hashes` to both. That prints the hash after every frame, so you can see where they start to differ.

The same file and input always give the same hashes on the same version of Noira. This replay and the one for Swarm were recorded with the Rust versions of these games in NoirEngine, and both match every checkpoint in the recordings here. `--frames 600` plays 600 frames without input.

A mistake that only shows while the game runs, such as an index past the end of a list, stops it with the line and column.

## Build a program

```
noira build examples/swarm/main.na
```

This turns the game into Rust code in a `build` folder next to it, has Cargo compile that, and prints where the program is. The scene is built in. The program has no window yet, so it takes the same `--frames`, `--replay` and `--hashes` options as `noira run` and prints the same.

The tests play every example both ways, along with 40 randomly changed programs, and compare each frame.

## Write a program

A file with `fn main()` is a program instead of a game. It runs once, and has `while`, recursion, records, whole numbers, text functions and files, which games leave out:

```
noira 1
fn main()
  for name in args()
    print("Hello " + name)
```

`noira build hello.na --out hello.exe` builds it. We are using this to write Noira's own compiler in Noira, in [compiler/](https://github.com/kynthesis/Noira/tree/main/compiler). It can build programs for Windows on x64, for Linux on x64 and ARM, and for Macs, itself included, and it can check and build games. `--for linux` builds for Linux on x64 from any of them, `--for linux-arm` for Linux on ARM, `--for mac` for Macs with an Apple processor, and `--for mac-intel` for older ones. macOS may refuse to open such a program when it was downloaded, because no registered developer signed it. `--for web` makes WebAssembly, which browsers run. There is no page around it yet: [tests/web.mjs](https://github.com/kynthesis/Noira/blob/main/tests/web.mjs) runs it with Node, and shows the ten functions that a page has to bring. The games it builds play exactly like the others. On x64 processors with AVX2, most of our benchmarks run about as fast as when Rust builds them. On the two ARM machines that we could try, one with Linux and one Mac, all five ran faster than that. So did the three that we tried in Node, which runs WebAssembly like a browser does. Such a game needs a browser from the spring of 2023 or later. On older x64 processors, large games are slower. `bootstrap.bat` rebuilds it without Rust, starting from [an earlier release of it](https://github.com/kynthesis/Noira/releases/tag/compiler-v0.0.32), which the file `stage0` names. `bootstrap.bat verify` also starts from the Rust compiler and only accepts the result when both ways give the same bytes, because a compiler with a hidden backdoor could copy itself into every new one. [FEATURES.md](https://github.com/kynthesis/Noira/blob/main/FEATURES.md) lists what games and programs can do, and what each version added.

## How it compares

One small game with 10,000 enemies, written in six languages and timed on one PC. Noira is the orange bar and the best result is on top with a gold band.

![Whole game, plain code: Noira is first with 0.221 ms](https://raw.githubusercontent.com/kynthesis/Noira/main/benchmarks/charts/game_plain.svg)

![Whole game, tuned by hand: C++ with AVX2 is first with 0.091 ms, and Noira last with 0.221](https://raw.githubusercontent.com/kynthesis/Noira/main/benchmarks/charts/game_tuned.svg)

![1,000 shots look for enemies, plain code: Noira is first with 0.071 ms](https://raw.githubusercontent.com/kynthesis/Noira/main/benchmarks/charts/hits_plain.svg)

**★** marks the best in each row. The four rules below the game are in more languages.

| ms per frame, ↓ lower is better | Noira | C | C++ (AVX2) | Rust | Zig | Odin | C# | TypeScript | GDScript |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Whole game, tuned by hand | 0.221 | 0.135 | **0.091 ★** | 0.136 | 0.136 | 0.144 |  |  |  |
| Whole game, plain code | **0.221 ★** | 0.583 | 0.571 | 0.662 | 0.583 | 0.605 |  |  |  |
| 10,000 enemies walk to the player, tuned by hand | 0.0064 | **0.0058 ★** | 0.006 | 0.0059 | **0.0058 ★** | 0.006 | 0.027 | 0.04 | 0.907 |
| 10,000 enemies walk to the player, plain code | **0.0064 ★** | 0.016 | 0.01 | 0.017 | 0.016 | 0.016 | 0.041 | 0.041 | 3.54 |
| 10,000 enemies walk to each other, tuned by hand | 0.014 | **0.0067 ★** | 0.0073 | 0.0071 | 0.0068 | 0.008 | 0.038 | 0.039 | 1.07 |
| 10,000 enemies walk to each other, plain code | **0.014 ★** | 0.015 | 0.015 | 0.015 | 0.015 | 0.015 | 0.042 | 0.041 | 4.73 |
| 1,000 shots look for enemies, tuned by hand | 0.071 | 0.043 | 0.042 | 0.057 | 0.042 | **0.041 ★** | 0.067 | 0.068 | 1.35 |
| 1,000 shots look for enemies, plain code | **0.071 ★** | 3.28 | 5.63 | 3.26 | 3.48 | 3.26 | 7.2 | 9.09 | 750 |
| 100 new shots a frame, tuned by hand | 0.0084 | 0.0057 | 0.0064 | 0.0074 | **0.0046 ★** | 0.0073 | 0.019 | 0.02 | 0.563 |
| 100 new shots a frame, plain code | 0.0084 | 0.01 | 0.036 | 0.035 | **0.0073 ★** | 0.011 | 0.065 | 0.066 | 2.55 |

Written the way most people would, the game is fastest in Noira, about 2.6 times as fast as in C++. An expert who tunes it by hand still gets it 2.4 times as fast as Noira in C++ with AVX2, and about 1.6 times in C, Rust or Zig without it. Noira has the same number in both rows, because its compiler does the tuning. All of this was measured with Noira 0.0.24. [The benchmarks](https://github.com/kynthesis/Noira/tree/main/benchmarks) have ten charts, all the languages and how everything was measured.

## Speed

The first three are examples with 10,000 enemies. The numbers are milliseconds per frame, so lower is better.

| Rule | Rust with structs | Rust with columns | Noira, compiled |
| --- | ---: | ---: | ---: |
| `chase`: every enemy walks toward the player | 0.027 | 0.027 | 0.007 |
| `follow`: every enemy walks toward another enemy | 0.036 | 0.033 | 0.027 |
| `hits`: 1,000 shots look for enemies nearby | 9.6 | 0.088 | 0.12 |
| `shots`: 100 new ones every frame, 9,500 in all | 0.025 | not written | 0.016 |

Noira still takes about a third longer than the Rust grid on `hits`. Versions 0.0.5 to 0.0.9 of this page said it was faster there, which was wrong: only the Rust version had to build its grid again in every run. The first Rust version keeps each enemy in a struct and, for `hits`, compares every shot with every enemy. The second keeps each field in its own list and uses a grid for `hits`. It has no hand-written SIMD, which could make it faster. Noira works on eight entities at a time where a rule allows it, or four on a processor without AVX2, and builds the grid by itself.

These numbers come from one PC with a Ryzen 7 5700X3D, and they cover only the rules, not a whole game. `shots` is the exception: it includes moving everything. `cargo bench` measures them on your machine, and checks that the versions give the same results.

## Use it from Rust

A program can keep the game's state itself and let Noira run only the rules. Implement `noira::Host` for your state, list its components for `check_with`, and call `rules.run(Event::Tick, &mut host)` every frame. NoirEngine runs Noira games this way while you work on them. The calls can still change between versions.

For an exported game, `noira::compile_module(&rules, "main.na")` turns the rules into a Rust module with `start`, `tick` and `late`. They work directly on the entities in NoirEngine's memory, so nothing is copied. With 10,000 enemies walking to the player, one frame of the rules took 0.022 ms this way on the PC above, against 12 ms when NoirEngine runs the same file live. `noir export` uses it. It needs NoirEngine 0.0.164 or newer. Compiled rules can't use components that a game adds in Rust. If they stop at a mistake, the changes they made before it in that frame stay.

[The comparison](https://github.com/kynthesis/Noira/blob/main/docs/language-comparison.md) shows what each language has and lacks. [The exam](https://github.com/kynthesis/Noira/tree/main/exam) scores each version of Noira on 42 checks.

## The language so far

- The first line is `noira 1`. Blocks are indented by two spaces. `# ` starts a comment, and `#4cb05a` is a color.
- `component Enemy speed=30 target:Enemy` declares data. A field's starting value gives its type: number, true/false, text or color. `every:whole=90` holds a whole number, and `target:Enemy` refers to another thing that has an `Enemy`. Component names start with a capital letter and all other names with a small one.
- `on start` runs once. `on tick` runs every frame before physics, and `on late` runs after it.
- `thing.speed` reads a field. `x y`, `vx vy` and `w h` are short for the fields of `Position`, `Velocity` and `Sprite`. If two components of a thing share a field name, write `thing.Enemy.hp`.
- Entities in the scene can be used by their id, like `player` above.
- `let` makes a name and `=` changes it. There are also `if`, `else if`, `else`, `and`, `or`, `not`, `break`, `continue`, `return` and `fn`.
- `for enemy in all Enemy` visits every enemy. Add `near shot within 8` to visit only the close ones. `for i in 0..4` counts from 0 to 3.
- `spawn` makes a new entity from the component lines under it, and `destroy(enemy)` removes one. A loop that is already running doesn't visit what is spawned inside it.
- A target starts out empty, and what it refers to can be destroyed. So check it with `if enemy.target` before you use `enemy.target.x`. Noira reports the lines where you didn't.

Noira has no `while` loop and no recursion, so every tick finishes. It has no global variables either: all game state lives in components, where saves and replays can find it.

## What's next

1. Compare the hashes on the web and Android too. Windows, macOS and Linux are compared for every version.
2. Settle the syntax, so that a game file that works keeps working.

Outside NoirEngine, Noira knows only these components of the engine: `Position`, `Velocity`, `Sprite`, `Text`, `Counter`, `Again`, `Move` and `Clamp`. It names any others in the scene and leaves them out.

## Sponsor

If Noira is useful to you, you can [sponsor its development on GitHub](https://github.com/sponsors/kynthesis).

## License

[Apache 2.0](https://github.com/kynthesis/Noira/blob/main/LICENSE)

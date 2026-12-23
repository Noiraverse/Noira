<p align="center"><img src="https://raw.githubusercontent.com/Noiraverse/Noira/main/assets/logo/noira_logo.png" alt="Noira logo: a cream cat sitting between two grey curly braces" width="320"></p>

# Noira

An open-source, general-purpose programming language, made for AI first and inspired by Rust and Rattle. An AI should need few tokens to learn it, to write it and to start working in code it has never seen. So Noira has familiar words, one short line for each mistake, and a compiler that is a single file.

Noira's compiler is written in Noira and builds itself.

**Status:** early development, and the syntax can still change. You can write command-line tools and games for Windows, Linux and Mac, and build them for browsers too. Programs can't use the network or do several things at once yet, so there are no servers in Noira so far. Noira has no window, picture or sound of its own. Noice and NoirEngine, [listed below](#what-belongs-to-noira), bring those.

## What it looks like

This tool finds everything you still have to do in the files you name:

```
noira 2

# Prints each line with TODO in the files you name, and how many there are.
fn main()
  let found = 0
  for path in args()
    let rows = lines(read_file(path)) else problem
      print_error(problem.message)
      continue
    for i in 0..length(rows)
      if contains(rows[i], "TODO")
        found += 1
        print(path + ":" + text(i + 1) + ": " + trim(rows[i]))
  print(text(found) + " left to do")
```

`noira build todo.na` makes a program of it in the folder `build`:

```
$ build/todo notes.txt
notes.txt:2: TODO: water the plants
notes.txt:4: TODO: call Mai
2 left to do
```

`else` says what to do when something goes wrong, here when a file can't be read. It came in 0.1.66, so the download below doesn't have it yet.

Games are another use. They have rules that run in every frame. Here every enemy walks toward the player and stops when it gets close:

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

[examples/](https://github.com/Noiraverse/Noira/tree/main/examples) has this file, three small games ([Asteroids](https://github.com/Noiraverse/Noira/blob/main/examples/asteroids/main.na), [Flappy](https://github.com/Noiraverse/Noira/blob/main/examples/flappy/main.na) and [Swarm](https://github.com/Noiraverse/Noira/blob/main/examples/swarm/main.na)) and two more short rules. The largest program in Noira is its own compiler, in [compiler/](https://github.com/Noiraverse/Noira/tree/main/compiler).

## What belongs to Noira

| Name | What it is |
|---|---|
| Noira | The language and its compiler, in this repository |
| [Noi](https://github.com/Noiraverse/Noi) | The package manager. Its first release isn't out yet |
| [Noice](https://github.com/Noiraverse/Noice) | A library for windows and everything you see in them. It works on Windows, Linux and Macs |
| noirengine | A game framework, for games written in Noira. It's still being built |
| [NoirEngine](https://github.com/Noiraverse/NoirEngine) | The game engine |

## Install

Download one file. Noira needs nothing else, no other compiler and no linker.

| System | File |
|---|---|
| Windows | [noira.exe](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.1.53/noira.exe) |
| Linux | [noira](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.1.53/noira) |
| Linux on ARM | [noira-linux-arm](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.1.53/noira-linux-arm) |
| Mac with an Apple processor | [noira-mac](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.1.53/noira-mac) |
| Mac with an Intel processor | [noira-mac-intel](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.1.53/noira-mac-intel) |

Rename it to `noira` and put it into a folder on your `PATH`. On Linux and Macs, run `chmod +x noira` first. `noira version` then prints `noira 0.1.53`.

Windows may warn about the file and macOS may block it, because no registered developer signed it. [The release](https://github.com/Noiraverse/Noira/releases/tag/compiler-v0.1.53) says how to open it on a Mac and has the SHA-256 of each file.

The commands below use the examples in [the repository](https://github.com/Noiraverse/Noira), so clone it to try them. To build the newest version yourself on Windows, run `bootstrap.bat` there. It takes a few seconds, starts from an earlier release and puts the compiler at `build\bootstrap\stage2.exe`.

`cargo install noira` still gives you version 0.0, whose compiler was written in Rust. It gets no new versions.

## Check a file

```
noira check examples/flappy/main.na
```

The name of a Noira file can end in `.na`, `.noi` or `.noira`, and they all mean the same. If you don't name a file, `noira` looks for `main` in the current folder with each of those endings, in that order.

For a game, Noira also reads the `main.scene` next to the file, so it knows which entities exist and what they have. It lists every mistake with its line and column, and suggests a fix when it can:

```
main.na:10:35: a thing with `Enemy` has no field `sped`. Did you mean `speed`? Its fields are speed, vx, vy, x, y.
main.na:13:18: expected a number, but this is text.
```

If the file has syntax errors, it lists all of those first, and checks names and types once they are fixed. Programs stop at the first syntax error. The exit code is 0 when the file is fine, 1 when it has mistakes and 2 when a file can't be read.

`noira check --speed` also says how each loop over things in a game runs. For the game in `benchmarks/rules/spray`:

```
benchmarks/rules/spray/main.na:18:3: eight at a time, but one at a time for those that get to one of these lines:
  benchmarks/rules/spray/main.na:21:7: `destroy` works for one thing at a time.
benchmarks/rules/spray/main.na: ok
```

A loop that runs for eight things at a time is much faster with thousands of them. When it can't, this names the first line in the way. With a few dozen things you won't notice a difference. Intel and AMD processors without AVX2 take one at a time.

## Write a program

A file with `fn main()` is a program. It runs once, and has `while`, recursion, records, lists, whole numbers, text and files:

```
noira 2
fn main()
  for name in args()
    print("Hello " + name)
```

With `noira 2` on the first line, a program gives memory back as soon as nobody needs it, so it can stay open for hours. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) shows how. With `noira 1`, it keeps everything until it ends.

`noira build hello.na` makes a program to give away, and prints where it is. `--for linux`, `--for mac` and so on make it for another system.

Two more commands came in 0.1.55, so the download above doesn't have them yet. `noira run hello.na An Mai` builds the program and runs it with two names. `noira test` runs its functions whose names begin with `test_`, where `expect(add(1, 2) == 3)` says what it got when that is wrong.

Noira's own compiler is such a program, in [compiler/](https://github.com/Noiraverse/Noira/tree/main/compiler). It writes the machine code itself, for x64, ARM and WebAssembly. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) lists what games and programs can do, and what each version added.

A compiler that builds itself could have a hidden backdoor that it copies into every new one. So `bootstrap.bat verify` also starts from a second compiler, the last one that was written in Rust, and only accepts the result when both ways give the same bytes. GitHub does that for every change.

## Make a game

A file without `fn main()` is a game. Its rules run in every frame, and the same input always gives the same result. NoirEngine shows the game, plays its sounds and reads the keys. For now, `noira` itself also runs and builds games, as described here. That part will move to NoirEngine.

### Run a game

```
noira run examples/chase/main.na
```

This plays the game at 60 frames a second, without a window and without input, and prints a hash of its state once a second. Edit `main.na`, `main.scene` or a file that the game uses while it runs, and the game picks up the change when you save. Values the game has changed stay as they are, such as an enemy's position. Values it hasn't touched follow the file, so a new `speed=60` works at once. If the new version has a mistake, Noira prints it and the game plays on with the old one.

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

### Build a game

```
noira build examples/swarm/main.na
```

This puts a program of the game into a `build` folder next to it, and prints where it is. That takes about a tenth of a second for the examples. The scene is built in. The program has no window yet, so it takes the same `--frames`, `--replay` and `--hashes` options as `noira run` and prints the same.

`--for` makes it for another system, such as `--for linux` or `--for mac`. The program plays exactly the same there. `--for web` makes WebAssembly, for browsers from the spring of 2023 or later. There is no page around it yet: [tests/web.mjs](https://github.com/Noiraverse/Noira/blob/main/tests/web.mjs) runs it with Node, and shows the ten functions that a page has to bring.

For every change to Noira, GitHub plays 200 random games on Windows, Linux and macOS and compares their hashes.

### Use it in an engine

`noira build main.na --library` turns the rules of a game into a library: a `.dll`, `.so`, `.dylib` or `.wasm`. The engine keeps all things in its own memory and calls the library for each event. The library never talks to the system. With `--engine FILE`, rules can also use components that only the engine has. [tests/library.py](https://github.com/Noiraverse/Noira/blob/main/tests/library.py) is a small engine that does all of this.

Programs that aren't games can be libraries too: write `export fn` instead of `fn`, and other languages can call that function. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) says how.

On desktop, NoirEngine builds these libraries with this compiler. For the web and Android it still uses the last Noira that was written in Rust.

[The comparison](https://github.com/Noiraverse/Noira/blob/main/docs/language-comparison.md) shows what each language has and lacks. [The exam](https://github.com/Noiraverse/Noira/tree/main/exam) scores each version of Noira on 42 checks.

### The language so far

- The first line is `noira 1`. Blocks are indented by two spaces. `# ` starts a comment, and `#4cb05a` is a color.
- `component Enemy speed=30 target:Enemy` declares data. A field's starting value gives its type: number, true/false, text or color. `every:whole=90` holds a whole number from -2,147,483,648 to 2,147,483,647, which counts exactly and stops at those limits. `target:Enemy` refers to another thing that has an `Enemy`. Component names start with a capital letter and all other names with a small one.
- `use patrol` adds the file `patrol.na` next to this one, or a library from the folder `libraries`. A library's functions have its name in front: `patrol.turn(guard)`. Only the first file can have `on start`, `on tick` and `on late`.
- `on start` runs once. `on tick` runs every frame before physics, and `on late` runs after it.
- `thing.speed` reads a field. `x y`, `vx vy` and `w h` are short for the fields of `Position`, `Velocity` and `Sprite`. If two components of a thing share a field name, write `thing.Enemy.hp`.
- Entities in the scene can be used by their id, like `player` above.
- `let` makes a name and `=` changes it. There are also `if`, `else if`, `else`, `and`, `or`, `not`, `break`, `continue`, `return` and `fn`. Your own functions win over built-in ones with the same name.
- `for enemy in all Enemy` visits every enemy. Add `near shot within 8` to visit only the close ones, or `touching shot` for those whose box touches the shot's. The box is the engine's `Collider`, or without one the `Sprite`, and it doesn't turn with the thing. `for i in 0..4` counts from 0 to 3.
- `spawn` makes a new entity from the component lines under it, and `destroy(enemy)` removes one. A loop that is already running doesn't visit what is spawned inside it. To do something with the new entity, write `let rocket = spawn` and use `rocket` below the block. To keep it for later frames, store it in a target: `player.pet = rocket`.
- A target starts out empty, and what it refers to can be destroyed. So check it with `if enemy.target` before you use `enemy.target.x`. Noira reports the lines where you didn't.

Noira has no `while` loop and no recursion, so every tick finishes. It has no global variables either: all game state lives in components, where saves and replays can find it.

## How it compares

So far we have only compared games, so these numbers say little about other programs. This is one small game with 10,000 enemies, written in six languages and timed on one PC. Noira is the orange bar and the best result is on top with a gold band.

![Whole game, plain code: Noira is first with 0.129 ms](https://raw.githubusercontent.com/Noiraverse/Noira/main/benchmarks/charts/game_plain.svg)

![Whole game, tuned by hand: C++ with AVX2 is first with 0.078 ms, and Noira second with 0.129](https://raw.githubusercontent.com/Noiraverse/Noira/main/benchmarks/charts/game_tuned.svg)

![1,000 shots look for enemies, plain code: Noira is first with 0.043 ms](https://raw.githubusercontent.com/Noiraverse/Noira/main/benchmarks/charts/hits_plain.svg)

**★** marks the best in each row. The four rules below the game are in more languages.

| ms per frame, ↓ lower is better | Noira | C | C++ (AVX2) | Rust | Zig | Odin | C# | TypeScript | GDScript |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Whole game, tuned by hand | 0.129 | 0.134 | **0.078 ★** | 0.135 | 0.136 | 0.144 |  |  |  |
| Whole game, plain code | **0.129 ★** | 0.583 | 0.571 | 0.657 | 0.584 | 0.605 |  |  |  |
| 10,000 enemies walk to the player, tuned by hand | 0.0059 | **0.0057 ★** | 0.006 | 0.0058 | 0.0058 | 0.006 | 0.026 | 0.039 | 0.906 |
| 10,000 enemies walk to the player, plain code | **0.0059 ★** | 0.017 | 0.01 | 0.017 | 0.016 | 0.016 | 0.041 | 0.041 | 3.5 |
| 10,000 enemies walk to each other, tuned by hand | 0.0078 | 0.0071 | 0.0074 | 0.0071 | **0.0068 ★** | 0.0074 | 0.039 | 0.039 | 1.08 |
| 10,000 enemies walk to each other, plain code | **0.0078 ★** | 0.015 | 0.015 | 0.015 | 0.015 | 0.015 | 0.041 | 0.041 | 4.72 |
| 1,000 shots look for enemies, tuned by hand | 0.043 | 0.042 | 0.042 | 0.053 | 0.042 | **0.041 ★** | 0.067 | 0.068 | 1.35 |
| 1,000 shots look for enemies, plain code | **0.043 ★** | 3.27 | 5.61 | 3.2 | 3.48 | 3.26 | 7.18 | 8.25 | 736 |
| 100 new shots a frame, tuned by hand | 0.0067 | 0.0054 | 0.0063 | 0.0071 | **0.0046 ★** | 0.0069 | 0.019 | 0.02 | 0.56 |
| 100 new shots a frame, plain code | **0.0067 ★** | 0.01 | 0.036 | 0.035 | 0.0073 | 0.011 | 0.065 | 0.058 | 2.49 |

Written the way most people would, the game is fastest in Noira, about 4.5 times as fast as in C++. The four rules are fastest in Noira too.

C++ tuned by hand is still ahead when it uses AVX2: it plays the whole game 1.6 times as fast as Noira. The tuned C, Rust, Zig and Odin take slightly longer than Noira there, but they do without AVX2, which Noira uses. In all four rules, at least one tuned version is faster than Noira. The lead is 3% when enemies walk to the player and 46% with new shots, where Zig is first.

Noira has the same number in both rows, because its compiler does the tuning. The game keeps the enemies' health as a plain number. As a `whole` field, it makes the game 14% slower in 0.1.24. Since 0.1.31 that costs nothing. Since 0.1.37 it doesn't either when a rule adds or takes away a field that is a plain number.

All of this was measured with Noira 0.1.24, which is as fast as 0.1.15 here. [The benchmarks](https://github.com/Noiraverse/Noira/tree/main/benchmarks) have ten charts, all the languages and how everything was measured.

On processors without AVX2, games play the same but large ones are slower.

## What's next

1. Run in NoirEngine without Rust, and on Android.
2. Settle the syntax, so that a game file that works keeps working.

Outside NoirEngine, Noira knows only these components of the engine: `Position`, `Velocity`, `Sprite`, `Text`, `Counter`, `Again`, `Move` and `Clamp`. It names any others in the scene and leaves them out.

## Sponsor

If Noira is useful to you, you can [sponsor its development on GitHub](https://github.com/sponsors/kynthesis).

## License

[Apache 2.0](https://github.com/Noiraverse/Noira/blob/main/LICENSE)

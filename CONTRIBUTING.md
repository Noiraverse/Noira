# Working on Noira

Noira is a small programming language for games, made for [NoirEngine](https://github.com/kynthesis/NoirEngine). This crate is both a library and the `noira` command (`check`, `run`, `build`). The README describes the language.

## Commands

```
cargo fmt --check                                  # CI fails on this
cargo clippy --all-targets -- -D warnings          # and on any warning
cargo test
cargo test --test check good_code_passes           # one test
cargo test --test twins -- --nocapture             # interpreter against compiled games
cargo bench                                        # compiled rules against Rust written by hand

cargo run -- check examples/flappy/main.na
cargo run -- run examples/flappy/main.na --replay examples/flappy/exam.replay
cargo run -- build examples/swarm/main.na          # writes a Cargo project to build/ next to the file
cargo run -- build compiler/first.noira --out target/noira1.exe   # Noira's compiler in Noira
bootstrap.bat                                      # the compiler, built by the last version of itself, without Rust
bootstrap.bat verify                               # also from Rust, and both must give the same bytes
```

- `NOIRA_TWINS=500` tries more random programs than the usual 40, and `NOIRA_SEED=2` tries others. Use both after changing code generation.
- `NOIRENGINE=../NoirEngine cargo test --test inside` tests `compile_module` in the real engine. Without `NOIRENGINE`, that test passes without doing anything.
- `cargo run --release --manifest-path exam/Cargo.toml` scores Noira on 42 checks. It needs Python 3 and `gh`. `--only speed` runs a part of it, `--list` shows the items.
- `python benchmarks/run.py --only noira,rust --rounds 1` compares with other languages. A full run writes to `benchmarks/results/`, and `benchmarks/charts.py` draws the charts from that.

## Programs, and Noira in Noira

The goal is that Noira builds itself, and that Rust goes away. A file with `fn main()` is a *program*, not a game. Programs have their own small parser, checker and code writer in `src/program/` and share only `lex.rs` with games. `runtime.rs` there is a template, like the ones below.

- `compiler/` is the new compiler, written in Noira. Each part must do exactly what its Rust twin does, with the same error messages: change both. `tests/program.rs` compares what `noira1 tokens FILE`, `tree FILE` and `typed FILE` print with `program_tokens`, `program_tree` and `program_typed`.
- `compiler/game_lex.noira`, `game_parse.noira`, `game_scene.noira` and `game_check.noira` read and check games, like `lex.rs`, `parse.rs`, `scene.rs` and `check.rs`. `tests/noira_games.rs` compares `game-tree FILE` and `game-typed FILE` with `game_tree` and `game_typed`, on the examples and on thousands of broken versions of them.
- `compiler/game_write.noira` turns a checked game into a program in Noira, which `game-source FILE` prints. Then that is built like any other program, together with `game_runtime.noira`. `tests/noira_plays.rs` plays the same games as `tests/twins.rs` this way and compares every frame. It plays them on Windows and Linux. On Linux, `NOIRA_WINE` can name a script that starts Wine, to play the ones for Windows there.
- `compiler/game_plan.noira` finds out what each loop of a game reads and writes, which loops can run their turns in any order, and which can be done together. It only has the facts, and says no when it isn't sure. Nothing uses it yet. `game-plan FILE` prints them, and `tests/noira_games.rs` compares that for `tests/plan` with a plan that was checked by hand.
- `tests/programs/NAME.out` has a `$ words` line for each run, then the output and the exit code.
- `compiler/lower.noira` turns each function into the form in `middle.noira`, which is the same for every processor. That is where small functions go into the ones that call them, where nothing is worked out twice, and where work leaves a loop when it can. `registers.noira` decides which values are in registers. A change there must never change a result, so run `tests/noira_plays.rs` and `tests/runtime.rs` after it.
- `compiler/x64.noira` writes machine code from that form, with `code.noira` for what every processor needs and `lanes.noira` for the loops that look at 4, 8 or 16 things at once. `pe.noira` writes the Windows `.exe`, `elf.noira` the Linux program, and `runtime.noira` goes into every program, together with `windows.noira` or `linux.noira`. `arm64.noira` does the same as `x64.noira` for ARM processors, and uses what is the same for both from there. What Linux numbers differently is in `linux_x64.noira` and `linux_arm64.noira`. `macho.noira` writes the program for Macs, with a signature from `sha256.noira`. Mac programs also get `linux.noira`, and `mac.noira` turns what it asks for into calls of `libSystem`, so a new system call there needs a line in `plain_system`. `wasm.noira` writes WebAssembly from the same form and needs no registers, with `web_wide.noira` for what works on 8 numbers at once. Its runtime files are `web.noira` and `web_lanes.noira`. A function there with `plain_` in front takes the place of the one without. These runtime files are Noira with a few extra functions for memory and the system, listed in `builtins.noira`. `windows.noira`, `linux.noira`, `mac.noira` and `web.noira` have the same functions, so change all of them. `runtime.noira` does what `runtime.rs` does, so change both.
- `compiler/library.noira` writes a library instead of a program, from what `compiler/game_library.noira` makes of a game's rules. `compiler/inside.noira` takes the place of the system there, and says how an engine hands everything over. `tests/library.py` is a small engine that does it, and `tests/library.mjs` is one for WebAssembly. Rules can also use components that only the engine has. The engine names them in a file for `--engine`, and gets a list of every change to them with its place in the game, because only it knows which values they take. `tests/library/doors.na` does that. With `--scenes`, the engine also says what the things in other scenes have, because Noira only sees the scene next to the game. NoirEngine keeps the numbers of a `Counter` with 64 bits, so a library that changes one gets them that way too, as `exact` in the list of columns. A loop that changes one never works on eight things at once, so that the changes stay in order. What a page has to bring is at the top of `wasm` in `wasm.noira`. Nothing in a library may keep the address of something that the engine lent it after an event, because the engine takes that back.
- `compiler/game_wide.noira` finds the loops of a game that can do eight things at once, as `src/fast.rs` does for Rust, and writes them with the functions in `wide.noira`. The plain loop is always there too, for processors without AVX2 and for turns that can't run that way. No call may come between two of those functions, and in such a loop every constant has to be made before the first of them, because switching between old and new instructions is very slow.
- `compiler/game_runtime.noira` is for games what `runtime.noira` is for programs. It has to give exactly the results of `shared.rs`, `alone.rs` and `compiled.rs`, so change both. `tests/runtime.rs` compares them. Two things differ, as FEATURES says: it splits the lines of a replay only at ASCII spaces, and it says in its own words that there is no such replay file.
- `compiler/play.noira` is `noira run`. It builds a game, starts it, and on a saved change builds and starts a new one. `game_live.noira` goes into every game: it saves and loads its state, and plays in real time. Each `noira run` takes the first free place `build/play-NAME-1`, `-2` and so on, and has two programs there that take turns. It talks with them through files next to those, and the comments at their tops say which.
- `compiler/reload.noira` merges a running game with a saved change. It has to do what `Game::reload` does, so change both. `tests/play.rs` compares them on random games.
- `tests/all.noira` will take the place of `cargo test` once Rust is gone, and CI runs it on Windows and Linux after removing Rust. It runs programs, games and the compiler itself, compares what they print with the `.out` files, and tests live reload. `--record` writes those files anew, for a new test or a changed message. Its first lines say how to start it and how to write a test.
- `tests/random.noira` plays random games without Rust. It compares the compiler with one that has no fast searches and loops, and CI compares the results of all systems. Use it after changing `lanes.noira`, `arm64.noira` or `game_wide.noira`. Its first lines say how. A mistake in what both compilers share doesn't show there.
- `tests/recorded.rs` works out in Rust how 213 random games, 60 random reloads and 2,800 broken files turn out, and compares that with `random_games.out`, `random_reloads.out` and `broken.out` in `tests/all`. `NOIRA_RECORD=1` writes those files. They stay when Rust goes, so that Noira still has to do the same.
- **The golden rule:** never accept or publish a `noira.exe` unless two unrelated compilers lead to the same bytes from the same source. Only `bootstrap.bat verify` checks that; stage 2 = stage 3 doesn't.
- The file `stage0` names the released compiler that everything starts from. Its releases have tags such as `compiler-v0.0.32`. Change `stage0` only after `verify` accepted that version, in a commit of its own. It only builds `compiler/first.noira`, and that builds `compiler/main.noira`. So `first.noira` and every file it uses may only have what the compiler in `stage0` and the one in Rust understand. Files that only `main.noira` uses can have anything that is in `compiler/`.
- `noira_builds_itself` compares two generations of the compiler, and what programs do when Noira and Rust build them. It only runs on Windows x64. `tests/programs/numbers.noira` takes a word to try 2 million numbers instead of 40,000.
- The compiler's source spells out bytes as numbers, such as 10 for a new line, so that nothing is known only by a compiled compiler.
- `FEATURES.md` lists every keyword and built-in function, and a test checks that. Add a section there for a version that changes what people can write.

## The rule everything follows

The same file and input must give the same state hash on every frame, to the last bit, on every OS and processor, whether the game is interpreted or compiled, with or without AVX2. They must also stop on the same mistakes with the same message. `tests/twins.rs` checks this on one machine, and CI compares the `same everywhere` lines between machines. So:

- A change to what the language does nearly always has to be made in the interpreter (`run.rs`, `game.rs`) and in the generated code (`compile.rs`, `compiled.rs`, `alone.rs`, often also `fast.rs`, `module.rs`, `inside.rs`).
- Evaluation order is part of the language; see the top of `run.rs`.
- Math that both sides use belongs in `shared.rs`. No fused multiply-add and no reordered sums. `libm` is pinned to one exact version, also in the manifest that `compile.rs` writes.
- Replays in `examples/` were recorded in NoirEngine, and `tests/run.rs` compares with its checkpoints. A changed hash there means that Noira no longer matches the engine.

## How it fits together

`lex` → `parse` (gives `ast`) → `check` (types, names, suggestions) → `rules::lower`, which replaces names with slots and component/field indexes. `lib.rs` connects these. The resulting `Rules` has three users:

1. **Interpreter:** `run.rs` runs `Rules` on any `Host`. `game.rs` is the host for `noira run`: it has the entities, NoirEngine's frame steps (steering, motion, clamping), hashing and live reload. NoirEngine has a host of its own.
2. **`compile()`**, for `noira build`: writes a whole Rust project, with a column for each field. `fast.rs` finds the loops that can safely run several entities at a time.
3. **`compile_module()`** in `module.rs`: uses the same loops from `compile.rs`, but reaches the fields in NoirEngine's own memory. `Home` says where each component is.

`engine.rs` lists the engine components that Noira knows by itself. The order matters, because the constants there index into it. With `check_with`, the host gives its own list instead.

### Files that are templates

Some files in `src/` are pasted into generated code with `include_str!`. `compiled.rs`, `alone.rs`, `inside.rs`, `lanes.rs` and `lanes8.rs` aren't modules of this crate, so `cargo build` and clippy don't check them. Only the generated programs do: run `twins`, and `inside` for `inside.rs` and `module.rs`. `shared.rs` is both a module here and copied.

- `compiled.rs` goes into every game. After it comes `alone.rs` for a program or `inside.rs` for a module in the engine.
- `lanes.rs` is cut at the line `// The instructions.`, and `lanes8.rs` replaces the rest for AVX2.
- `with_avx2()` makes the AVX2 copy of a game by editing its text line by line: it looks for lines that start with `fn `, `pub fn `, `trait ` and `impl`, and for `#[inline(always)]`. Keep to those forms in the templates and in generated code.

## Conventions here

- Commits are named `v0.0.N: What changed`, and each one raises the version in `Cargo.toml` and `Cargo.lock`.
- Error messages are for whoever wrote the game: they say where the mistake is and how to fix it. `tests/check.rs` and `tests/run.rs` compare their exact text.
- Don't tune the versions in other languages in `benchmarks/` any further, and don't loosen the marks in `exam/`. They are fixed so that versions of Noira can be compared.

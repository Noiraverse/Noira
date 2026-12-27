<p align="center"><img src="https://raw.githubusercontent.com/Noiraverse/Noira/main/assets/logo/noira_logo.png" alt="Noira logo: a cream cat sitting between two grey curly braces" width="320"></p>

# Noira

An open-source, general-purpose programming language, made for AI first and inspired by Rust and Rattle. An AI should need few tokens to learn it, to write it and to start working in code it has never seen. So Noira has familiar words, one short line for each mistake, and a compiler that is a single file.

Noira's compiler is written in Noira and builds itself. Only the part of Android apps for the keyboard, for copied text, for other apps, for sound and for the files that an app brings is Java, because Android gives those to nothing else.

**Status:** early development, and the syntax can still change. You can write command-line tools for Windows and Linux on Intel and AMD processors and for Macs with an Apple chip, and build them for browsers too. Apps for Android are new and not finished. Linux on ARM processors is paused: Noira still builds for it, but nothing is tested there for now, and new releases have no file for it. Programs can't use the network or do several things at once yet, so there are no servers in Noira so far. Noira has no window, picture or sound of its own, and doesn't run games by itself. Noice and NoirEngine, [listed below](#what-belongs-to-noira), bring those.

## What it looks like

This tool finds everything you still have to do in the files you name:

```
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

`else` says what to do when something goes wrong, here when a file can't be read.

Games are written in Noira too. [NoirEngine](https://github.com/Noiraverse/NoirEngine) checks, runs and exports them, and its [guide to games in Noira](https://github.com/Noiraverse/NoirEngine/blob/main/docs/noira.md) has examples.

The largest program in Noira is its own compiler, in [compiler/](https://github.com/Noiraverse/Noira/tree/main/compiler).

## What belongs to Noira

| Name | What it is |
|---|---|
| Noira | The language and its compiler, in this repository |
| [Noi](https://github.com/Noiraverse/Noi) | The package manager. [Its latest release](https://github.com/Noiraverse/Noi/releases/latest) is for Windows |
| [Noice](https://github.com/Noiraverse/Noice) | A library for windows and everything you see in them. It works on Windows |
| [NoirEngine](https://github.com/Noiraverse/NoirEngine) | The game engine. It runs games written in Noira |

## Install

Download one file. Noira needs nothing else, no other compiler and no linker.

| System | File |
|---|---|
| Windows | [noira.exe](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.3.59/noira.exe) |
| Linux | [noira](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.3.59/noira) |
| Mac with an Apple chip | [noira-mac](https://github.com/Noiraverse/Noira/releases/download/compiler-v0.3.59/noira-mac) |

Put it into a folder on your `PATH`. `noira version` then prints `noira 0.3.59`.

On a Mac, name the file `noira`. macOS blocks it when a browser downloaded it, so get it in the terminal:

```
curl -L -o noira https://github.com/Noiraverse/Noira/releases/download/compiler-v0.3.59/noira-mac
chmod +x noira
```

Windows may warn about the file, because no registered developer signed it. [The release](https://github.com/Noiraverse/Noira/releases/tag/compiler-v0.3.59) has its SHA-256.

To build the newest version yourself on Windows, clone [the repository](https://github.com/Noiraverse/Noira) and run `bootstrap.bat` there. It takes a few seconds, starts from an earlier release and puts the compiler at `build\bootstrap\stage2.exe`.

`cargo install noira` still gives you version 0.0, whose compiler was written in Rust. It gets no new versions.

## Check a file

```
noira check greet.na
```

It lists every mistake with its line and column, and says how to fix it when it can:

```
greet.na:6:26: `Guest` has no field `nam`. Did you mean `name`? Its fields are name, age.
greet.na:7:28: expected text, but this is an int. `text(...)` turns it into text.
```

The exit code is 0 when the file is fine, 1 when it has mistakes and 2 when a file can't be read.

The name of a Noira file ends in `.na`. If you don't name a file, `noira` uses the `main.na` in the current folder.

## Write a program

A file with `fn main()` is a program. It runs once, and has `while`, recursion, records, lists, whole numbers, text and files:

```
fn main()
  for name in args()
    print("Hello " + name)
```

A program gives memory back as soon as nobody needs it, so it can stay open for hours. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) shows how. If a program was written for an older Noira, `noira fix` brings it up to date.

`noira build hello.na` makes a program to give away, and prints where it is. `--for linux`, `--for mac` and so on make it for another system, but only Windows and Linux on Intel and AMD processors and Macs with an Apple chip are tested at the moment. `--for android` makes an `.apk`, an app that phones can install, and `--for mac --out Hello.app` an app for Macs with a name and an icon.

`noira run hello.na An Mai` builds the program and runs it with two names. `noira test` runs its functions whose names begin with `test_`, where `expect(add(1, 2) == 3)` says what it got when that is wrong.

Noira's own compiler is such a program, in [compiler/](https://github.com/Noiraverse/Noira/tree/main/compiler). It writes the machine code itself, for x64, ARM and WebAssembly. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) lists what programs can do, and what each version added.

A compiler that builds itself could have a hidden backdoor that it copies into every new one. So `bootstrap.bat verify` also starts from a second compiler, the last one that was written in Rust, and only accepts the result when both ways give the same bytes. GitHub does that for every change.

## Use it from other languages

Write `export fn` instead of `fn`, and `noira build --library` makes a `.dll`, `.so`, `.dylib` or `.wasm` that other languages can call. [FEATURES.md](https://github.com/Noiraverse/Noira/blob/main/FEATURES.md) says how.

## Games

The rules of a game can be written in Noira. They run in every frame, and the same input always gives the same result. [NoirEngine](https://github.com/Noiraverse/NoirEngine) checks them, runs them with pictures and sound, picks up changes while the game runs, and exports the game. Before 0.2.0, `noira` could also run games without a window. Now only NoirEngine does.

## Sponsor

If Noira is useful to you, you can [sponsor its development on GitHub](https://github.com/sponsors/kynthesis).

## License

[Apache 2.0](https://github.com/Noiraverse/Noira/blob/main/LICENSE) with the [LLVM exception](https://github.com/Noiraverse/Noira/blob/main/EXCEPTION.txt). The programs you build are yours, under any license you like, although parts of Noira are in them. Only `sin`, `cos` and `atan2` come from others: put [NOTICES.txt](https://github.com/Noiraverse/Noira/blob/main/NOTICES.txt) next to a program that uses them.

A changed version needs a name of its own, and [NAMES.md](https://github.com/Noiraverse/Noira/blob/main/NAMES.md) says how you can use ours.

# Working on Noira

Noira is a small general-purpose programming language, made for AI first. [NoirEngine](https://github.com/kynthesis/NoirEngine) uses it for the rules of games. Its compiler is `compiler/`, written in Noira. The README describes the language.

## Commands

```
bootstrap.bat                                      # the compiler, built by an earlier release of it: build\bootstrap\stage2.exe
bootstrap.bat verify OLD\noira.exe                 # also from an unrelated compiler, and both must give the same bytes

noira build compiler/main.na --out build/noira  # the compiler, once you have one
noira build tests/all.na --out build/all        # the tests, which take about a minute
build/all build/noira build/tests                  # the last folder has to be new or empty
```

- `bootstrap.bat` only works on Windows. For another system, build `compiler/main.na` with `--for` there and copy the file. GitHub's tests do that too, and keep the files as `noira` on the page of each run.

## How Noira may change

- **Nothing stays only because it's old.** When a cleaner design breaks older programs, choose the cleaner design, and don't keep an old form beside a new one.
- **Old programs are converted.** They don't have to keep working, but changing them has to be easy. So every change to the language comes with its fix in `noira fix`, in the same commit. A mistake that has a fix says so with `add_fix` in `check.na`.
- **A change of meaning raises the number on the first line.** When an old program would still pass `noira check` but do something else, nobody would notice. So the new meaning only counts from the next number on, such as `noira 3`, and `noira fix` converts from the old one.
- **The code says what to do, and the compiler decides where.** A program doesn't say which core or chip it runs on.
- **A new chip never changes the language.** It's a new part of the compiler.
- **The core stays small.** Networks, cryptography, pictures and AI models are libraries. `noira guide` has the whole language, and stays below 2,500 tokens.
- **Anyone can check and rebuild Noira.** The compiler is written in Noira, builds itself and passes the golden rule below.

## The rule everything follows

The same program and input must give the same result, to the last bit, on every OS and processor, with or without AVX2. They must also stop on the same mistakes with the same message. So:

- Evaluation order is part of the language.
- No fused multiply-add and no reordered sums. Sine and cosine are in `math.na`, and give the same bits everywhere.

## How it fits together

- NoirEngine turns a game into a program in Noira and has this compiler build it. `noira shared FOLDER` writes the files of the compiler that it uses for that into a new folder, so that it always has them from the Noira version it uses. `shared.na` has the list. Before a change to one of those, or to what `builtins.na` gives only to runtimes, look at `crates/noir_rules/rules` in NoirEngine. Its tests play random games with a new Noira too.
- `noira build LIST --runtime-functions --out FILE` is for tools that write programs, such as NoirEngine. `LIST` is a file with the names of the program's files in order, one on each line. Such a program can use the functions that only runtimes have, and those read and write memory without a check. `noira help` doesn't mention the option. It takes `--library`, `--window` and `--for` too. The program can also `use` files that aren't in the list, and libraries. Those are as in any other program: Noira checks them and frees what they make. Nothing in the files of the list is freed, so a text or list from one of their functions has no owner, and the other files can only get an int, a number or a bool from them. The program with both is what NoirEngine makes of a game with a window from Noice. `tests/runtime` has a small one.
- With `--part --for windows`, the same command makes a DLL with one function, `start_part`, which runs `main` each time it is called and gives it an int. The program that loads it can share its records and lists, because the same records look the same in both when they have the same fields in the same order. NoirEngine builds the rules of a game like this, so a change only takes a moment and the window stays open. `compiler/part.na` has the details, and `tests/runtime/loads.na` loads one.
- `main.na` is the command `noira`. `commands.na` does the work, and `first.na` is the smaller compiler that an older release can build. `usage.txt` is the help, and `version.txt` the version.
- `lex.na`, `parse.na` and `check.na` read and check programs. `types.na` says how a type is written down: each one is a text, such as `[int]`. `noira tokens FILE`, `tree FILE` and `typed FILE` print what they made of a program.
- `shaders.na` checks shaders and turns them into SPIR-V, which `spirv.na` writes. It takes them out of the program before anything else sees them, so the files below know nothing about shaders. After a change, look at the files with `spirv-val --target-env vulkan1.0`, and let `shader_test.na` of Noice run on a real card.
- `lower.na` turns each function into the form in `middle.na`, which is the same for every processor. That is where small functions go into the ones that call them, where nothing is worked out twice, and where work leaves a loop when it can. `registers.na` decides which values are in registers. A change there must never change a result.
- `owner.na` finds out who owns what, says what is wrong, and writes into the program where to free it. It also makes the functions that free and copy each type. `memory.na` has the functions for memory that programs get in place of those in `runtime.na`. `noira build FILE --out PROGRAM --careful` makes a program for tests: it fills what is freed with nonsense, never uses it again, and ends with code 99 when something is left over. Use it after every change to one of these two files.
- The compiler frees nothing by itself, but `compile` in `x64.na` gives back the memory of each function once its machine code is there. So nothing that `lower.na` or a file for machine code makes for a function may be needed after that. Ints pushed to a list of `Whole` or `Code` stay, and so does a text that went through `kept_text`, but a new record or list doesn't. `rounds.na` has the details, and the test `itself` builds the compiler with a compiler that fills this memory with nonsense.
- `pieces.na` writes functions on several threads at once. What `lower.na`, `registers.na` or a file for machine code changes has to belong to the function at hand, to `Helper`, or to the copy of `Whole` or `Code` that each thread has. The program and everything else can only be read then, so anything that is worked out the first time somebody asks belongs in `new_work`, which runs before the threads start. A mistake here shows as a build that crashes or gives other bytes once in a while, so build a large program a hundred times after such a change.
- `compiler/x64.na` writes machine code from that form, with `code.na` for what every processor needs, `shorten.na` for shorter jumps and `lanes.na` for the loops that look at 4, 8 or 16 things at once. `pe.na` writes the Windows `.exe`, `about.na` its name and version, `elf.na` the Linux program, and `runtime.na` goes into every program, together with `windows.na` or `linux.na`. `arm64.na` does the same as `x64.na` for ARM processors, and uses what is the same for both from there. What Linux numbers differently is in `linux_x64.na` and `linux_arm64.na`. `macho.na` writes the program for Macs, with a signature from `sha256.na`. Mac programs also get `linux.na`, and `mac.na` turns what it asks for into calls of `libSystem`, so a new system call there needs a line in `plain_system`. `wasm.na` writes WebAssembly from the same form and needs no registers, with `web_wide.na` for what works on 8 numbers at once. Its runtime files are `web.na` and `web_lanes.na`. A function there with `plain_` in front takes the place of the one without. `math.na`, `texts.na`, `lists.na` and `input.na` only go into programs that use something from them: `extra_file` in `check.na` says what needs which. A new function for programs goes into one of these files if it can be written in Noira, and needs a line in `check.na` and one in `builtins.na`. These runtime files are Noira with a few extra functions for memory and the system, listed in `builtins.na`. `windows.na`, `linux.na`, `mac.na` and `web.na` have the same functions, so change all of them.
- `compiler/exports.na` adds the start to a library with `export fn`, and `compiler/exported.na` is what such a library needs at run time. It also says what a caller has to hand over. `compiler/assembly.na` writes such a library as assembly text. `tests/calls.py`, `tests/calls.mjs` and `tests/calls.rs` call one.
- `write_entry` in `x64.na` and `write_arm_entry` in `arm64.na` are where a C library comes in to call a function with `callback`. They keep the registers of the library, look whether it is the right thread and go on with the count of calls inside each other. A function with `callback` only gets ints and bools and the program has no global names, so a library that calls back can't change any list or record that the program is using. Several passes rely on that.
- `compiler/library.na` writes a library instead of a program. In one that a tool made with `--runtime-functions --library`, `compiler/inside.na` takes the place of the system, and says how an engine hands everything over. NoirEngine has the engine for it and its tests. Nothing in such a library may keep the address of something that the engine lent it after an event, because the engine takes that back. What a page has to bring is at the top of `wasm` in `wasm.na`. `wide.na` has the functions for eight things at once. No call may come between two of those, because switching between old and new instructions is very slow.
- For Macs, `macho.na` writes programs and signs them, and `macapp.na` puts one into an app. On a Mac, `codesign --verify --deep --strict` says whether an app is well made.
- For Android, `android.na` writes the program as a library, and `apk.na` puts it into an app and signs it, with `curve.na` for the signature. `add_android_start` in `arm64.na` is what Android calls, and `x64_app.na` has the same for Intel and AMD processors. Programs there also get `linux.na` and `linux_start.na`, and `android_says.na` instead of `linux_says.na`. Without a phone, `apksigner verify` and `aapt dump badging` say whether an app is well made.
- `compiler/Phone.java`, `compiler/Pane.java`, `compiler/Widgets.java`, `compiler/Switches.java` and the small `compiler/Owner.java` and `compiler/Locker.java` are the only parts of an app that aren't written in Noira, because Android gives typed text, copied text, other apps with their widgets, the switches, windows over other apps and the control over the phone only to Java, and calls no function of a program for sound. The compiler has all of them as `phone.dex`, so nobody needs Java to make an app. After a change, build that file again with `javac` for Java 8 and `dalvik-exchange --dex --min-sdk-version=26`, both against `android.jar` of Android 6, which are in the packages `default-jdk`, `dalvik-exchange` and `libandroid-23-java` of Ubuntu.
- `compiler/dictionaries.na` checks what is written about dictionaries, and `compiler/dictionary.na` is what a program uses while it runs: the entries in the order they were added, and a table with the place of each one. After the checker, a dictionary counts as a list whose type also has a `key`, so memory is freed the same way for both.
- `compiler/loops.na` turns `for word in split(line)` into lines that make one text at a time, after the checker.
- `compiler/tries.na` takes `try`, `fail` and `else` at the end of a line out of a checked program. After it there are only names, `if` and `return`, so nothing later has to know about mistakes. What went wrong is kept in `globals`, and `runtime.na` has the functions for that. Those with `try_` in front, such as `try_read_text`, note a mistake where the others stop.
- `compiler/outline.na` is `noira outline`. It shows each function and record as its line is written, with the comment above it. `noira outline compiler NAME` is the quickest way to see who uses something here and what a change can reach. It also knows the runtime files, which no `use` line names, and lists the places in the compiler that have the name of a runtime function as a text. `compiler/graph.na` finds all of that. It runs the checker with `only_types`, so that the program stays as it was written.
- `compiler/speed.na` is `noira check --speed`, and `compiler/slow.na` collects its reasons while a program is built. Each pass that makes something fast says there why it gave up, with `blame` and the like. A pass with a new way to give up needs a line for that too. The reasons never change what is built.
- `compiler/fix.na` is `noira fix`. A mistake that Noira can put right has its text and place in `fix`, `fix_line` and `fix_col`. This writes them into the file and checks again, until none is left.
- `compiler/habits.na` answers lines that look like another language with the right line in Noira. A new one goes into its lists of words, and into `tests/habits.txt`.
- `compiler/running.na` is `noira run` and `noira test` for programs, and finds a place for what they build, in `build` if there is one and otherwise in the user's cache. `expects.na` goes into programs that use `expect`, and `expect_lists.na` when that compares lists.

## Tests

- `tests/all.na` runs programs and the compiler itself, and compares what they print with the `.out` files. `--record` writes those files anew, for a new test or a changed message, so look at every change it makes. Its first lines say how to write a test.
- Without an ARM processor, `qemu-aarch64` can run what `--for linux-arm` builds: build `compiler/main.na` and `tests/all.na` that way. It can't start itself again, so the tests `watch` and `linux` fail there, and it doesn't say how fast something is.
- `lanes.na`, `wide.na` and what they become in `x64.na` and `arm64.na` are mostly used by games. `tests/programs/lanes.na` only looks at the searches, so after a change there, play the random games of NoirEngine with the new compiler too.
- `FEATURES.md` lists every keyword and built-in function, and a test checks that. Add a section there for a version that changes what people can write.

## Building the compiler with itself

- **The golden rule:** never accept or publish a `noira.exe` unless two unrelated compilers lead to the same bytes from the same source. Only `bootstrap.bat verify` checks that; stage 2 = stage 3 doesn't.
- The second compiler is the last one that was written in Rust. It is in the history of this repository: check out commit `96956a5d9b85cc83a0ccdfcacbfefb52aa9aef28b195b696609ed913441702d1` somewhere else and run `cargo build --release` there. CI does that for every push, and it is the only thing here that needs Rust.
- The file `stage0` names the released compiler that everything starts from. Its releases have tags such as `compiler-v0.0.32`. Change `stage0` only after `verify` accepted that version, in a commit of its own.
- Both of those only build `compiler/first.na`, and that builds `compiler/main.na`. So `first.na` and every file it uses may only have what both of them understand. Files that only `main.na` uses can have anything that is in `compiler/`.
- The compiler's source spells out bytes as numbers, such as 10 for a new line, so that nothing is known only by a compiled compiler.

## Conventions here

- Commits are named `v0.1.N: What changed`, and each one raises the version in `compiler/version.txt`.
- Error messages are for whoever wrote the program: they say where the mistake is and how to fix it. The tests compare their exact text.

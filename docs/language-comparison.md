# Noira next to other languages

What Noira 0.1.0 has and doesn't have, beside eleven languages people write games in. For speed, see [the benchmarks](../benchmarks/README.md), which also have C, D and Nim.

| Mark | Meaning |
|---|---|
| ✅ | Built in, or official |
| 🟡 | Partly there. The note under the table says what's missing |
| 🧩 | Needs a community tool or an engine |
| ❌ | Not built in, or not mentioned in the sources below |

Noira's column was checked by running it. The others come from their official docs, read on 2026-12-22 and [listed at the end](#sources).

## At a glance

| Language | Known in games for | You run it as |
|---|---|---|
| **Noira 0.1.0** | Nothing yet, it can't draw | A checked file that reloads, or a native program |
| **Rust** | Bevy, Fyrox, NoirEngine | A native program |
| **C++** | Unreal and most large engines | A native program |
| **C#** | Unity, Godot | Code compiled while it runs |
| **Zig** | Mach, still at an early stage | A native program |
| **Odin** | Games on raylib, which comes with the compiler | A native program |
| **Go** | Ebitengine | A native program |
| **Swift** | SpriteKit, on Apple devices | A native program |
| **TypeScript** | Phaser, Babylon.js | Code compiled while it runs |
| **GDScript** | Godot | Bytecode inside Godot |
| **Luau** | Roblox | Bytecode, or native code if you ask for it |
| **LuaJIT** | Defold, LÖVE | Code compiled while it runs |

## Mistakes found before the game runs

| | Noira | Rust | C++ | C# | Zig | Odin | Go | Swift | TypeScript | GDScript | Luau | LuaJIT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Wrong types | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | 🟡 | ❌ |
| Using a reference that may be empty | ✅ | ✅ | ❌ | 🟡 | ✅ | ❌ | ❌ | ✅ | 🟡 | ❌ | 🟡 | ❌ |

- **GDScript and Luau:** types are optional, so only the code that has them is checked.
- **C#:** it warns about an empty reference and compiles anyway.
- **TypeScript and Luau:** both find empty references in strict mode.
- **Odin, Go and GDScript:** we gave each a program that reads a field through an empty reference. `odin check`, `go vet` and Godot's `--check-only` all accepted it.

## Speed

| | Noira | Rust | C++ | C# | Zig | Odin | Go | Swift | TypeScript | GDScript | Luau | LuaJIT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Runs as machine code | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | 🟡 | ✅ |
| No pauses for garbage collection | ✅ | ✅ | ✅ | ❌ | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ | ❌ | ❌ |
| Data laid out in columns for you | ✅ | ❌ | ❌ | ❌ | 🟡 | 🟡 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| SIMD you write yourself | ❌ | 🟡 | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ | ❌ | ❌ | 🟡 | ❌ |

- **Luau:** native code is optional and works on x64 and ARM64. Its only SIMD is a vector of three or four numbers.
- **Zig and Odin:** you ask for columns, with `MultiArrayList` in Zig and `#soa` in Odin.
- **Rust:** `std::simd` needs the nightly compiler. The instructions of one processor family work in the stable one.
- **C++:** `std::simd` is part of C++26.
- **Go:** SIMD is an experiment that you turn on.

Noira uses SIMD by itself where a rule allows it. When it doesn't, you can't step in, and that costs it several of the [benchmarks](../benchmarks/README.md).

## Made for games

| | Noira | Rust | C++ | C# | Zig | Odin | Go | Swift | TypeScript | GDScript | Luau | LuaJIT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A loop over every thing of one kind | ✅ | 🧩 | 🧩 | 🧩 | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | ❌ |
| A fast loop over nearby things | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Edit a running game and keep its state | ✅ | 🧩 | 🟡 | 🟡 | ❌ | ❌ | ❌ | ❌ | 🧩 | ✅ | ❌ | 🧩 |
| Same result on every computer | 🟡 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| Plays back recorded input | 🟡 | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

- **Loops:** engines add the first one, such as Bevy for Rust, Unity's Entities for C# and Unreal's Mass for C++. GDScript has Godot's groups. Most engines can also find nearby objects through their physics.
- **Edits, C++:** Visual Studio can change a running program, but not the fields of a class, and not in an optimized build.
- **Edits, C#:** you can change methods and add members. Many other changes need a restart.
- **Edits, Rust, TypeScript and LuaJIT:** Dioxus's `subsecond` for Rust is experimental and can't change structs. Vite reloads TypeScript, and your code has to carry the state over. Defold reloads Lua.
- **Same result, Noira:** GitHub plays the test games on Windows, Linux and macOS at every push and compares each frame. Noira also builds for browsers, but there is no page around a game yet, and GitHub plays only a few games that way. It doesn't run on phones yet.
- **Same result, the others:** Go, Odin and C++ may merge a multiplication and an addition, which changes the last digit. Rust doesn't, but its docs say that functions such as `sin` vary by platform.
- **Recorded input:** Noira plays recordings made by NoirEngine and can't make its own. It has no gamepad sticks yet. In other languages this is up to the engine.

## Using it today

| | Noira | Rust | C++ | C# | Zig | Odin | Go | Swift | TypeScript | GDScript | Luau | LuaJIT |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| An engine that draws and plays sound | ❌ | ✅ | ✅ | ✅ | 🟡 | 🟡 | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ |
| More than one file | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| Loops without a limit, files, network | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| Editor help and a debugger | ❌ | ✅ | ✅ | ✅ | 🧩 | 🧩 | ✅ | ✅ | ✅ | ✅ | ✅ | 🧩 |
| Settled, so old code keeps working | ❌ | ✅ | ✅ | ✅ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

- **Zig, Odin and Swift:** Mach is at an early stage, raylib is a library more than an engine, and SpriteKit is 2D and for Apple devices only.
- **Noira:** it leaves out `while` and recursion on purpose, so that every frame ends. Files and the network are left out so that a recording always plays back the same.
- **Luau:** what a script can reach is up to the program that runs it. Roblox gives it no files.

## What this means

Noira puts together things that are usually spread over a language, an engine and a lot of care: mistakes are listed before the game runs, an edit shows up in the running game, and a rule for 10,000 enemies is laid out for speed without extra work. GDScript comes closest to the first two, though its checks are looser and [its loops are far slower](../benchmarks/README.md).

It is also the only one here that you can't make a game with today. It has no window, sound, second file or debugger, and its syntax will change. For a game you want to finish, choose any of the others: GDScript or C# to get going quickly, Rust or C++ for the most speed.

## Sources

- **Rust:** [std::simd](https://doc.rust-lang.org/std/simd/index.html), [f32](https://doc.rust-lang.org/std/primitive.f32.html), [subsecond](https://docs.rs/subsecond), [Bevy](https://bevy.org)
- **C++:** [Mass](https://dev.epicgames.com/documentation/en-us/unreal-engine/overview-of-mass-entity-in-unreal-engine), [Hot Reload in Visual Studio](https://learn.microsoft.com/en-us/visualstudio/debugger/hot-reload), [std::simd](https://en.cppreference.com/w/cpp/numeric/simd)
- **C#:** [Unity's Entities](https://docs.unity3d.com/Packages/com.unity.entities@latest), [supported edits](https://learn.microsoft.com/en-us/visualstudio/debugger/supported-code-changes-csharp), [nullable references](https://learn.microsoft.com/en-us/dotnet/csharp/nullable-references)
- **Zig:** [0.17.1 language reference](https://ziglang.org/documentation/0.17.1/), [Mach](https://machengine.org)
- **Odin:** [overview](https://odin-lang.org/docs/overview)
- **Go:** [FAQ](https://go.dev/doc/faq), [specification](https://go.dev/ref/spec), [Ebitengine](https://ebitengine.org)
- **Swift:** [the basics](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/thebasics/), [reference counting](https://docs.swift.org/swift-book/documentation/the-swift-programming-language/automaticreferencecounting/), [SpriteKit](https://developer.apple.com/documentation/spritekit)
- **TypeScript:** [strictNullChecks](https://www.typescriptlang.org/tsconfig/#strictNullChecks), [Vite's hot reload](https://vite.dev/guide/api-hmr)
- **GDScript:** [basics](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html), [debugging tools](https://docs.godotengine.org/en/4.8/tutorials/scripting/debug/overview_of_debugging_tools.html)
- **Luau:** [why Luau](https://luau.org/why), [performance](https://luau.org/performance)
- **LuaJIT:** [LuaJIT](https://luajit.org/luajit.html), [hot reload in Defold](https://defold.com/manuals/hot-reload/), [LÖVE](https://love2d.org)

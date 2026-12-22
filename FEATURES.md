# What Noira can do, version by version

Noira has two kinds of files. A **game** has `on tick` and runs frame by frame. A **program** has `fn main()` and runs once, like a program in any other language. Programs exist so that Noira's compiler can be written in Noira.

A test fails when a word or function is missing here, or when the current version has no section.

## Games

| Area | What there is |
|---|---|
| Files | `noira 1` on the first line, one `.noira` file and one `.scene` |
| Data | `component` with starting values, and the engine's `Position`, `Velocity`, `Sprite`, `Text`, `Counter`, `Again`, `Move` and `Clamp` |
| Types | 32-bit number, `true` and `false`, text, color, thing, list. Fields can also be `whole` or refer to a thing. Types are worked out, never written |
| Events | `on start`, `on tick`, `on late` |
| Lines | `let`, `=`, `+=`, `-=`, `*=`, `/=`, `if`, `else`, `for` ... `in`, `all`, `near` ... `within`, `break`, `continue`, `return`, `fn`, `spawn` |
| Operators | `+ - * / %`, `== != < <= > >=`, `and`, `or`, `not`, `list[i]` |
| Math | `abs`, `cos`, `floor`, `hypot`, `max`, `min`, `sign`, `sin`, `sqrt` |
| Chance and time | `pick`, `random`, `every`, `frame` |
| Things | `clear`, `count`, `destroy`, `overlap` |
| Score and text | `add`, `set`, `show`, `stop` |
| Input and sound | `held`, `pressed`, `play_again`, `play` (makes no sound yet) |
| Reserved, does nothing yet | `expect`, `match`, `test`, `wait` |
| Left out on purpose | `while`, recursion, global variables, files. So every tick finishes, and a recording always plays back the same |

## Programs

| Area | What there is |
|---|---|
| Files | `noira 1` on the first line. `use lex` adds `lex.noira` from the same folder |
| Data | `record Node value=0 left:Node items:[int]`, made with `Node(value=1)` |
| Types | `int` (64 bits, `1`), `number` (32 bits, `1.0`), `bool` (`true`, `false`), `text`, `[int]`, a record `Node`, and `Node?` for one that may be empty (`none`) |
| Lines | `let`, `let a: [int] = []`, `=`, `+=`, `-=`, `*=`, `/=`, `if`, `else`, `while`, `for` ... `in`, `break`, `continue`, `return`, `fn give(n: Node) -> int` |
| Operators | `+ - * / %`, `== != < <= > >=`, `and`, `or`, `not`, `list[i]`, and `+` for text. `text[i]` is a byte. `\n`, `\"` and `\\` work inside quotes |
| Lists and text | `push`, `pop`, `length`, `slice`, `join`, `from_bytes` |
| Conversion | `int`, `number`, `text` |
| Bits | `bit_and`, `bit_or`, `shift_left`, `shift_right` |
| System | `args`, `embed`, `exists`, `read_file`, `write_file`, `write_bytes`, `print`, `print_error`, `run`, `exit` |
| Can't be names | `all`, `component`, `expect`, `match`, `on`, `spawn`, `test`, `wait`, `within` |

`embed("level.txt")` is the text of a file next to the program's first file, as it was when the program was built. Recursion works, up to 10,000 calls inside each other. Lists and records are shared when they are passed on, not copied. An int that gets too large starts again at the other end. A bad index, a division by 0 and the like stop the program with the file, line and column.

## Versions

"Used by the compiler" matters because each version is built with the one before. The compiler may only use what the last version already had.

### 0.0.24

- **New:** nothing in the language. `bootstrap.bat` builds the compiler with the one from the version before, without Rust, and `bootstrap.bat verify` checks that Rust leads to the same bytes.
- **Changed:** nothing.
- **Removed:** nothing.
- **Used by the compiler:** nothing new. From here on, `stage0` names the version that has to understand the compiler's source.

### 0.0.23

- **New:** `embed` puts a file into the program. The compiler in Noira can build programs for Windows on x64, without Rust: `build FILE --out PROGRAM`. It also builds itself, and gets the same bytes each time.
- **Changed:** a function of your own can't be called `embed` any more.
- **Removed:** nothing.
- **Used by the compiler:** `embed`, for the part that goes into every program. This is allowed because this version is still built with Rust first. The rule above starts with 0.0.24.

### 0.0.22

- **New:** nothing in the language. `compiler/check.noira` finds the mistakes in a program and works out its types, exactly like the Rust compiler, and `compiler/load.noira` reads the files after `use`. The compiler in Noira now has a real command, `check FILE`.
- **Changed:** using a field of a record that doesn't exist is reported. It crashed the Rust compiler before.
- **Removed:** nothing.
- **Used by the compiler:** nothing new.

### 0.0.21

- **New:** nothing in the language. `compiler/parse.noira` turns the tokens of a program into its syntax tree, exactly like the Rust compiler.
- **Changed:** a mistake about a number in a program says "a number" instead of repeating it.
- **Removed:** nothing.
- **Used by the compiler:** nothing new.

### 0.0.20

- **New:** programs, with everything in the table above. `noira build` and `noira check` take them, and `--out FILE` says where the built program goes. `compiler/lex.noira` splits a program into tokens, exactly like the Rust compiler.
- **Changed:** a file with `fn main()` is no longer read as a game.
- **Removed:** nothing.
- **Used by the compiler:** most of what is new. This is allowed only now, because the Rust compiler still builds it.

### 0.0.17

- **New:** the rules of a game as a Rust module for NoirEngine.

### 0.0.14

- **Changed:** compiled games work on eight entities at a time with AVX2.

### 0.0.11

- **New:** `expect`, `match`, `test` and `wait` are reserved.
- **Changed:** compiled games spawn, search and loop faster.

### 0.0.9

- **New:** other programs can keep a game's state and let Noira run the rules. The engine's fields may have names such as `on`.

### 0.0.5

- **Changed:** compiled games work on four entities at a time and use a grid for `near`.

### 0.0.4

- **New:** `noira build`.

### 0.0.2

- **New:** `noira run`, changes to a running game, recorded input.

### 0.0.1

- **New:** the language for games, with all of today's functions, and `noira check`.

Versions that aren't listed changed only tests, benchmarks, documentation, packaging or how closely Noira matches the engine.

# What Noira can do, version by version

A program has `fn main()` and runs once. Command-line tools are programs, and so is Noira's compiler. The rules of games are written in Noira too, but [NoirEngine](https://github.com/kynthesis/NoirEngine/blob/main/docs/noira.md) reads and runs those, and says what they can do.

A test fails when a word or function is missing here.

## Programs

| Area | What there is |
|---|---|
| Files | Their names end in `.na`. `use lex` adds the file `lex.na` from the same folder |
| Libraries of Noira | `use physics` also finds `libraries/physics.na`, and then its names are `physics.load()` and `physics.Body` |
| Libraries in C | `library "SDL3.dll", "libSDL3.so.0", "libSDL3.dylib"`, or `library "Metal.framework"` for one of macOS, and below it a line such as `fn sdl_init(what: int32) -> bool = "SDL_Init"` for each function to use |
| Functions that a C library calls | `callback fn closed(window: int, code: int32) -> int32`, and `address_of(closed)`. "Libraries in C" below says how |
| Shaders for the graphics card | `vertex fn`, `pixel fn`, `compute fn`, `shader fn`, `bind`, `shared`, and `spirv(sky)`, which is the finished shader as a text. "Shaders" below says how |
| Functions for other languages | `export fn half(n: int) -> int`, in a library from `noira build --library` |
| Data | `record Node value=0 left:Node items:[int]`, made with `Node(value=1)`. The fields can also stand on lines of their own below, indented |
| Choices | `enum Page list new import`, used as `Page.list`, and `match`. "Choices" below says how |
| Dictionaries | `{"An": 31}`, of the type `{text: int}`, with `ages["An"]`, `get`, `contains`, `remove`, `clear` and `length`. "Dictionaries" below says how |
| Constants | `const width = 80` at the left edge. "Constants" below says how |
| Types | `int` (64 bits, `1`), `number` (32 bits, `1.0`), `number64` (64 bits, `let x: number64 = 1.0`), `bool` (`true`, `false`), `text`, `bytes`, `[int]`, a record `Node`, and `Node?` for one that may be empty (`none`). Fields, and the items of lists and dictionaries, can also be `int32`, as in `record Edge to:int32=-1` and `[int32]`. They take 32 bits, you read them as an `int`, and storing one that doesn't fit stops the program |
| Mistakes | `try`, `else` at the end of a line, `fail`, `or mistake`. "When something goes wrong" below says how |
| Lines | `let`, `let a: [int] = []`, `=`, `+=`, `-=`, `*=`, `/=`, `//=`, `if`, `else`, `match`, `while`, `for` ... `in`, `break`, `continue`, `return`, `fn give(n: Node) -> int` |
| Operators | `+ - * / // %`, `== != < <= > >=`, `and`, `or`, `not`, `list[i]`, and `+` for text. `text[i]` is a byte. `\n`, `\r`, `\t`, `\"` and `\\` work inside quotes, and `f"{name} is {age}"` puts values into a text |
| Threads | `for i in 0..n at once` runs its rounds on all cores of the processor. "Loops on all cores" below says how |
| Lists | `push(list, a)` or `push(list, a, b, c)`, `push_all(list, other)`, `pop`, `insert`, `remove`, `clear`, `sort`, `reverse`, `find`, `contains`, `filled`, `length`, `slice` |
| Text | `split`, `lines`, `join`, `find`, `contains`, `starts_with`, `ends_with`, `replace`, `trim`, `lower`, `upper`, `without_accents`, `length`, `slice`, `from_bytes` |
| Math | `abs`, `atan2`, `clamp`, `cos`, `floor`, `hypot`, `lerp`, `max`, `min`, `multiply_add`, `round`, `sign`, `sin`, `sqrt`, with the same results on every system. `abs`, `clamp`, `max`, `min` and `sign` also take ints. `multiply_add(a, b, c)` is `a * b + c`, rounded once |
| Many letters at once | `mask_of`, `mask_between`, `first_one`, `count_ones`, `eight_bytes`, for programs that read a lot of text |
| Conversion | `int`, `number`, `number64`, `text`, `is_int`, `is_number` |
| Bits | `wrapping_add(a, b)`, `wrapping_sub` and `wrapping_mul` for hashes and random numbers, `bit_and`, `bit_or`, `bit_xor`, `shift_left`, `shift_right`, and `rotate_right(n, by)`, which turns the lowest 32 bits of an int and gives back an int from 0 to 4294967295. For ints whose 64 bits all count, without a sign: `unsigned_shift_right(n, by)`, `unsigned_div(a, b)`, `unsigned_rem(a, b)` and `unsigned_less(a, b)`. `number64_bits(x)` is the 64 bits of a `number64` as an int, and `number64_of_bits(n)` turns them back |
| Bytes | `bytes`, `get_byte`, `get_int16`, `get_int32`, `get_number`, `get_number16`, `get_number64`, `get_text`, `put_byte`, `put_int16`, `put_int32`, `put_number`, `put_number64`, and for many at once `put_numbers(block, at, list)`, `put_bytes(block, at, other)`, `fill_int32(block, at, count, n)` and `put_memory(block, at, address, count)`, which copies from an address that a library gave |
| System | `args`, `embed`, `exists`, `read_file`, `file_bytes`, `write_file`, `append_file`, `write_bytes`, `create_folder`, `delete_file`, `rename_file`, `list_folder`, `is_folder`, `platform`, `uses`, `address_of`, `spirv`, `environment`, `print`, `write`, `flush`, `print_error`, `read_line`, `read_input`, `run`, `exit`, `start`, `start_alone`, `finished`, `exit_code`, `kill`, `changed_at`, `can_read`, `clock`, `core_count`, `sleep`, `free_unused`, `own_path` |
| Contracts | `needs(n > 0)` and `gives(result >= 0)` at the start of a function, with `old(n)`, and `keeps(i >= 0)` at the start of a loop. "Contracts" below says how |
| Tests | `expect`, in functions such as `fn test_add()`. "Tests" below says how |
| Memory | `take`, `copy` |
| Can't be names | The words in this table that begin a line or stand between values |

`embed("level.txt")` is the text of a file next to the one that says it, as it was when the program was built. Recursion works, up to 10,000 calls inside each other. Lists and records are shared when they are passed on, not copied. An int that gets too large stops the program, and `wrapping_add`, `wrapping_sub` and `wrapping_mul` start again at the other end instead. `7 / 2` is the number 3.5, and `7 // 2` is the int 3. `//` and `%` round down, also below 0: `-7 // 2` is -4, and `-7 % 3` is 2. So `i % n` is never below 0 when `n` is above it. `hypot` of two `number` works with 32 bits, so its last digit can differ from what another language gets with 64.

A `number64` has 15 to 17 digits, where a `number` has 6 to 9. Digits in the program fit both, so `x * 0.5` works for each, and `let third: number64 = 1 / 3` has all digits. A `number` and a `number64` don't mix: `number64(x)` and `number(x)` turn one into the other. `sqrt`, `floor`, `round`, `abs`, `sign`, `min`, `max`, `clamp`, `lerp` and `hypot` take both kinds. `sin`, `cos` and `atan2` only have 32 bits so far, and a function of a C library still takes a `number` for its `number64`. Very large and very small ones are written with a power of 10, such as `1.5e-9`. A bad index, a division by 0 and the like stop the program with the file, line and column.

### Lists and text

These change a list:

| Example | What it does |
|---|---|
| `push(names, "Mai")` | Adds an item at the end |
| `insert(names, 0, "An")` | Puts an item at a place, and those from there on move up by one |
| `pop(names)` | Takes the last item out and gives it back |
| `remove(names, 0)` | Takes the item at a place out and gives it back |
| `clear(names)` | Takes all items out |
| `sort(names)` | Puts ints, numbers or texts in order, the smallest first. Texts go by their bytes, so `Z` comes before `a` |
| `sort(jobs, by=name)` | Puts records in the order of their field `name`, which has an int, a number or text. Records with the same value stay in the order they had |
| `reverse(names)` | Turns the list around, so the last item comes first. After `sort`, that gives the largest first |

`==` compares what is in two lists or two records, down to the last list or record inside of them: `split("a b") == ["a", "b"]` is `true`, and so is `Node(value=1) == Node(value=1)`. Nothing can contain itself, because everything has one owner, so this always comes to an end.

`f"{name} is {age}"` is a text with values in it, the same as `name + " is " + text(age)`. A hole can have a text, an int, a number, `true` or `false`, or a choice, and anything that works one out: `f"{length(names) + 1}. {names[i]}"`. For a list of texts, use `join`. `{{` and `}}` are plain braces. There are no formats such as `{x:.2f}`, so `{round(x * 100) / 100}` gives two digits after the dot.

These give something back:

| Example | Result |
|---|---|
| `find("banana", "nan")` | `2`, the place in bytes, or `-1` without one. `find(names, "Mai")` looks in a list |
| `contains("banana", "nan")` | `true`. It works on lists too |
| `starts_with("main.na", "main")`, `ends_with("main.na", ".na")` | `true` |
| `split("a,b,,c", ",")` | `["a", "b", "", "c"]` |
| `split("  two   words ")` | `["two", "words"]`, split at spaces, tabs and new lines |
| `lines("one\ntwo\n")` | `["one", "two"]`, also with the line ends of Windows |
| `join(["a", "b"], ", ")` | `"a, b"` |
| `replace("a-b-c", "-", "+")` | `"a+b+c"` |
| `trim("  hi ")` | `"hi"` |
| `lower("ĐÀ NẴNG")`, `upper("phở")` | `"đà nẵng"`, `"PHỞ"`. Latin, Greek and Cyrillic letters, apart from rare ones |
| `without_accents("Đặng Huệ")` | `"Dang Hue"`. For Latin letters, so that a search for `hue` can find `Huệ` |
| `slice("banana", 1, 3)` | `"an"`, from byte 1 up to byte 3. `slice(names, 0, 2)` has the first two items |
| `int("-12")`, `number("1.5e3")` | `-12`, `1500.0`. Anything else goes wrong |
| `is_int("12a")`, `is_number("1.5")` | `false`, `true`. Spaces and new lines around a number don't count, also not for `int` and `number` |

Programs that read a lot of text can look at 64 letters at once. The answers are the bits of an int, and the lowest bit is for the first letter. Where the text has no letter, the bit is 0, so nothing can go wrong at the end.

| What you write | What you get |
|---|---|
| `mask_of("a;b;c", 0, 59)` | `10`, which is `1010` in bits: letters 1 and 3 from place 0 on are a `;` |
| `mask_between(line, at, 48, 57)` | the same for all letters from `0` to `9` |
| `first_one(mask)` | the place of the lowest bit that is 1, or 64 without one |
| `count_ones(mask)` | how many bits are 1 |
| `eight_bytes(line, at)` | the 8 bytes from `at` on as one int, with the first one lowest |

`at + first_one(mask_of(all, at, 59))` finds the end of a name in a table. `bit_and(mask, mask - 1)` takes the lowest bit away, to go on with the next one.

`find` and `contains` look for ints, numbers, texts, `true` or `false` in a list. If your program has a function with one of the names that came in 0.1.46 or later, that one is used.

In `sort`, capital letters come before small ones, and letters with accents come after `z`. To sort names as people expect, give each record another field for it, such as `key=lower(without_accents(name))`, and sort by that one.

### Choices

An `enum` is a type that can only be one of a few things. All of them stand on its line:

```
enum Page list new import

record Manager page=Page.list

fn title(page: Page) -> text
  match page
    Page.list
      return "Projects"
    Page.new, Page.import
      return "New project"

fn main()
  let manager = Manager()
  if manager.page == Page.list
    print(title(Page.new))
```

- `match` runs the lines under the choice that fits. `noira check` names every choice that has none, so after adding one to an `enum`, it lists each `match` that has to know it. An `else` at the end stands for all the others.
- A misspelled choice is a mistake, which a misspelled text isn't.
- `==` and `!=` compare two. `sort` puts them in the order of their line.
- `text(page)` is the name of the choice, such as `new`. `Page(word)` finds the one with this name, and needs a `try` or `else` like `int(word)`. `int(page)` is how many choices come before it, and `Page(2)` is the one with two before it. An int that fits no choice stops the program.
- Fields can start with a choice, and functions and lists can have the type: `[Page]`. There is no `Page?`, so add a choice such as `unknown` instead. Functions with `export` can't take or give one.
- From a library, it's `noice.Page.list`.

### Dictionaries

A dictionary finds a value by its key, however many there are:

```
fn count(words: [text]) -> {text: int}
  let counts: {text: int} = {}
  for word in words
    counts[word] = get(counts, word, 0) + 1
  return counts

fn main()
  for word, times in count(split("tea milk tea"))
    print(f"{word}: {times}")
```

| Example | What it does |
|---|---|
| `let ages = {"An": 31, "Bo": 27}` | Makes one. An empty one needs its type: `let ages: {text: int} = {}` |
| `ages["Mai"] = 5` | Adds a key with its value, or replaces the value |
| `ages["An"]` | The value of a key. A missing one stops the program |
| `get(ages, "Zoe", 0)` | The value, or `0` without this key. For records, write `get(jobs, name, none)`, and then `if` to see whether there is one |
| `contains(ages, "An")` | Whether the key is there |
| `remove(ages, "An")` | Takes it out and gives its value back. A missing key stops the program |
| `clear(ages)`, `length(ages)`, `copy(ages)` | Work as they do for a list |

- A key is an int, a text or a choice of an `enum`. A value can be anything, also a list, a record or another dictionary.
- A loop has two names, for the key and the value, and goes in the order in which the keys were added. A new value for an old key keeps its place.
- Nothing can be added or removed while a loop goes through the dictionary. `noira check` finds that where it can, and otherwise the program stops. Changing the value of a key that is there is fine.
- `==` compares keys and values, and not their order.
- `sort` doesn't take one. Put the entries into a list of records first.

A list gives its places in the same way: `for i, name in names`. A loop over `split(line)`, `split(line, ",")` or `lines(file)` makes one text at a time, so a large file needs no list of all its words.

### Constants

A `const` gives a value a name that the whole program can use, and that never changes:

```
const width = 80
const height = width // 2
const cream = rgb(244, 240, 228)
const title = f"Notes {version}"
const version = "1.2"

record Window width=width color=cream

fn rgb(red: int, green: int, blue: int) -> int
  return red * 65536 + green * 256 + blue
```

- It is a number, a text, `true`, `false` or a choice of an `enum`. For a list or a record, write a function that gives a new one each time, because those can change.
- It can use other constants, also those further down, and functions that only work something out. Nothing in it can go wrong, read a file, print or ask for the time.
- Constants stand at the left edge, outside of every function, and their names have only small letters. A name in a function can't be the same as that of a constant.
- Fields can start with one. From a library, it's `noice.cream`.

### Files

| Example | What it does |
|---|---|
| `read_file("notes.txt")` | The text of the file |
| `file_bytes("model.bin")` | The bytes of the file as `bytes`, for large files. The system only reads the parts that the program looks at, when it does |
| `write_file("notes.txt", what)` | Writes the file, over what was in it |
| `append_file("notes.txt", more)` | Writes at the end of the file, and makes it when it isn't there |
| `rename_file("a.txt", "b.txt")` | Gives a file or folder another name or place on the same disk. A file that already has the new name is replaced |
| `list_folder("levels")` | The names of the files and folders in it, sorted |
| `exists("levels")`, `is_folder("levels")` | Whether something with this name is there, and whether it is a folder |
| `can_read("notes.txt")` | Whether `read_file` would work right now |
| `delete_file("a.txt")` | Deletes the file. When it may be gone already, ask `exists` first |
| `create_folder("a/b")` | Makes a folder and the ones around it. One that is there already is fine |
| `platform()` | The system the program was built for, as `--for` calls it: `"windows"`, `"linux"`, `"linux-arm"`, `"android"`, `"mac"` or `"web"`. Empty in a library |
| `uses(play_music)` | Whether something in the program can call this function. "Libraries" says what that is for |

`read_file`, `file_bytes`, `write_file`, `append_file`, `rename_file`, `list_folder`, `delete_file` and `create_folder` can go wrong, as the next part explains. The message says why: `can't read `a.txt`, because it isn't there.` A program that is stopped while it writes a file can leave half of it behind, so save what matters under another name first:

```
fn save(path: text, what: text) or mistake
  try write_file(path + ".new", what)
  try rename_file(path + ".new", path)
```

What `file_bytes` gives works as any other `bytes`, and several programs that open the same file share its memory. Changes in there are only for this program and never get into the file. It stays until the program ends, so open each file once. No other program may make the file shorter meanwhile, and Windows lets nobody write to it. In a browser, and for files under 64 KB, all of the file is read.

Programs for browsers can't rename files or list folders yet.

### When something goes wrong

Some calls can go wrong: `int` and `number` of a text, `read_file`, `write_file`, `append_file`, `write_bytes`, `rename_file`, `list_folder`, `run`, the choice of an `enum` with a name, and every function of your own that says `or mistake`. Each line with such a call has to say what happens then.

```
fn load_size(path: text) -> int or mistake
  let size = try int(read_file(path))
  if size < 1
    fail path + " needs a size above 0"
  return size

fn main()
  let width = load_size("width.txt") else 80
  let height = load_size("height.txt") else problem
    print_error(problem.message)
    exit(1)
  print(text(width * height))
```

| Line | What it does |
|---|---|
| `let a = try f(g())` | Hands a mistake to whoever called this function, which needs `or mistake` too. One `try` covers everything after it on the line, and more of them there change nothing |
| `let a = f(g()) else 0` | Uses another value, for everything on the line |
| `let a = f() else` and a block | Does something else. The block has to leave with `return`, `break`, `continue`, `fail`, `exit` or a function that always ends with `exit`, because `a` has no value then |
| `save(path) else problem` and a block | The same with a name for the mistake. A line that needs no value goes on after the block |
| `fail "no name"` | Ends the function with a mistake of your own |

- `problem.message` is what went wrong, and `problem.line` is the line where it started. `problem.kind` is one of four choices: `Mistake.missing` when a file, folder or program isn't there, `Mistake.refused` when the system doesn't allow it or something else uses it, `Mistake.invalid` when a text isn't an int, a number or a choice, and `Mistake.failed` for `fail`. `fail problem` hands on the same mistake, and it keeps that line. The type is called `mistake`, so a function can take one: `fn log(problem: mistake)`.
- `else` with a value works in a line that is no `if` or loop. For those, give the value a name first: `let list = names() else empty`, then `for name in list`.
- `or mistake` stands at the end of the first line of a function, also of one that gives nothing back.
- In `main` and in tests, `try` stops the program with the message, the file and the line, and exit code 1.
- A function with `export` can't hand on a mistake, because its caller may not know Noira. Use `else` there.
- A bad index or a division by 0 is a mistake in the program itself, so that always stops it.
- `noira check` names every line that is missing one of these, and `noira fix main.na` writes `try` and `or mistake` there.

### Programs for an older Noira

The language still changes, and Noira only reads the newest one. `noira fix main.na` rewrites a program for the Noira you have: the file, and the files that it uses from its own folder. It only changes the lines that need it, prints each of them, and keeps comments and spaces. What it can't do safely, it lists instead of guessing. Libraries stay as they are, because they belong to somebody else. For one of your own, name its file: `noira fix libraries/physics.na`.

Files used to begin with `noira 1` or `noira 2`, and that line is how `noira fix` knows them. It takes the line out, and writes `//` where two ints were divided with `/`. Then it lists the lines where `//` or `%` could get a value below 0, because those rounded towards 0 before, and the lines that compare records.

### Finding your way in a program

`noira outline` shows what is in a program, so that nobody has to read all of it:

- `noira outline` lists its files, each with the first sentence of the comment at its top.
- `noira outline manager.na` lists the functions and records in a file, each with its line and the first sentence of the comment above it.
- `noira outline save` shows one function, record, enum or constant, what it calls, every line that uses it, and what else a change to it can reach through those lines. For a library, the name is `physics.load`.
- `noira outline Task.done` does the same for a field of a record or a choice of an enum. It goes by the type, so a `done` of another record isn't in the list. Where a mistake in the program hides the type, the line comes under "maybe used in".
- `noira outline . save` looks at every program in a folder and the folders inside it, except those named `build` and those that begin with a dot. `noira outline .` lists all their files.
- `noira outline ../Noice ../Notes noice.button` looks at several folders, so it finds who uses a library in other projects. Projects have their own copies of a library, and those count as one. The first folder's copy is the one that is shown, so name the library's own folder first. Noira says so when another copy is a different version.

```
manager.na:48 fn save(m: Manager) or mistake
  calls say
  used in
    manager.na:180 add: try save(m)
    manager.na:257 remove: try save(m)
  through those, a change can reach 1 more: main
```

When there are more than 40 of those, it only counts them for each file. It can't see what other programs do with an `export fn`, so it says that they can call it.

It starts at `main.na`. For another program, its file comes first: `noira outline tools.na save`. A program with mistakes works too.

### Finding out why a program is slow

`noira check main.na --speed` builds a program without keeping it, and lists what the compiler couldn't make fast:

```
main.na:3 Body: not inside its lists, because main.na:62 uses `first` after its list may have moved it
main.na:45 step: sets `b.x` and `b.y` one after the other, because the second one doesn't come right behind the first one in the record
main.na:7 total: one place at a time: line 8 adds up `sum` in the order of the rounds, and another order would round differently
main.na:26 count: one place at a time: line 27 reads `cells[...]` with 64 bits for each int. An `[int32]` could be read several at once
```

- Each line has the place of the loop or record and the name of the function. Loops that work on several places at once, or that have nothing to gain from it, are only counted at the end.
- `noira check main.na --speed noice` does the same for a library, for the functions that this program uses.
- It is about the system that Noira runs on. Processors for ARM don't have all of the same instructions, so the list can differ there.
- A loop that isn't in the list can still take its usual way at run time, such as with fewer than 8 rounds or on a processor without AVX2.
- It doesn't measure anything, so it can't say which of the loops matter.

### What somebody types

`read_line()` waits for a line and gives it back with the `\n` at its end. At the end of the input it gives `""`, so an empty line isn't mistaken for it. `trim` takes the `\n` off, and the `\r` that files from Windows have. `read_input()` gives everything up to the end, for a program that another one sends something, as in `type notes.txt | count.exe`.

```
while true
  let line = read_line()
  if line == ""
    break
  print("Hello, " + trim(line))
```

### Tests

```
fn add(a: int, b: int) -> int
  return a + b

fn test_add()
  expect(add(1, 2) == 3)
  expect(add(2, 2) == 5)
```

`noira test add.na` runs every function whose name begins with `test_` and that takes nothing. They can be next to what they test, or in a file of their own that has it with `use`. The tests of a library only run when you name a file of it, from the folder of the project: `noira test libraries/physics.na`.

```
FAILED test_add
add.na:8:3: expected 5, but got 4.
1 of 1 tests failed.
```

- `expect` takes anything that is true or false. When it compares two ints, numbers, texts, bools or lists, it says what they were, and for long lists where they differ. The first one that is wrong ends its test, and the other tests still run.
- Each test is a process of its own, so one that stops with a mistake doesn't stop the others. After 60 seconds it is stopped.
- What a test prints is only shown when it fails. A test that calls `exit` fails too, also with 0, because the rest of it didn't run.
- `noira test add.na words` only runs the tests with `words` in their names.
- Its exit code is 0 when all tests pass, 1 when one fails or the file has a mistake, 2 when it can't read the file or write next to it, and 3 when there are no tests to run.

`expect` also works outside of tests, and stops the program there.

### Contracts

A contract says what a function needs and what it gives back for that:

```
fn share(total: int, people: int) -> int
  needs(total >= 0 and people > 0)
  gives(result >= 0 and result <= total)
  return total // people

fn add(cart: Cart, price: int)
  needs(price > 0)
  gives(cart.total == old(cart.total) + price)
  cart.total += price
  push(cart.prices, price)

fn names(count: int) -> [text]
  gives(length(result) == count)
  let out: [text] = []
  for i in 0..count
    keeps(length(out) == i)
    push(out, text(i))
  return out
```

- `needs` is what the caller has to make sure of. It is looked at when the function starts.
- `gives` is what the function promises. It is looked at each time the function returns, but not when it ends with a mistake, as `fail` and `try` do. `result` is what it returns. Apart from that, it can use the params, and a param that got another value in the function only as `old(n)`.
- `old(x)` is what `x` was when the function started. Of a list or a record it makes a copy, so `old(length(l))` is quicker than `length(old(l))`. `keeps` can use it too.
- `keeps` is true whenever a round of the loop starts.
- `needs` and `gives` come before all other lines of a function, and `keeps` before all others of a loop.
- A contract that is wrong stops the program at its line and says what it got, like `expect`. In a loop with `at once`, it's always the one that would come first without `at once`.
- `noira outline` shows `needs` and `gives` below each function.
- A program can still have functions of its own with these names. Only one named `needs`, `gives` or `keeps` that takes one value and gives nothing back takes the place of the contract.

### Libraries of Noira

These are for code that several programs use. They are in a folder `libraries` next to the program's first file:

```
main.na                 use physics, use noice
level.na                a file of the program, so its names need nothing in front
libraries/physics.na
libraries/noice/noice.na
libraries/noice/pixel.na
```

- The program writes the name of the library in front: `physics.load("world.txt")`, `physics.Body(mass=2)` and `let body: physics.Body? = none`. A `use physics` in one file of the program is enough for all of them.
- A library can be one file, or a folder with a file of the same name. Programs can use what is in that file. The others in the folder are for the library itself.
- Nothing in a library can see the names of the program. Inside of it, its own names have nothing in front.
- A library can `use` others from `libraries`. The program doesn't see those unless it uses them too. Two libraries can't use each other.
- Games in NoirEngine can use the same libraries, when they only use what games have too. [Its guide](https://github.com/kynthesis/NoirEngine/blob/main/docs/noira.md) says what that is.
- `physics.load()` also works when `physics.na` is a file of your own next to the program. `load()` is enough there.
- A library can have functions with names that Noira has too, such as `clear`. `noira.clear(list)` is then the one of Noira.
- When a program has both `physics.na` and `libraries/physics.na`, Noira asks you to rename or delete one of them. In a library's own folder, its own file comes first.
- A library can leave out what a program doesn't need. `uses(play_music)` is true when something in the program can call `play_music`, and that is known while it is built. So the lines under this `if` are only in programs with music:

```
fn next_frame()
  if uses(play_music)
    feed_music()
```

  Calls that never run count too, and so do those in functions that something calls. The question has to be in the `if` itself, also with `not`, `and` and `or`. Elsewhere it is an ordinary `true` or `false`.

### Libraries in C

Programs can use a library that was made in C or the like. Its file has another name on each system, and the ending says which one is for which:

```
library "SDL3.dll", "libSDL3.so.0", "libSDL3.dylib"
  fn sdl_init(what: int32) -> bool = "SDL_Init"
  fn sdl_quit() = "SDL_Quit"
```

Only the systems that you build for need a name. A library that only one system has can be used by a program for several, when each call is under `if platform() == "windows"`:

```
library "kernel32.dll"
  fn set_code_page(page: int32) -> int32 = "SetConsoleOutputCP"

fn main()
  if platform() == "windows"
    set_code_page(65001)
  print("Chào")
```

Building for Linux leaves out the call, the library and every function that only runs on Windows. The question has to be in the `if` itself, also with `!=`, `not`, `and`, `or` and `else`, or as `if platform() != "windows"` with a `return` under it.

The program looks for the file next to itself first, and then where the system keeps its libraries. It doesn't start if the file or one of the functions is missing. Functions that nothing in the program calls may be missing, and so may a library that has only those.

- A function can take `int`, `int32`, `number`, `number64`, `bool`, `text`, `bytes`, `[number]`, `[int]` and `[int32]`, and give back all of these except bytes and lists. `int` is for 64 bits and for addresses, where 0 is none. `int32` is for C's `int` and `Uint32`. `number64` is for C's `double` and only works here: `number` is a `float`, and what comes back as a `number64` is rounded to one. `bool` is C's `bool`. The `BOOL` of Windows is an `int32`.
- A library gets a copy of a text, and only for this call. A text with a 0 in it stops the program. A text that comes back is copied too.
- `bytes(96)` makes 96 bytes that start as 0. `put_number(corners, 8, 0.5)` writes a number at byte 8, and `get_int32(event, 0)` reads 32 bits at byte 0. They stop the program when the place isn't inside. `length(corners)` is 96.
- `corners: [number]` gives the library the numbers themselves, in 32 bits each, without a copy. `[int]` does the same with 64 bits and `[int32]` with 32. `draw(slice(corners, 80, 160), 10)` hands over a part, also without one. The library doesn't learn how many there are, so tell it, and it can't make the list longer. It may only use the address during the call.
- `get_text(event, 24)` is the text at an address that the library wrote at byte 24.
- Noira can't check what a library does. A wrong type or an old address can crash the program.
- On Linux, a program with such a library also needs the usual C library of Linux, `glibc`. Alpine Linux has another one. Programs without such libraries need nothing.
- On Macs with an ARM processor, what comes after the first 8 numbers and the first 8 other values can't be a `number`, an `int32` or a `bool`, but `number64` and `int` work. Functions such as `printf`, which take any number of values, look for those only after the first 8. So zeros have to fill the places before them. Programs for browsers can't use these libraries.
- `noira build main.na --window` makes a program that opens no console next to its window.
- With the lines `name` and `version` in an `app.txt` next to the program, as [for Android](#apps-for-android), a program for Windows has both in its file. The properties of the file and the task manager show them. The other lines change nothing there.

A program that should also run without a library can look for it while it runs. Below `library` without a name are functions whose address the program finds out itself, and each says after its `=` which param has it:

```
library "kernel32.dll"
  fn load_library(path: text, no: int, how: int32) -> int = "LoadLibraryExA"
  fn find_function(library: int, name: text) -> int = "GetProcAddress"

library
  fn beep(at: int, kind: int32) -> int32 = at

fn main()
  if platform() == "windows"
    let sounds = load_library("user32.dll", 0, 0)
    let at = find_function(sounds, "MessageBeep")
    if at != 0
      beep(at, 0)
```

- The param with the address is an `int` and can stand anywhere. The function gets only the others, in their order.
- On Linux and Macs, `dlopen` and `dlsym` of `"libc.so.6"` and `"libSystem.B.dylib"` do the same. With 0, they and the functions of Windows say that there is no such thing. Calling the address 0 stops the program.

Some libraries call a function of the program, such as `qsort` of C when it compares two items, or Windows when something happens to a window. Write `callback` in front of such a function, and `address_of` gives the library its address as an `int`:

```
library "ucrtbase.dll", "libc.so.6", "libSystem.B.dylib"
  fn sort_with(items: bytes, count: int, size: int, order: int) = "qsort"
  fn copy_from(to: bytes, from: int, size: int) -> int = "memcpy"

fn int_at(place: int) -> int
  let block = bytes(4)
  copy_from(block, place, 4)
  return get_int32(block, 0)

callback fn by_size(a: int, b: int) -> int32
  return sign(int_at(a) - int_at(b))

fn main()
  let block = bytes(12)
  for i in 0..3
    put_int32(block, i * 4, 3 - i)
  sort_with(block, 3, 4, address_of(by_size))
  print(text(get_int32(block, 0)))
```

- Such a function takes up to six values, which are `int`, `int32` or `bool`, and gives back one of those or nothing. When a library gives more than six, leave out the last ones.
- It gets no lists or records of the program, because the library couldn't keep them alive. What the program wants to know later goes into memory at an address that the library hands over, or that the program got from the system.
- Inside, everything works as usual: it can make texts, lists and records, and call the library again. Calls inside each other count together, also across the library.
- A mistake stops the program, as anywhere else. Nobody could handle one with `try`, so it can't have `or mistake`.
- Only the thread that runs `main` can call it. When a library calls it from another one, the program stops and says so.
- In a program for browsers, `address_of` has to be under `if platform() == ...`, because nothing there could call the function.

### Loops on all cores

With `at once` behind it, a loop shares its rounds between all cores of the processor:

```
fn blend(out: [number], photo: [number], width: int, height: int)
  for y in 0..height at once
    for x in 0..width
      out[y * width + x] = photo[y * width + x] * 0.5

fn main()
  let photo = filled(12, 1.0)
  let out = filled(12, 0.0)
  blend(out, photo, 4, 3)
  print(out[11])
```

The program does exactly the same as without `at once`, on every computer and each time, and it only takes less time. So a round can't change anything that another round looks at, and Noira says so where it does. There are no locks, and nothing else to take care of.

- It works for ints, as in `for i in 0..n at once`, and for a list, as in `for wall in walls at once` or `for i, wall in walls at once`.
- A round can read everything from around the loop. It can change what it made itself, and its own place in a list: `out[i]`, all that is inside of `rows[i]` or `wall`, and in a flat list `out[i * width + x]` in a loop `for x in 0..width`. With several rows for each round, that is `out[(i * many + q) * width + x]` with `for q in 0..many` too. What is the same in all rounds can be added to that, as in `out[start + i]`.
- To add something up, let each round set its own place in a list, and add those up after the loop.
- A round can call functions, and those can make texts, lists and records. It can't print, use files, run programs or call a library in C, but `put_memory` copies from an address that a library gave before the loop. `continue` ends a round, but `break`, `return`, `fail` and `try` would end the loop, so they don't work there. A dictionary from around the loop can only be read.
- When rounds stop the program, it stops at the first of them, as it would without `at once`.
- A loop with `at once` inside another one runs on the core of its round.
- `blend(photo, photo, ...)` hands over the same list twice. Noira can't always see that when it checks the program, so the loop looks for it when it begins, and then runs one round after the other.
- The threads start with the first such loop and wait for the next one. Threads that wait for more join a loop at once, and after a millisecond without one they sleep, so a loop of a few microseconds runs on one core. It pays off most when each round has much to do, so put `at once` on the outer loop.
- The loop uses one thread for each core that the program may use, also where the processor has room for two on each. Whoever starts the program can choose another number, up to 64, with `NOIRA_CORES` in its environment: `NOIRA_CORES=12 ./server`. The result is the same with each number. Try some when a program calculates for long, because the best one depends on what it does.
- `core_count()` gives how many threads such a loop uses, at most 64, and 1 where it runs on one core. A program can choose by that how many parts it makes of its work.
- It works in programs for Windows and Linux on x64 processors. Elsewhere, and in libraries for other programs, the loop runs on one core.

### Shaders

A shader is a small program that runs on the graphics card, for each corner of a shape or each pixel. It is written in Noira too, and Noira turns it into SPIR-V itself, which Vulkan takes. No other compiler is needed for that.

```
record Sky position:vec4 at:vec2
record Weather time=0.0 clouds=0.5

bind weather: Weather at 0
bind photo: picture at 1

vertex fn corners(vertex_index: int) -> Sky
  let at = vec2(pick(vertex_index == 1, 2.0, 0.0), pick(vertex_index == 2, 2.0, 0.0))
  return Sky(position=vec4(at * 2.0 - 1.0, 0.0, 1.0), at=at)

shader fn haze(color: vec3, much: number) -> vec3
  return lerp(color, vec3(0.8, 0.9, 1.0), much)

pixel fn sky(d: Sky) -> vec4
  let color = sample(photo, d.at + vec2(weather.time * 0.01, 0.0))
  color.rgb = haze(color.rgb, weather.clouds)
  return color

fn main()
  try write_file("corners.spv", spirv(corners))
  try write_file("sky.spv", spirv(sky))
```

- `vertex fn` runs for each corner and `pixel fn` for each pixel. The card calls those, and `shader fn` is for what they share. `spirv(sky)` is a text with the shader and all that it calls, and its first function is called `sky` in there. Noice's `StagePlan` takes such texts. `noira check` looks at every shader, also at those that nothing uses yet.
- The params of a `vertex fn` come from the lists of corners, in their order: the first one is at location 0. `vertex_index` and `instance_index` are the numbers of the corner and of the copy. It gives back a `vec4` with the place on the screen, or a record with `position: vec4`. The other fields go on to the `pixel fn`, which takes the same record. Numbers change evenly between the corners, and ints stay as they are at the first one. In a `pixel fn`, `position` is the pixel.
- A `pixel fn` gives back a `vec4`, or a record with one color for each picture that it draws into. A field `depth=0.0` there says how far away the pixel is. `discard()` leaves the pixel out.
- `bind weather: Weather at 0` is what the program hands over: a record with values, a list such as `[ivec4]`, a `picture` or a `reader`. The number is Vulkan's binding, and `at 1, 0` is binding 0 of set 1. Shaders can only read it, apart from a `compute fn`, which can change the items of a list.
- `vec2`, `vec3` and `vec4` are numbers side by side, `ivec2` to `ivec4` ints, and `mat3` and `mat4` matrices, made of their columns. `vec4(at, 0.0, 1.0)` puts parts together, and `vec3(1.0)` is the same number three times. `place.xy` and `color.rgb` are some of the parts, and can be set too. `+`, `-`, `*` and `/` work part by part, also with a single number, and `==` compares all parts. `m * v` turns a vector by a matrix, and `v * m` does it with rows and columns the other way round.
- Shaders have most functions for math and bits that programs have, and they also take vectors. New are `sample`, `sample_level`, `picture_size`, `dot`, `cross`, `length`, `distance`, `normalize`, `reflect`, `pow`, `exp`, `log`, `tan`, `asin`, `acos`, `ceil`, `fract`, `step`, `smoothstep`, `transpose`, `inverse`, `ddx`, `ddy`, `fwidth`, `as_int` and `as_number` for the bits of a number, and `pick(yes, a, b)`, which works out both.
- `ddx`, `ddy`, `fwidth` and `sample` compare pixels next to each other. Call them before an `if` that only some of these pixels go into, or the result can be anything. `sample_level` works everywhere.
- `sample(photo, at)` reads a picture that has its reader with it, which Vulkan calls a combined image sampler. `sample(photo, smooth, at)` uses a `reader` of its own.
- Records are shared as everywhere in Noira, so a `shader fn` can change one that it gets.

A `compute fn` draws nothing. It runs many times at once and writes its results into lists:

```
record Plan count=0 much=1.0

bind plan: Plan at 0
bind numbers: [number] at 1
bind results: [number] at 2

compute fn scale(index: int)
  if index < plan.count
    results[index] = numbers[index] * plan.much
```

- `index` says which of the many it is, from 0. That is the only param it can have, and it gives nothing back.
- The card starts 64 of them together, as a group, so a program asks Vulkan for `(count + 63) // 64` groups, and the function leaves out those after the last item itself.
- It can change whole items, their fields and the parts of a vector, and so can a `shader fn` that it calls.
- They don't wait for each other, except in a group, as below. When two of them change the same item, or one reads what another changes, the result can be anything.
- Noira only makes the shader. Starting it is up to a library, as with drawing.

Those in one group can share lists, which most cards read faster than those of `bind`. This one reads each item once for the whole group, and then everyone uses all of them:

```
shared near: [number] of 128

compute fn blur(index: int) of 128
  let me = index % 128
  near[me] = numbers[index]
  wait_for_group()
  let sum = 0.0
  for i in 0..128
    sum += near[i] / (1.0 + abs(number(i - me)))
  results[index] = sum
```

- `of 128` behind the params is how many are in a group, from 1 to 1024, and 64 without it. Every card can do 128. Then `index // 128` is the group, `index % 128` the place in it, and a program asks Vulkan for `(count + 127) // 128` groups.
- `shared near: [number] of 128` is a list that each group has for itself, with that many items. They can be numbers, ints, bools, vectors or records. What is in there at the beginning can be anything. Every card has room for 16 KB in all, which are 1024 `vec4`, and many have 32 KB.
- `wait_for_group()` goes on when all of the group are there. After that, everyone sees what the others wrote into the shared lists before. All of the group have to get to the same ones equally often, so one in a loop needs the same number of rounds for all, and none should be behind an `if` or a `return` that only some of them take.
- Only a `compute fn` and the `shader fn` that it calls can do this.
- Short loops are best written as `for k in 0..16`, with a count that is written there. Then the card writes out the rounds, which can take much less time.

What is different on the card:

- An `int` has 32 bits there and starts again at the other end when it gets too large. Nothing stops a shader: a division of ints by 0 and an item outside of a list give anything.
- Cards may round numbers in their own way, so the last digits can differ from one card to the next.
- There are no texts, dictionaries, `match`, `take` or mistakes, no lists of its own, and no function that calls itself.
- Only shaders have vectors and matrices, and only they can use a record with them. A program fills the memory for a `bind` with `put_number` and `put_int32`. A value begins where its size divides: numbers and ints at every 4 bytes, `vec2` at 8, `vec3`, `vec4` and matrices at 16. A `mat3` has 4 bytes of room after each column. Those are the rules `std140` and, for lists, `std430`.

### Apps for Android

`noira build notes.na --for android` makes `build/notes.apk`, which phones and tablets with a 64-bit ARM processor and Android 8 or newer can install. The app also runs on Android for Intel and AMD processors with 64 bits, such as a virtual phone on a PC, because it has the program for both. `--for android-x64 --out libmain.so` makes only the second one, as a library. It needs neither Android Studio nor Java.

- The app is named after the file: `--out Notes.apk` makes the app `Notes`. A file `app.txt` next to the program says it better, with one thing in each line. All of them can be left out:

  ```
  name My Notes
  icon notes.png
  version 1.2
  id com.example.notes
  files sounds
  home
  ```

  The icon is a square PNG, such as 432 dots wide. Android tells apps apart by the `id`, which comes from the name when it isn't there, so an app with another `id` is another app. `version` can also name a file next to `app.txt` that has the version in it, such as `version version.txt`. `files` is a file or a folder next to the program that the app brings with it, and there can be several such lines. `home` makes it one that the person can choose as the home screen, and lets it see which other apps are there.

  Two more lines without anything behind them are about the wallpaper of the phone. `wallpaper` shows it behind the window, wherever the program draws nothing solid. `sets_wallpaper` lets the program change it, and Android asks the person nothing about that. In Noice, this is a faded `ui.back` and `set_wallpaper`.

  `opens_notifications` lets the app open the notifications of the phone, and `locks_phone` lets it lock the phone. For the second one, the app has an accessibility service that does nothing else and can't read the screen, and the person has to allow it in the settings. In Noice, these are `open_notifications` and `lock_phone`.

  `shows_widgets` is for a home screen that shows the widgets of other apps. In Noice, `add_phone_widget` and `phone_widget_picture` do that.

  `switches_phone` is for a home screen that draws the bar at the top and the quick settings itself. The app can read the state of the battery, the network and the phone's switches, and change the torch, the ringer and the volume. For the brightness and for turning the screen, the person has to allow it in the settings first. In Noice, these are `phone_switches`, `switch_phone` and `open_phone_settings`, and `window.own_bar` hides Android's bar.

  `upright` keeps the app upright when somebody turns the phone. On tablets with a new Android, the system can turn it anyway.

  Some things of Android only work from Java, such as a service of the system. An app can bring its own Java part for them, but `noira build` doesn't put that into the `.apk`. Build the app, take `classes.dex` and `lib/` out of it, and make your own `.apk` with them, your manifest and your classes as `classes2.dex`. The libraries have to stay uncompressed and aligned to 16 KB, or the manifest needs `extractNativeLibs="true"`. The activity in the manifest is a class that extends `noira.Phone`. In it, `askedByProgram` answers what the program asks with `noice.ask_java`, and `tellProgram` sends a text to `window.java_says`. `lend` gives the program a `HardwareBuffer`, which it shows without copying it. When that activity is destroyed, the program ends and takes the whole process with it, also a service in the same process.

  A Java part can also let the program draw over other apps, for a bar, a panel or the like. `Phone.startOver(service, Bars.class)` starts the program without a screen of its own, so the app in front goes on. `Bars` is the class that extends `noira.Phone`, and the manifest needs it as an activity too. `new noira.Pane(phone, place, content)` makes a window, where `place` is a `WindowManager.LayoutParams` of Android with the size, the place and the type of the window. `show`, `hide`, `move` and `close` do what they say, and `use` picks the pane that the program draws into and gets fingers from. There can be several, and what the program drew into the others stays there. `content` is a `View` for screen readers, or null. Android needs a permission for each type of such a window. One process runs one program: with several, give each activity its own process, and name its library with `android.app.lib_name` in the manifest.

  `owner` is for an app that controls a whole phone, such as one that pauses all other apps for a while. The line alone changes nothing. Someone has to connect a computer to a phone without any accounts and run this once:

  ```
  adb shell dpm set-device-owner com.example.notes/noira.Owner
  ```

  After that, the app can pause other apps and forbid things such as installing new ones, and the phone doesn't let anyone remove it. So give the program a way to stop being the owner, or only a reset of the phone ends it. In Noice, `pause_apps`, `forbid` and `leave_phone` do all this.
- The first time, Noira makes a key and signs every app with it: `.noira/android.key` in your home folder, or `noira\android.key` in `%APPDATA%` on Windows. A phone only takes a new version of an app that has the same key. Keep a copy, and don't give it to anyone.
- `read_file("sounds/ring.ogg")` finds what `files sounds` brought, and `write_file("notes.txt", …)` writes into the same folder, which belongs to the app and goes away with it. A new version of the app writes its files over older ones with the same names, so save what the person makes under other names.
- What the program prints goes to the log of the phone, which `adb logcat -s Noira` shows. `args()` and `environment` are empty.
- A library for Linux in `library "libc.so.6"` is also the one for Android, where the number at the end is left out. A library that only Android has, such as `library "libandroid.so"`, is only asked for when lines under `if platform() == "android"` call it.
- `library "libmain.so"` is the program itself. `fn own_app() -> int = "android_app"` in it gives the address of what Android said when it started the app, for libraries that open windows. `add_android_start` in `compiler/arm64.na` says what is there.
- The keyboard of the phone, what is copied, other apps and sound need Java, so each app has a small part in it, from `compiler/Phone.java`. The variables `NOIRA_KEYS`, `NOIRA_COPIES`, `NOIRA_APPS`, `NOIRA_SOUNDS` and `NOIRA_TURNS` of the C library, which `getenv` gives, are the numbers of five sockets to it, and the start of that file says what goes through them. Noice uses them.
- An app asks the phone for the most pictures a second that its screen can show, such as 120 or 144. `NOIRA_RATE` is that rate times 1,000. The phone can still choose another one, for example to save the battery.
- With `--out notes.so`, you get only the library, for an app that you put together yourself.
- The app may use the internet. Nothing can change that yet.

### Apps for Macs

`noira build notes.na --for mac` makes a program for Terminal. With a name that ends in `.app`, it is an app, which Finder shows with its name and icon and opens with a double click:

```
noira build notes.na --for mac --out Notes.app
```

- This works on every system, but Windows doesn't keep the mark that says a file is a program. An app from there needs `chmod +x Notes.app/Contents/MacOS/Notes` once on a Mac.
- `app.txt` next to the program gives the app its `name`, `icon`, `version`, `id` and `files`, as [for Android](#apps-for-android). The other lines there change nothing on a Mac. Finder shows what the file is called, so `Notes.app` for an app named `Notes` fits best. Icons for Macs usually have an edge of 1,024 dots, round corners and some empty space around them, and macOS doesn't add those itself.
- The app starts in the folder with its `files`, so `read_file("sounds/ring.ogg")` finds what `files sounds` brought. Don't write there: macOS may not start an app any more that has changed. What the person makes belongs into a folder of theirs.
- What the program prints goes nowhere when Finder starts it.
- You don't need an account at Apple. The Mac that built an app starts it, and so does one that got it with a USB stick or `scp`. When somebody downloads it with a browser, macOS refuses to start it until they allow it in the settings under Privacy & Security. Only apps that Apple has checked start without that, which takes a paid account, and Noira can't send them there.
- An app with the same name is replaced. Any other folder with that name stays, and Noira says so.

### Programs for Windows

`app.txt` next to the program says what Windows shows about it:

```
name Notes
version 1.2
windows_icon notes.ico
```

- `name` and `version` are in the properties of the file and in the task manager. `version` can also name a file that has it.
- `windows_icon` is an `.ico` file with the icon in several sizes, such as 16, 32, 48 and 256 dots. The Explorer and the taskbar show it. A program gets it for its own windows with `LoadIconW` and the number 1.

### Functions for other programs

Programs in other languages, such as an engine written in Rust, can call functions written in Noira. Write `export` in front of those:

```
export fn count_walls(walls: bytes, kind: int) -> int
  let found = 0
  for i in 0..length(walls)
    if get_byte(walls, i) == kind
      found += 1
  return found
```

`noira build walls.na --library` turns the file into a `.dll`, `.so`, `.dylib` or `.wasm`, depending on `--for`. It needs no `fn main()` then.

- Such a function takes `int`, `int32`, `number`, `bool` and `bytes`, and gives back one of the first four or nothing. For longer results, let it take `bytes` and write into them. The caller sees those changes when the function ends.
- The caller calls it with the address of a table: the memory to use, a place for the result, and then what the function takes. `compiler/exported.na` says what is where, and [tests/calls.py](tests/calls.py) is a small program that does it.
- With `--out walls.s`, `noira build` writes assembly text and no library file, for every system except the web. A Rust program can have that inside of it with `global_asm!(include_str!("walls.s"), options(raw))`, so there is no second file to hand out. The functions are then called `walls_count_walls` and so on, after the file and the function. [tests/calls.rs](tests/calls.rs) shows all of it.
- The compiler finds out which `bytes` a function only reads. The caller says which ones nobody may write to, as `exported.na` describes. In Rust, those are a `&[u8]`. If the function could write into them, the call gives back a mistake and nothing else happens. So a new version of a function that starts to write can't damage anything. All other `bytes` need memory that the function may write to.
- The caller lends the memory, 1 MB or more. Every call starts with all of it empty, so nothing stays from one call to the next.
- After a mistake the function gives back something other than 0, and the table has the message with its line. The program that called it goes on. On the web, the call ends in a trap that the page has to catch.
- One library can only run one call at a time, so calls from several threads have to wait for each other.
- These functions can't use files, other programs or the clock, and what they `print` goes nowhere.

### Memory

Everything is freed as soon as nobody owns it, so a program can stay open for hours. Nothing has to be freed by hand.

```
record Job name=""
record Manager jobs:[Job] last:Job

fn add_job(m: Manager, take job: Job)
  push(m.jobs, job)

fn finish_all(m: Manager)
  for take job in m.jobs
    print(job.name)
    m.last = job
```

- A name, a field or a list owns the record or list that is in it. When it gets something else or ends, the old one is freed.
- A function only borrows what it gets. It can read and change it, but not keep it. With `take` in front of the name, it owns it, and the caller can't use it any more.
- A name still works after `push(m.jobs, job)` or `m.last = job`. The list or field owns the job then, and `job` is borrowed from there.
- A function can give back something that it found in what it got, such as `return m.jobs[i]`. Whoever called it borrows that, and changing it changes the one in the list. Such a function can't give back something new on another line, only `none`.
- What is borrowed can't be used any more once its owner may be gone, for example after `clear(m.jobs)`.
- `take ui.last` takes something out of a field. The field is empty after that: `none`, or a list with nothing in it.
- `for take job in m.jobs` hands over one item after the other. The list is empty after that.
- `copy(job)` makes a second one, with everything that is inside. Changing it doesn't change the first.
- Text needs none of this, because it never changes. Numbers don't either.
- `noira check` says where something is kept that was only borrowed, or used after it may be gone, and what to write instead. A program that passes can't use memory that was freed.

## Versions

Before 0.1.0 there were two compilers: one in Rust, and the one in `compiler/`, which is written in Noira. Since 0.1.0 there is only the second.

"Used by the compiler" matters because each version is built with the one before. The compiler may only use what the last version already had.

### 0.3.238

- **Fixed:** on Macs, `free_unused()` gave nothing back to the system, so a program kept the most memory that it ever needed. A small program that lets go of 200,000 short texts held 21 MB afterwards, and now holds 4.

### 0.3.237

- **Fixed:** the compiler stopped with a mistake of its own when a program shifts by a fixed number above 63, such as `shift_right(n, 1000)`. Now the program stops there and says that a shift goes from 0 to 63.

### 0.3.236

- **Fixed:** the compiler stopped with a mistake of its own when a program adds a value to a list, or makes an int of a number, that always stops the program, such as `push(l, f(true))` when `f` begins with `expect(not a)`. With `for i in 0..f(true)`, the program crashed without saying why.

### 0.3.235

- **New in programs:** contracts. `needs(n > 0)` and `gives(result >= 0)` at the start of a function say what it asks for and what it promises, and `keeps(i >= 0)` at the start of a loop is true in each round. "Contracts" above says how. `noira outline` shows them, and `noira fix` turns `requires` and `ensures` from other languages into them.

### 0.3.234

- **Fixed:** the compiler stopped with "there is no item -1 in this list" when a part of a text was compared with something and then went into a field of a new record.
- **Fixed:** the compiler stopped in the same way when a fixed value too large for an `int32`, such as 4294967295, went into a field or a list with such ints. Now it builds the program, and that stops at this line.

### 0.3.233

- **Faster:** in a loop for eight rows that take turns in memory, a loop over blocks such as `for b in 0..8` stays a loop, and is no longer written out. The code for it takes a quarter of the space. A processor remembers the last code that it ran, and now it has room for the code around the loop too. A Ryzen 5700X3D took about 690 ns for 8192 weights with the long code when other code ran in between, and about 430 ns with a loop. That was measured with the same steps in C.
- **Faster:** in a long loop, a sum only has a register when nothing else there needs it more often.

### 0.3.232

- **Faster:** a loop for one row can keep something in a block for later in the same round, such as the sizes that the next products need, without leaving the fast way. It writes them with `put_int32`, or with a loop of 8 or 16 `put_int16`, at places that are the same in each round, and the ints for that can come from `get_int32`. What follows takes them from registers, so nothing waits for memory. Such a loop takes 3 to 8% of the time that it took before.

### 0.3.231

- The test for `NOIRA_CORES` also works on a processor with one core. Nothing in the language changed.

### 0.3.230

- The test for `NOIRA_CORES` says what it got when that is wrong. Nothing in the language changed.

### 0.3.229

- The compiler can be built from its oldest release again. Code since 0.3.214 used `//` and functions such as `push_all`, which that release doesn't have. The programs that it builds are the same.

### 0.3.228

- The tests on GitHub run again. They start from an old release, which can only be read with a token since the repository moved. Nothing in the language changed.

### 0.3.227

- **New:** below `library` without the name of a file are functions whose address the program finds out while it runs, as in `fn add(at: int, a: int32, b: int32) -> int32 = at`. So a program can look for a library that not everybody has, open one in any folder, and go on when it's missing. "Libraries in C" above says how.

### 0.3.226

- **Faster:** loops for one row at a time whose products have a third side take about 20% less time for weights with 6 bits and 8% less for those with 4. The eight sizes in 16 bytes are now read and moved to the right together, and each register of products picks its own. Bytes that only one multiplication needs are read by the multiplication itself.
- **Faster:** such a loop can stand in another one over the rows, with places such as `r * (count * 16) + s * 16`. A product of names that stay the same was too much for it before, and those loops took more than 100 times as long.

### 0.3.225

- **Faster:** the loops for eight rows and several words at once take about 15% less time when only two products fit in 16 bits, as for weights with 6 bits and a third side. They now go through four rows of bytes at a time for all words, so that nothing has to wait in memory in between.

### 0.3.224

- **Fixed:** a function that used one name for two lists, one after the other, could get wrong numbers without a message. That happened when they had items of different types, such as an `[int]` in a loop and a `[number]` after it, and when the first one was another name for a list that the function got. Programs where each list in a function has its own name weren't affected.

### 0.3.223

- **Faster:** a `compute fn` tells the graphics card to write out the rounds of short loops, such as `for k in 0..16`. Multiplying large tables does about half as much again per second that way on a card where this was measured. It's for loops whose count is written there, also as a `const`, with up to 64 rounds, and up to 1024 together with the loops in them. Those with `wait_for_group()` in them stay as they are, and so do all loops in a `vertex fn` or `pixel fn`.

### 0.3.222

- **Faster:** the loops for eight rows and several words at once can have `get_int16` on both sides, two products for each sum, as in `total += shift_right(get_int16(a, z + j * 4), 3) * get_int16(b, y) + shift_right(get_int16(a, z + j * 4 + 2), 3) * get_int16(b, y + 2)`. Four times 8 sizes, eight rows and four words take 30 instead of 4000 ns. `shift_right` or `bit_and` has to say that one side is small enough for two products to fit in 32 bits.
- **Faster:** in such loops with a third side, the words share what is read and taken apart of the rows, which takes about a quarter less time for weights with 4 bits. Two third sides can also take turns in one loop.

### 0.3.221

- **Faster:** the loops for eight rows and several words at once also work when the sums could need more than 32 bits, such as those of weights with 6 bits and a third side. 2048 of those and four words take 124 instead of 14300 ns. The results are as exact as before.
- **Faster:** `put_int16` and `put_byte` in a loop take a third of the time when something on the way is below 0 or has more than 16 bits, as long as only its last 16 bits matter. 768 products such as `(bit_xor(get_byte(a, i), 128) - 128) * bit_and(get_byte(b, i), 15) * 8` take 39 instead of 123 ns, and 64 in a loop that always has as many take 4 instead of 11.

### 0.3.220

- **New:** the rounds of a `compute fn` that the card starts together can share lists, as in `shared near: [vec4] of 512`, and `wait_for_group()` waits until all of them are there. `compute fn multiply(index: int) of 128` picks how many are in a group. "Shaders" above says how.
- **Faster:** `a % 128` in a shader takes one step when the number behind it is a power of 2.

### 0.3.219

- **Faster:** the loops for eight rows and several words at once can have a third side for each row too, as in `(four products) * shift_right(get_int16(sizes, at + j * 2), 3)`, and other loops with few rounds around them. 2048 weights and four words take 143 instead of 7900 ns that way. Without the `shift_right`, such sums could need more than 32 bits, and then it stays one at a time.
- **Faster:** loops that fill a row with `put_int16`, such as `put_int16(out, i * 2, get_byte(a, i) * get_byte(b, i))`, or that read one with `get_int16`, in rows, sums and `if`. 64 products take 8 instead of 57 ns. It has to be certain that each value fits in 16 bits, and `bit_and` can say so: `bit_and(get_byte(a, i), 63) * bit_and(get_byte(b, i), 63) * 8`.
- **Fixed:** sums from the loops of 0.3.218 took up to ten times as long when some of the ints with 16 bits were below 0. Now that makes no difference.

### 0.3.218

- **Faster:** loops that add up products of bytes into an int and make one number of it in each round, as for a row of weights with few bits and a column. The products can have a third side that stays the same for 16 or 32 of them: `total += bit_and(get_byte(raw, at + i), 15) * (bit_xor(get_byte(a, from + i), 128) - 128) * get_int16(sizes, place + i // 16 * 2)` with `for i in 0..32`, several such loops, and `sum = multiply_add(steps[s], number(total), sum)` behind them. 2048 weights with 4 bits take 69 instead of 2800 ns that way, and with 6 bits 136 instead of 6900. Written with an int for each size, those with 4 bits took 347 ns. The int is as exact as before. With `shift_right(get_int16(...), 3)`, it is certain that 32 bits are enough, and then it takes 57 and 100 ns.
- **Faster:** so do sums of products where a side has 16 bits, such as `sum += get_byte(a, s * 8 + i) * get_int16(b, s * 16 + i * 2)` with 8, 16, 32, 48 or 64 rounds, in about a fifth of the time. Of two times `get_int16`, one needs `bit_and` or `shift_right` around it, so that it isn't too large.

### 0.3.217

- **Faster:** two small loops that put rows side by side, with numbers or ints of 32 bits, as in `out[to + k * 8 + r] = a[at + r * wide + k]` with `for k in 0..8` and `for r in 0..8` around it, or the same with `put_int32` and `get_int32`. A square of eight takes 6 instead of 34 ns, and one of four 3 instead of 12. To turn a large table, go through it in such squares: 1024 rows with 1024 numbers took 9.4 ms with two plain loops, and take 1.4 ms that way.
- **Faster:** `out[i] = get_number16(block, at + i * 4)`, where each number with 16 bits takes 4 bytes, reads eight at once. 32 of them take 4 instead of 75 ns.

### 0.3.216

- **Faster:** loops with `at once` no longer slow down when there are more threads than free cores. A thread without work now lets others have its core, so one that was stopped in the middle of its part goes on. Eight threads on four cores took twice as long as four, and now take the same time. It helps as well when another program is busy.
- **Changed:** these loops use one thread for each core, and not two on processors that have room for two on each. Two share the memory and the sums of their core, so they gain little.
- **New:** `NOIRA_CORES=12 ./server` chooses how many threads the loops of a program use. The result is the same with each number.
- **Fixed:** on Windows, such loops only count the processors that the program may use, as with `start /affinity`.

### 0.3.215

- **New:** `compute fn change(index: int)` runs many times at once on the graphics card, and can change the items of a list from `bind`. `spirv(change)` gives the finished shader. The card starts 64 of them together, and a program or a library starts them through Vulkan. Drawing shaders can still only read. "Shaders" above says how.

### 0.3.214

- **Faster:** loops over lists of numbers work on eight at once when a place has a product of a sum in it, as in `out[(i * many + q) * size + x] = a[x]`.

### 0.3.213

- **New:** a round of a loop with `at once` can have several rows of its own in a flat list: `out[(i * many + q) * width + x]` with `for q in 0..many` and `for x in 0..width`.
- **Faster:** loops with sums side by side also keep them in registers when a row that is read goes on by something that stays the same, as in `b[at + k * step + j]`, or begins at a place from a list of ints, as in `b[places[k] + j]`. `kernel` in `tests/programs/far_steps.na` takes about a 30th of the time.

### 0.3.212

- **Faster:** a loop over several rows at once, where each begins `wide` behind the last one, tells the processor to get the rows after those already. With tables that don't fit in the near cache, `six_bits` in `tests/programs/six_bits.na` is more than twice as fast, and loops over four rows with 8 or 4 bits are 40 to 60% faster when the rows are long.

### 0.3.211

- **Faster:** in loops that multiply several rows of bytes with one other at once, a byte can be put together from two places, as in `bit_or(bit_and(get_byte(raw, a + i), 15), shift_left(bit_and(get_byte(raw, b + i), 3), 4))`, and `+` does the same. `six_bits` in `tests/programs/six_bits.na` does about ten times as many products in a second.

### 0.3.210

- **Faster:** a list that is made with `filled(count, 0.0)` right in front of a loop `for i in 0..count` isn't filled first when that loop sets all of its items, as in `out[i] = a[i] + b[i]`. Adding two lists of 65,536 numbers into a new one takes about 40% less time. Both can say `length(a)` instead of `count`.

### 0.3.209

- **Faster:** loops with a fixed number below 0, as in `x[i] = max(-88.0, min(88.0, x[i]))`, work on eight at once, and take about a sixth of the time.

### 0.3.208

- **Faster:** in loops that multiply four rows of bytes with one other at once, two loops of 16 rounds right after each other, for 16 bytes and the next 16, are done as one with 32. So each 16 bytes can have a size of their own. `four_rows` in `tests/programs/two_sizes.na` does about 55% more products in a second.

### 0.3.207

- **Faster:** loops that make bytes of bytes, as in `put_byte(out, i, bit_and(shift_right(get_byte(raw, at + i), 2), 3))`, work on 32 at once instead of 16, and do up to four times as many bytes in a second.
- **Faster:** short loops over bytes that always have as many rounds, such as `for i in 0..32`, ask for all of their places once in front of the first when they come right after each other, and have their rounds written out. Four such loops in `tests/programs/short_rows.na` take about 40% of the time.
- **Faster:** `bit_or` and `bit_xor` of two bytes are known to fit in a byte, so `put_byte` of them works on many at once.

### 0.3.206

- **Faster:** loops that make numbers of bytes or other ints, as in `out[i] = number(get_byte(block, at + i) - zero) * by`, work on eight at once, and take about a fifth of the time. The ints can go through `bit_and`, `shift_right`, `+`, `-` and `*` first, and come from a list of `int32` too.

### 0.3.205

- **Faster:** when each round of a loop that is written out, such as `for t in 0..4`, adds up ints for the same eight rows of bytes, those bytes are only read and prepared once for all of them. `four_q4` in `tests/programs/eight_rows.na` does about 40% more products in a second, and `four_q8` about 20% more.
- **Faster:** sums side by side can be in rows that are `wide` apart, as in `out[at + r * wide + j] += ...` with `for r in 0..6`. They stay in registers for the whole loop.
- **Faster:** the loop that only does what a faster one in front of it can't do doesn't take registers away from that one any more.
- **Fixed:** in a function with a loop in loops that calls a lot, and another call that runs rarely, a value could get lost in the rare one.

### 0.3.204

- **New:** `core_count()` gives how many cores a loop with `at once` uses.
- **Faster:** loops that look for the largest or the smallest number, as in `most = max(most, abs(x[at + i]))`, work on eight at once.
- **Faster:** loops that make bytes of numbers, as in `put_byte(block, to + i, bit_and(int(x[at + i] * by), 255))`, work on eight at once, and can add up the ints too. For 32 numbers, looking for the largest one and making bytes takes a fourth of the time.
- **Faster:** `out[to + i] = get_number16(block, at + i * 2)` makes eight numbers at once, and takes about a 25th of the time.
- **Faster:** a loop that multiplies four rows of bytes with one other at once, where each row begins `wide` bytes behind the last one and `t * wide` is in the place. `four_rows_q4` in `tests/programs/four_rows.na` is such a loop, and does nearly twice as many products in a second as a loop for one row at a time.
- **Faster:** when a loop has more sums side by side than there are registers, the sums keep theirs, and what is only read goes to memory. Loops with three rows and 32 sums for each are about 15% faster.
- **Fixed:** an int that a loop with sums side by side worked out but never used could get too large without stopping the program.
- **Fixed:** a loop over `[int32]` or `bytes` that ends near the smallest int there is, and so has no rounds, could crash.

### 0.3.203

- **Faster:** a list that is made with `filled(rows * width, ...)` right in front of a loop on all cores isn't filled first when that loop sets all of its items, as in `out[i * width + k] = ...` with `for k in 0..width`. Before, one core filled it while the others waited.
- **Faster:** `filled` needs about 30% less time for lists with many items.
- **Faster:** a loop that works out many sums of products at once has one more register for them, because a number that is the same for all eight is read from memory by the instruction that needs it.
- `tests/programs/tables.na`, the fast way to multiply two tables, works on six rows at once instead of five. It needs about 11% less time for 2048 rows and columns on four cores, and 4% less for 1024.

### 0.3.202

- **Faster:** a loop that multiplies one row of bytes with four others at once, where `for t in 0..4` adds up an int in a loop of 16 to 64 rounds and then adds it to `sums[t]`. `row_four_q8` and `row_four_q4` in `tests/programs/eight_rows.na` are such loops. They do 29 to 36 billion products in a second on one core with 8 bits, and 26 to 32 billion with 4 bits.

### 0.3.201

- **New:** `get_int16(block, at)` and `put_int16(block, at, n)` read and write ints with 16 bits in `bytes`. What is read has a sign, and what is written can go from -32768 to 65535.
- **Faster:** products of bytes that are added up side by side can also have `get_int16` on one side. When the same numbers meet many rows of bytes, they only have to be made wider once that way.
- **Faster:** a loop that works on eight rows of bytes at once, as for the weights of a language model, with an int for each row that adds up products in a loop of its own. Four bytes of one row lie next to each other in memory, then four of the next one. `tests/programs/eight_rows.na` has such loops for 8 and 4 bits. For four tokens they do 45 to 55 billion products in a second on one core with 8 bits, and 57 billion with 4 bits, where a loop for one row at a time does 23.
- **Faster:** `multiply_add` and `get_number16` take one or two instructions in a loop that works out the sums of four blocks of bytes at once. Such a loop over one row of weights is four times as fast.

### 0.3.200

- `tests/programs/tables.na`, the fast way to multiply two tables, needs 7.2 ms instead of 7.8 for 1024 rows and columns on four cores. Its strips are lists of their own, so no memory is filled and copied for them on one core while the others wait, and a core does more rows before it takes the next ones.

### 0.3.199

- **Faster:** in loops with sums side by side, `get_number(block, at)` and `get_number16(block, at)` can also be at a place that is the same for all eight, such as the scale of a block. Reading the scale of a block takes one instruction then, and no check in each round.

### 0.3.198

- **Faster:** sums that lie side by side in a list stay in registers, eight in each, on Windows and Linux with an x64 processor. That is for a loop with `for j in 0..8` inside of it, where each line is like `sums[t * 8 + j] += by * a[b * 32 + t * 8 + j]`. Around the inner loop there can be others with up to 16 rounds, such as `for t in 0..4`, so that several registers take turns. Besides items, the numbers can come from `get_number`, `get_number16`, and `number(...)` around products of bytes, always two that are next to each other. Multiplying two tables with 1024 rows and columns this way takes 8 ms on four cores, where three plain loops take 35.
- **New:** `multiply_add(a, b, c)` is `a * b + c`, rounded only once. It gives the same on every processor, and in loops as above it is one instruction for eight numbers.
- **New:** `get_number16(block, at)` reads a number with 16 bits from `bytes`, as files of language models have them.
- **Fixed:** a loop with at most 8 rounds and a `break` that always happens made the compiler stop. That came with 0.3.197.

### 0.3.197

- **Faster:** a loop that calls a function which adds up a block of 16, 32, 48 or 64 rounds of bytes, as in 0.3.193, works out the sums of four of its rounds at once, on Windows and Linux with an x64 processor. Rows of blocks with 32 weights of 8 or 4 bits and a scale for each block, as language models have them, take about half the time. The function has to be only `let sum = 0`, the loop and `return sum`, and no line of the outer loop may change any bytes. The results are the same to the last bit.
- **Fixed:** a loop over bytes or a list with `start + i` as the place, where `start` was nearly as large as an int can be, could read memory that isn't there and crash. Now it stops with the usual message.
- **Faster:** places such as `start + i * 34` in a loop are asked for only once too, wherever `start` is.

### 0.3.196

- **Faster:** the threads of loops with `at once` stay awake for about a millisecond after a loop, and no longer for a tenth of that. Programs that do a little work on one thread between short loops had to wake them each time. A loop of 70 microseconds that comes once in a millisecond takes less than half of that now, and took longer than on one core.

### 0.3.195

- **New:** `file_bytes(path)` gives the bytes of a file without reading it first. The system brings the parts that the program looks at, so a file of many gigabytes opens at once, and all rounds of a loop with `at once` can read from it.
- **Faster:** sums of products of bytes ask for memory a little ahead, on Windows and Linux with an x64 processor. Going through 285 MB in rows of 32 takes less than half the time. The checks in front of such a row take less time too, and it no longer matters if the row is behind the first gigabyte.

### 0.3.194

- **New:** `put_memory(block, at, address, count)` copies `count` bytes from an address into `bytes`, as `memcpy` of a C library does. The address comes from a library, such as that of a large file which `mmap` or `MapViewOfFile` shows as memory, and Noira can't check that it is right. The rounds of a loop with `at once` can use it too, where they can't call a library.

### 0.3.193

- **Faster:** sums of products of small whole numbers work on 16 places at once, two times in each round, on Windows and Linux with an x64 processor. That is for loops such as `for i in 0..count` with `sum += get_byte(a, i) * get_byte(b, i)`, also with several products, differences and the bit functions, as long as each side of a product fits in 16 bits with a sign. `bit_xor(get_byte(a, i), 128) - 128` is a byte with a sign, from -128 to 127, and takes no time of its own there. A row of 896 such products runs 5 times as fast as before, and a row of 32 twice as fast. The sums are exact, as before.

### 0.3.192

- **Loops on all cores:** `for i in 0..n at once` shares the rounds of a loop between all cores of the processor. The result is always the same as without it, because Noira checks that no round changes what another one looks at. "Loops on all cores" above says how.

### 0.3.188

- **Faster:** `push_all`, and `push` with several values, make a list longer where it is when there is room behind it. Until now they always moved it to a place twice as large. On Windows, a list of 230 MB that grew this way held 384 MB in two places, and now holds 256 MB in one.
- **Better:** lists and texts of 4 MB and more have room to get to 3.5 GB without moving. Before, one that began with 4 MB had to move at 128 MB.

### 0.3.186

- Programs built for Windows with 0.3.184 or 0.3.185 could stop with an access violation when they searched, cut or compared a text of 4 MB or more that filled its memory to the end. Build them again.

### 0.3.185

- `noira --version` names the version again. In 0.3.184 it was missing.

### 0.3.184

- **Faster:** programs on Windows take memory only as they need it, in steps of 256 KB, and a list of 1 MB or more gets a quarter more room each time instead of twice as much. A program with 60 long lists that took 258 MB takes 167 MB now.

### 0.3.183

- `free_unused()` also gives back small pieces. Where nothing is used in 32 KB or more beside each other, the system gets that memory, and a program can later use it for pieces of any size. Until now only free pieces of 256 KB and more went back, and only for the same size again. A program that kept 700 records out of 700 MB held 407 MB afterwards, and now holds 36. The first call takes about 25 ms for 50 MB of free pieces, and the next ones less than 1 ms.

### 0.3.182

- **Better:** programs on Windows ask for memory in smaller steps, 1 MB at first and as much as they already have later, up to 16 MB. Windows counts what a program asks for even when it never uses it, so a small program counts about 15 MB less.

### 0.3.181

- **New in programs:** `append_file("notes.txt", more)` writes at the end of a file, and makes it when it isn't there. It can go wrong, like `write_file`.

### 0.3.180

- **A library of C can take lists of ints too**, as `cells: [int]` or `small: [int32]`, and gets them without a copy, as it does `[number]`.

### 0.3.179

- Only the test of `free_unused()` changed.

### 0.3.178

- **New in programs:** `free_unused()` gives the memory that a program has free back to the system, in pieces of 256 KB and more. It's for programs that worked a lot and now rest, such as a page in a browser that has loaded. The program can go on afterwards as before, and the first use of that memory takes a little longer.

### 0.3.177

- On Windows, memory that a program gives back no longer counts as its own there either ("commit size" in the Task Manager). Until now only the memory in use fell.
- On Windows, a program that asks for many large pieces no longer loses up to 16 MB with each of them.

### 0.3.176

- A program gives large pieces of memory back to the system when more than 32 MB of them wait unused. Until now it kept each size that it had needed once. A program that filled 60 lists of up to 72 MB, one after another, still took 474 MB afterwards, and now takes 20. The piece that was used last stays, so loops that need the same large list again and again are as fast as before.

### 0.3.175

- **New:** a program for Windows can have an icon. `windows_icon notes.ico` in `app.txt` next to the program names it.

### 0.3.174

- **Faster:** programs with many calls to small functions, such as a recursive `fib`, take about a tenth less time, and those that ask about a single bit with `bit_and(n, 8) == 8` or work out `3 * n + 1` can take a fifth less. Noice's notes app is 2% smaller.
- **Fixed:** the block after `else` can end with a function whose own last lines are a `match` that always ends with `exit`. Before, that depended on which function came first, and since 0.3.173 also on timing.
- **Fixed:** building on several cores takes less memory on Windows, because threads use what earlier ones left over.

### 0.3.173

- **Faster:** the compiler also reads and checks a program on all cores, on Windows and on Linux for x64. With 4 of them, `noira check` takes a third of the time for Noice's notes app, and `noira build` less than half.

### 0.3.172

- **Fixed:** `noira version` said nothing in 0.3.171, because its number was missing.

### 0.3.171

- **Faster:** on Windows and on Linux for x64, the compiler writes the machine code of functions on all cores. With 4 of them it builds itself in less than half the time, and Noice's notes app in three quarters of it. A program has the same bytes however many cores there were.

### 0.3.170

- **Faster:** reading and checking a program takes about 40% less time than in 0.3.168, and small programs build in 16 milliseconds instead of 27. The notes app of Noice takes 1.1 seconds instead of 1.7. On Linux, the compiler marks what it built as a program by itself now, without starting `chmod`. The programs that it builds have the same bytes as before.

### 0.3.169

- **Faster:** building a large program takes about a fifth less time, and a quarter of the memory. The compiler builds itself in 0.92 seconds instead of 1.15, with 222 MB instead of 795. It uses the memory of a function again for the next one. The programs that it builds have the same bytes as before.

### 0.3.168

- **Fixed:** in 0.3.167, an answer such as `op == Op.a` could be wrong after a long `match` on `op` that had asked the same.

### 0.3.167

- **Faster:** 8 or more questions in a row about the same int, as a long `match` asks them, are now one jump through a table. A program that goes through a list of steps this way runs up to 2.4 times as fast. In a browser, a long `match` still asks about the middle first.

### 0.3.166

- **Docs:** "Shaders" says where `ddx`, `ddy`, `fwidth` and `sample` work.

### 0.3.165

- `bootstrap.bat` gets the released 0.0.32 from the new address. It is the same file, with the same SHA-256.

### 0.3.164

- Noira and our other projects are at `github.com/kynthesis` now, and the links say so. Nothing in the language changed.

### 0.3.163

- The compiler builds from the released 0.0.32 again. The last three versions used words in it that that one doesn't have.

### 0.3.162

- A test of the compiler copies `app.txt` too. Nothing in Noira changed.

### 0.3.161

- **New:** `Page(2)` is the choice of an `enum` with two before it, so a program can keep choices in ints and read them back. `int(page)` was there already.
- **New:** `number64_bits(x)` gives the 64 bits of a `number64` as an int, and `number64_of_bits(n)` turns them back. Neither takes any time.
- **Faster:** a `match` with 8 arms or more asks about the middle first, so the last of 100 arms takes 7 questions instead of 99.

### 0.3.160

- **New:** shaders are written in Noira. `vertex fn`, `pixel fn` and `shader fn` run on the graphics card, `bind` names what the program hands over, and `spirv(sky)` gives the finished shader as SPIR-V. "Shaders" above says how.

### 0.3.159

- **New:** programs for Windows have their name and version in the file when an `app.txt` stands next to them, as apps for Macs and Android do. The properties of the file and the task manager show them. `noira.exe` has them too.
- `version` in `app.txt` can also name a file that has the version in it, such as `version version.txt`.

### 0.3.158

- **Fixed:** a program that made the same lists and dictionaries again and again could need more memory each time, when several of them grew side by side. A dictionary of 1,000 ints, made and freed 1,000 times, left 10 MB behind. Now it leaves nothing. Lists and dictionaries that grow side by side are also 10 to 30% faster to fill when they get long.

### 0.3.157

- **New:** `callback fn` is a function that a C library can call, and `address_of` gives its address. With it, a program can use what reports back by calling something, such as windows and web views. "Libraries in C" above says how. It works on Windows, Linux and Macs, and in apps for Android.

### 0.3.156

- **Faster:** `text` of a `number` takes about 17 nanoseconds instead of 58, and for very large or small ones instead of 880 to 1,320. `%` between numbers takes 3 instead of 32, and 7 instead of 290 when one is far larger than the other. Measured on a Core i7-14700K. The results are the same to the last bit.
- **Changed:** the messages for a wrong index, slice, shift, `pop`, byte or `int` have new words, such as `there is no item 5 in this list. Its 3 items go from 0 to 2.`
- **Fixed:** on Windows, `run("tool-1.2")` finds `tool-1.2.exe` in the folders of `PATH`.

### 0.3.155

- **New:** text boxes work in a `noira.Pane`, with the keyboard on the screen and a real one. The window needs the keys for that, so its place has to be without `FLAG_NOT_FOCUSABLE`. It was tried on a virtual phone with Android 17.

### 0.3.152

- **Fixed:** `==` and `!=` between two dictionaries whose values have different types is a mistake now, as it is for lists. It passed the check before, and the program could crash.

### 0.3.151

- **Fixed:** on phones from realme and OPPO, `switches_phone` gave a brightness that was far too low, because their system counts it differently for itself than for apps.

### 0.3.150

- **New:** an Android app with a Java part of its own can draw over other apps, such as its own status bar. `Phone.startOver` starts the program without a screen, and a `noira.Pane` is a window for it. It ran on a virtual phone with Android 17, and not on a real one yet.

### 0.3.149

- **Faster:** comparing two lists, dictionaries or records with `==` or `!=` no longer keeps every record of the program out of its lists, only the ones that can be inside of what is compared. A small program that goes through a list of 200,000 records and compares two lists of ints elsewhere takes 35 ms instead of 50. Noice doesn't get faster: six more of its records are inside their lists now, five of the six scenes measured take about as long as before, and one part of the sixth takes 4% longer.

### 0.3.148

- **Fixed:** `noira outline FOLDER` left out much of a program when one of its files wasn't there, such as a library that isn't downloaded yet, and nearly everything in files for an older Noira. It finds who uses a library that no program next to it has, too.
- **Changed:** `noira outline FOLDER` says which programs have mistakes or use files that aren't there, and how many files are the rules of games, which it doesn't read.

### 0.3.147

- **New:** `noira check main.na --speed` says which loops and records of a program don't get the fast treatment, and which line is the reason. Building a program takes as long as before.

### 0.3.145

- **New:** `switches_phone` in `app.txt` lets an Android app read the state of the battery, the network and the phone's switches, and change some of the switches. An app can also hide Android's bar at the top. It was tried on a virtual phone with Android 17. Noice 0.1.115 has the functions for it.

### 0.3.144

- **Fixed:** `read_line` and `read_input` could lose what comes after the first line, or give back something else. That happened when a program had used about a megabyte of memory or asked the system for something before it read, such as whether a file exists, and more than one line came at once. Versions 0.1.30 to 0.3.143 have this mistake.

### 0.3.143

- **New:** `noira outline` takes several folders, and counts the copies of a library in them as one. So it can say who uses a function of Noice in every other project.
- **Faster:** `noira outline FOLDER NAME` reads each library only once. In Noice, that takes 1.6 seconds instead of 11.
- **Faster:** Noira looks for each file of a library only once, so checking a program with Noice takes about 0.04 seconds less.

### 0.3.142

- **New:** `noira outline NAME` also says what else a change can reach through the lines that use something, takes a field or a choice such as `Task.done`, and says when other programs can call a function.
- **New:** `noira outline FOLDER NAME` looks at every program in a folder. For the whole repository of Noira, that takes about 0.4 seconds.

### 0.3.140

- **Faster:** on PC processors, two fields of a record with 64-bit numbers that lie next to each other, such as `x` and `y`, are read, worked out and written at once. This also works when the sums go through names such as `dx` and `dy` first, or when other lines use one of the two numbers. The results are the same to the last bit. Simulating planets takes 16% fewer processor cycles, and moving particles with 64-bit numbers 5% fewer. Particles with 32-bit numbers take as long as before.
- Sums with 64-bit numbers read a field or an item right from memory, as those with 32 bits already did.
- ARM processors and browsers still work out one 64-bit number at a time.

### 0.3.139

- **Faster recursion:** when a function calls itself and always passes on the same list or other value, that value now stays in one register. Before, every call saved it and read it back, and the processor had to wait for that. Building many small trees takes 98 ms instead of 114, and searching trees about 57 instead of 67. It works for up to two such values, and not for functions that call each other in turns.

### 0.3.138

- **Android:** the Java part of an app tells the program at once when an app comes, goes, changes or is paused, so a home screen can show it right away. Noice 0.1.114 has it in `window.changed_apps`.

### 0.3.137

- **Less memory and faster on Linux and Android:** a program begins with room for lists that get very long, so those hardly ever move, and memory from 4 MB on is in larger pages. When a long list does move, the system gets its old place back. Reading and writing a lot of JSON takes 38 and 0.6 ms instead of 44 and 1.0, and a program that reads nested lists needs 210 MB instead of 258.
- A program that needs between 4 and 8 MB may take up to 4 MB more than before, because larger pages are 2 MB each. Every program takes about 0.016 ms longer to start.

### 0.3.136

- **Less memory and faster:** a list can have its records inside also when a program makes a new record, fills it in with a function that adds to the same list, and then adds it too, as programs that build trees do. Working out a tree of sums and products takes 10.7 ms instead of 12.4 and needs 4 MB instead of 10.
- **Faster:** a function that ends early after dividing by a fixed number does so without saving registers first.

### 0.3.135

- **Fixed:** a program could crash or have wrong texts after a long text or list had grown where it was and was freed, since 0.3.109. Pieces of memory from 32 KB on have a gap of 576 bytes behind them, but one that had grown had none. When exactly 576 bytes of small pieces came behind it, they were freed with it.
- **Less memory:** long lists and texts now grow where they are when nothing comes behind them. Filling a list with 16 million small records needs 132 MB instead of 194 and takes 64 ms instead of 77.
- `--careful` works for programs with `uses`.

### 0.3.134

- **Faster:** loops that work out bytes from other bytes, such as blurring a picture, do 16 at once instead of 8 when no value on the way can be larger than 65535. Noira works that out by itself. A blur of a picture with 2048 by 2048 dots, 16 times, takes 22 ms instead of 37, with the same result.

### 0.3.133

- **New:** an Android app can get the icons of other apps without the shape that the phone cuts them into. In Noice, `whole_app_icon` does that. No phone has run it yet.

### 0.3.132

- **Fixed:** sorting a list of many records, or of many ints with 32 bits, could crash on Windows, since 0.3.94 for records and 0.3.114 for such ints. Sorting takes memory for itself twice. When the second part came from a new place, the first was given back as if it were there too, and that wrote outside of it. On other systems the same mistake was possible but far less likely.

### 0.3.131

- **New in programs:** `mask_of` and `mask_between` compare 64 letters of a text at once and give the answer as the bits of an int. `first_one`, `count_ones` and `eight_bytes` help to use it. Places outside the text count as 0, so nothing can go wrong at the end.
- A program that sums up 10 million lines of weather data takes 186 ms instead of 380 on one core when it is written with them. Existing programs are neither faster nor slower.

### 0.3.130

- Comparisons such as `9 < x` no longer load the 9 into a register first
- More functions can give back an early result before they touch the stack, because registers are shared by time there. A program that walks through nested lists takes 3% less time

### 0.3.129

- Two values can share a register when they are needed on different sides of an `if`. Programs with trees and texts take 5 to 9% less time. Building takes about 6% longer
- A function that gives back its result before it calls anything no longer saves registers for that
- Fixed: `%` and `/` by powers of 2 above 2147483648 were wrong in the compiler's own older kind of Noira. Programs weren't affected

### 0.3.128

- A field with an enum takes 4 bytes instead of 8. A program with 4 million events takes 124 MB instead of 206.
- `push(list, Thing(...))` writes the new record right into a list that has its records inside, instead of making one that is copied and freed. Together, the two make that program 16% faster and a parser 9%.

### 0.3.127

- A single letter goes behind a text without a call when there is room and nobody else has that text. Making 2 million words letter by letter takes 139 ms instead of 209.
- `unsigned_div` and `unsigned_rem` by an even constant take about half the steps.
- Fixed: `unsigned_div` by 2147483648 or a larger power of 2 stopped the compiler.

### 0.3.126

- An int32 that comes from another int32 field isn't checked for its size any more, because it always fits. That saves about 6% of the instructions in a cache of linked records.

### 0.3.125

- Large dictionaries grow where they are, as lists do, instead of moving to a new place. A cache with a million entries takes 82 MB, and 136 two versions ago.

### 0.3.124

- Dictionaries with int keys keep only the key for each entry, 8 bytes instead of 16. When many entries were removed, the others move together where they are, so that no second copy is needed. A cache with many additions and removals takes 120 MB instead of 136, and is about 7% faster.

### 0.3.123

- **Faster:** a list made with `filled(n, value)` is known to have `n` items until something changes its length, so an index that was checked for one such list needs no check for the others. This also works when the list has a name of its own in the function.
- Asking whether one bit is set, as in `bit_and(bits, shift_left(1, i)) != 0`, is one instruction on PC processors. Making sure that an int fits in 32 bits takes two instead of four, and `i += 1` in `while i < n` needs no check.
- A program that counts how to place 15 queens takes 3.35 seconds instead of 3.83.

### 0.3.122

- **Faster:** loops over `[number64]` such as `row[j] += much * from[j]` work with four numbers at once on PC and ARM processors, as those over `[number]` do with eight. The results are the same to the last bit. Multiplying two tables of 1500 by 1500 takes 1.02 seconds instead of 1.40.

### 0.3.121

- **Faster:** loops that go along `bytes` or an `[int32]` run for eight places at once on PC and ARM processors, when each round adds to a sum, counts something, or writes a row worked out from others. Programs don't change for it. Blurring a picture of 2048 by 2048 dots 16 times takes 37 ms instead of 95, and adding up 16 million small ints 8 times takes 77 instead of 131, most of which is making them.
- Every check stays. A loop only does this when it is certain in advance that all places are there and that nothing gets too large, and otherwise runs as before.

### 0.3.120

- `number64` is a number with 64 bits, for variables, fields, lists, dictionaries, constants and functions. Digits in the program fit both kinds: in `x * 0.5`, the 0.5 has as many bits as `x`. It prints the shortest digits that give the same number again, as Python does. `number64(what)` reads one from a text, and `get_number64` and `put_number64` work on `bytes`.
- On processors for x64, sums with 64 bits stay in the registers for numbers through loops, lists and records. Simulating planets for 5 million steps with 64 bits takes 237 ms, where the same program in C takes 261 with GCC and 184 with Clang.
- `noira fix` turns the types `double`, `f64` and `float64` of other languages into `number64`.

### 0.3.119

- Loops with `get_byte`, `get_int32`, `get_number` and those that write now look at their places once in front of the loop when both ends of it are certain to be in the block, as loops over lists and texts already did. A blur over 4 million bytes takes about 40% less time. A place outside the block still stops the program at the same line, with the same message.

### 0.3.118

- Large lists keep working in programs that run with a limit for addresses, such as the one that `ulimit -v` sets. In v0.3.117 they could stop with "out of memory" there.

### 0.3.117

- A list or text of more than 4 MB has memory of its own on Linux, macOS and Android, with room behind it that costs nothing until it's used. So it gets longer without being copied. On Linux and Android, it also asks for pages of 2 MB, which take less time to find than those of 4 KB. Pushing 16 million records takes 82 ms instead of 133, and a search through a graph with 4 million edges 645 instead of 881. Most programs with large lists need less memory too.

### 0.3.116

- `unsigned_shift_right`, `unsigned_div`, `unsigned_rem` and `unsigned_less` work with all 64 bits of an int, for hashes and random numbers. Programs had to write several lines for each of them, which was easy to get wrong. The one that makes and splits random words takes 231 ms with them instead of 333.

### 0.3.115

- `out += slice(word, a, b)` puts the part behind `out` without making a text of it first, also when a short function such as `letter(n)` gives the part back. A program that makes and splits random words takes 330 ms instead of 400, and one that writes JSON answers 238 instead of 285.

### 0.3.114

- Fields, and the items of lists and dictionaries, can be `int32`: `record Edge to:int32 cost:int32`. They take half the memory of an `int`. A program that builds a tree in one list and adds it up takes 93 ms instead of 126, and 62 MB instead of 100. Storing an int that needs more than 32 bits stops the program.

### 0.3.113

- `if not crossed[i]` that only adds to a few variables doesn't make the processor guess any more. Counting the primes in a sieve of 10 million takes 7 ms instead of 11.

### 0.3.112

- After `if a and b`, a program often has to guess which way it goes. When b can choose the value directly, only a needs a branch now. An item of a list that was already read isn't read again after choosing its place. Heap sort of 500,000 ints takes 48 ms instead of 65.

### 0.3.111

- **Fixed:** a home screen for Android came later when it showed widgets of other apps. Now the widgets wait until its first picture is there.
- **Fixed:** older widgets with empty room or a shadow around their background had almost square corners.
- Widgets are copied again, as before 0.3.100. Lending their pictures could freeze the virtual phone of Android, and it wasn't faster.

### 0.3.110

- **New:** `upright` in `app.txt` keeps an Android app upright when the phone is turned.

### 0.3.109

- Programs ask for less memory: small pieces are cut from larger ones that are free, and a list or text that was made last gives its memory back to all sizes. The larger test program takes 46 MB instead of 57, another one 27 MB instead of 48. Writing a report is 20% faster because there is less new memory to get.

### 0.3.108

- A value that is only worked out for a call goes right into the register where the call takes it. Programs get a bit shorter: the compiler itself is 8 KB smaller.

### 0.3.107

- What comes out of a subtraction or a division goes where its first value was, which saves two moves, and testing a few bits takes shorter instructions.

### 0.3.106

- Lines such as `out += name` that follow each other make room only once, and ints take fewer steps to write. Writing JSON is 10% faster.

### 0.3.105

- Steps such as `(n * a + b) % 2147483648` that follow each other are put together, so the second one no longer waits for the first. A program that moves money between random accounts takes 9.5 ms instead of 10.9.

### 0.3.104

- A loop over a row that adds up numbers in a loop inside, as when two tables are multiplied or a picture is blurred, works on 32 places at once. Each sum still adds the same numbers in the same order, so the results are the same to the last bit. Multiplying two tables of 160 by 160 five times takes 0.94 ms instead of 9.8.

### 0.3.103

- `split` at one letter finds all the places in 16 bytes at once, and `join` and short slices copy 16 bytes without a loop. A program that turns the words of many lines around takes 4.6 ms instead of 8.5.

### 0.3.102

- A push to one list made Noira read the length and the place of every other list of the same type again. For lists of ints, numbers and bools that a function makes for itself, it now knows that they can't be the same one. A search through a grid takes 7% less time.

### 0.3.101

- When a value is known to be small, as after `% 1000` or `bit_and`, `//` and `%` by a fixed number take one ordinary multiplication instead of a wide one.
- `if n % 2 == 0` asks for the bit and compares in one step.
- `n * 3 + 1` checks once whether it gets too large. When the product fits, so does the sum.

### 0.3.100

- **New:** the own Java part of an Android app can lend pictures in the memory of the graphics card to the program. Widgets of other apps use it from Android 12 on. The part inside Android has not run on a phone yet.

### 0.3.99

- **New:** the program of an Android app can talk to a Java part that the app brings itself. The part inside Android has not run on a phone yet.

### 0.3.98

- A record with lists took one piece of memory for itself and one for each list. Now its lists begin inside of it, and only their items are somewhere else. Reading JSON into records takes a quarter less time, and so does writing a report from them.
- A record that has only empty lists is freed right away. It doesn't wait behind others any more.

### 0.3.97

- **Fixed:** some widgets of other Android apps had almost square corners in a home screen with `shows_widgets`.

### 0.3.96

- An empty list took a small piece of memory for the items that it didn't have. Now it waits until the first one. Reading JSON into records takes a fifth less time.

### 0.3.95

- Inside a loop, an index that every way there has compared with the length isn't checked again, and a sum that can't get too large isn't either. A heap with a list in it needs a third less time.
- A function that takes a small record or gives a new one back hands over its fields, so mostly no memory is needed for it.
- `if way == 2` in a short loop over fixed numbers counts once when Noira decides whether to write all rounds out.
- A choice between two values that depends on two or three comparisons takes one step for each of them.

### 0.3.94

- Lists that are sorted can have their records inside now too. Grouping 100,000 sorted records takes 3.0 ms instead of 8.6. Sorting them takes 4.6 ms instead of 3.1, because the records themselves move.
- Fixes 0.3.92: a name that borrowed a small record showed another one after `reverse` on its list.

### 0.3.93

- **New:** `shows_widgets` in `app.txt` lets a home screen for Android show the widgets of other apps. The part inside Android has not run on a phone yet.

### 0.3.92

- A list can now hold small records itself, one after the other, instead of the address of each one. Noira does this by itself for a kind of record when it can prove that no name still borrows one after its list got longer. The rules and results stay the same.
- Going through 10,000 records and changing each takes 11.0 ms instead of 13.7. Pushing a record that is made right there needs no memory of its own. Lists that are sorted still have addresses.

### 0.3.91

- Loops over 16,384 or more records of a kind that the program sorts ask the processor for later ones ahead of time. Grouping 100,000 sorted records takes 8.6 ms instead of 12.5, and adding up a million takes half the time. A very small loop over a short list of such records can take 10 to 20% longer.
- Short loops are only written out up to 80 steps when they aren't inside another loop, which makes programs smaller.

### 0.3.90

- Loops such as `for corner in 0..4` are written out round by round when they are small. Nothing has to count then, and sums with the place in the loop are worked out beforehand.
- On PC processors, pushes in a row write up to four numbers at once when some of them are always the same, such as a color. Preparing 1,000 rectangles takes 4.4 µs instead of 7.4.

### 0.3.89

- In loops where Noira has checked all places beforehand, a byte or an item that is the same in every round is read once, in front of the loop. The edit distance of two texts takes 5% less time.

### 0.3.88

- Programs for Macs and for Linux and Android on ARM processors work on eight dots of a picture at a time, as those for x64 do since 0.2.28. On a MacBook Air with an M2, Noice draws pictures without the graphics card in half the time, letters in a fifth less, and most other things a little faster.
- The other shortcuts of the last versions work there too: choosing one of two values without a jump, searching texts 16 bytes at a time, and two numbers at once. Choices between random values are up to 3 times as fast.
- A sum and the check that it fits are one instruction there and not two, and masks such as 16711935 are part of theirs. `floor`, `round` and `abs` are one to three instructions and no function.

### 0.3.87

- **Better:** apps for Android 11 and newer hear of each movement of a finger at once. Before, Android kept it until the screen took its next picture, so some pictures came without it.

### 0.3.86

- **Fixed:** Android went on before an app had drawn anything on a new screen, so a home screen could be empty behind an app that shrinks. Now it waits for the first picture, for half a second at most. This needs a program that says when the picture is there, as Noice does from 0.1.98 on.

### 0.3.85

- A function such as `hit(balls, from: Vec, way: Vec)` that only reads `from` and `way` gets their numbers right away. Then a record that is made only for this call needs no memory. Drawing with rays takes 12% less time.
- The check for too many calls inside each other runs once where one function has several others put into it.

### 0.3.84

- Numbers such as 0.016, long ints, and values that a loop needs but doesn't change are read once in front of a loop when a register is free all the time it runs. Moving particles takes 18% less time. The compiler takes 3% longer for itself.

### 0.3.83

- A sum or a comparison with a field or an item reads it itself, which is one instruction less and needs no register. Game of Life takes 12% less time.
- In a loop, what is only done when two ints are the same comes after everything else. In a row such as `if op == 1`, `else if op == 2`, each wrong question costs less, and the small interpreter takes 14% less time.

### 0.3.82

- A variable that changes in a loop or an `if` stays in one register from beginning to end, so nothing moves where the ways come together. The compiler itself gets 4% smaller, and the small interpreter takes 15% less time.
- Two large lists of the same size no longer begin at addresses with the same last bits. Processors took one for the other, and a loop that reads from one and writes to the other could take 3 times as long, only in some runs.
- Two fields that change together are written one by one when one of the next lines reads them, because reading half of what was just written is slow.

### 0.3.81

- The hash of a key with less than 8 bytes says which text it is, because no two of them have the same. So a search doesn't read the key itself any more, which is mostly far away in memory. Counting words takes 15% less time.

### 0.3.80

- `n % 3 == 0` takes one multiplication, for every number that the program names.
- `if p.score % 3 != 0` with only `sums[p.age] += p.score` in it doesn't go one way or the other any more. When the processor can't guess the answer, that is up to 6 times faster. When the answer is always the same, it can take 1.8 times as long.

### 0.3.79

- `if i + 1 < length(list) and is_before(list[i + 1], list[i])` with `i += 1` in it asks everything at once and then chooses, so the processor has nothing to guess. An index that a loop only makes larger isn't checked again after `i < length(list)`. Finding shortest paths takes a third less time.

### 0.3.78

- On x64, `find`, `split` and `lines` look at 16 bytes at a time. `int(slice(line, 0, end)) else 0` doesn't copy the part any more. After `if size > 8` with a `return`, the compiler knows that `size` is at most 8, and leaves out checks of sums and shifts that this makes unneeded. Reading a table of numbers takes a third less time.

### 0.3.77

- **New:** `noira build --for mac --out Notes.app` makes an app with a name and an icon, which come from the same `app.txt` as those of Android apps.

### 0.3.76

- An `if` and `else` that put one of two values into the same item, with a condition that takes a few comparisons, don't branch any more when the index is certain to be in the list. A field or an item that a line has just written isn't read from memory again. Indexes such as `at - wide - 1` are checked in front of a loop instead of in every round. The Game of Life takes less than half the time.

### 0.3.75

- **Fixed:** the compiler stopped at `int(slice(line, a, b)) else 0`, since 0.3.71.

### 0.3.73

- `out += "a" + text(n)` writes its pieces straight behind `out` when there is room, and doesn't make a text for them first. The last text or list that was made can also get longer without moving. Writing JSON takes half the time.

### 0.3.72

- Sums next to an index that was just used, and variables that only go a few up or down at a time, don't need a check any more whether they still fit in an int, because they always do. Where the ways of an `if` come together only to go around the loop again, each way goes there directly. A small interpreter takes 20% less time.

### 0.3.71

- A part of a text that a program only looks at, such as `let word = slice(line, 0, end)` before `counts[word]`, `int(word)` or `word == "yes"`, stays where it is and isn't copied. Counting words takes half the time, and reading a table of numbers takes a quarter less.

### 0.3.70

- **Fixed:** an Android app ended when the colors of the phone changed, such as with a new wallpaper. Now it goes on.
- **New:** the owner of a phone can set what the locked screen says about it and what a person reads who opens a paused app. Noice has `owner_says` for it.

### 0.3.69

- A loop that reads what its last round wrote, such as `row[i + 1] = row[i] + 1` or `sums[0] += x`, no longer waits for memory. The distance between two texts takes half the time, 2.5 ms instead of 5.2, where g++ takes 2.8, clang 2.0 and Rust 2.0.

### 0.3.68

- A line such as `if a[i] != b[j]` with `cost += 1` below it adds 1 or 0, where it used to work out the sum and then choose. A smaller or larger value is chosen where it stays. The distance between two texts, written with a local for the value on the left, takes 21% less time.

### 0.3.67

- The lowest 32 bits of a product, as hashes use them, take one 32-bit multiplication. A hash over the bytes of a text takes 20% less time and is as fast as in C++ and Rust.
- A number times 2.0 is added to itself, which processors do faster and round the same. Drawing the Mandelbrot set takes 10% less time.

### 0.3.66

- **New:** `opens_notifications` and `locks_phone` in `app.txt` let an Android app open the notifications and lock the phone. So far, only a stand-in for a phone ran this.

### 0.3.65

- Sorting 128 or more records by a field, or texts, reads each of them once and sorts what it read next to the addresses. 100,000 records by an int take 3.5 ms instead of 15.8, where C++ takes 13.4 and Rust 5.1. 200,000 texts take 29 ms instead of 83. It needs 24 more bytes for each item while it sorts.

### 0.3.64

- **New:** `owner` in `app.txt` makes an Android app one that can be the owner of a phone, which pauses other apps and forbids some things. So far, only a stand-in for a phone ran this.
- **Fixed:** `noira --version` of 0.3.63 didn't say its number.

### 0.3.63

- **New:** `wallpaper` in `app.txt` shows the wallpaper of the phone behind an Android app, and `sets_wallpaper` lets the app change it. So far, only a stand-in for a phone ran this.

### 0.3.62

- An app for Android that opens another one without an animation says so in all the ways that Android has, because some phones ignore the first.

### 0.3.61

- The README links the release 0.3.59, which also has a file for Macs. Nothing in Noira changed.

### 0.3.60

- A home screen for Android can say where its icons are, so that the system can let an app shrink into its icon when the person swipes up. Noice has `icon_places` for it. So far it wasn't tried on a phone.

### 0.3.59

- **Better on Macs:** a program finds the libraries that macOS keeps beside that of C, such as `libobjc.A.dylib` and `libsqlite3.dylib`.

### 0.3.58

- **Neighbouring ints of a record are added two at once** on x64, in lines such as `b.x += b.vx` and `b.y += b.vy`, also with `-=`. Updating 10,000 records takes 26% less time. A sum that doesn't fit still stops the program at the same line with the same message.

### 0.3.57

- **Better on Macs:** a function of a library can take more than 8 numbers and 8 other values, as long as those after them are `number64`, `int`, `text` or `bytes`.
- **Better on Macs:** a library that several files ask for is loaded once.

### 0.3.56

- **New in programs:** a function of a library can take and give back `number64`, C's `double`. Noira's own numbers stay at 32 bits and are only made longer for the call.
- **New in programs:** a library can be a framework of macOS, such as `library "Metal.framework"`. Both are for windows on Macs, which Noice is getting.
- GitHub tests Noira on a Mac with an Apple chip and on Linux again after every change.

### 0.3.55

- An app for Android can choose how another app comes out of its icon: uncovered, growing, or without an animation. Noice has `start_app_from` for it.

### 0.3.54

- Apps for Android also have the program for Intel and AMD processors, so they start on a virtual phone on a PC. This makes an app about twice as large. So far, it was only tried without a real Android around it.

### 0.3.53

- The compiler builds from the released 0.0.32 again. The last two versions used `min` and `max` for ints in the compiler itself, which that one doesn't have.

### 0.3.52

- Loops such as `while i < size` with `i += 1` or `i += step` in them look once in front whether all places are in the list, as `for` loops do since 0.3.38. When that isn't certain, they look each time, and stop at the same place with the same message. Such loops take about 14% less time.

### 0.3.51

- In a loop such as `while j < 2000000`, `j += i` isn't looked at for being too large when neither `j` nor `i` can be large enough for that. The sieve takes another 7% less time. All other sums are checked as before.

### 0.3.50

- Loops over a list that came from a function of Noira, such as `filled`, `split` or `copy`, no longer look up in each round where its items are. A prime sieve takes 13% less time.

### 0.3.49

- **Several `push` lines below each other that add numbers, ints or bools to the same list** look for room once instead of once each, as `push(list, a, b, c)` always did. Filling the buffers of 1,000 rectangles with 26 values each takes half the time.

### 0.3.48

- An app for Android asks for the highest rate of the phone's screen, can hear when each picture of the screen begins, and can let another app grow out of its icon. The newest Noice uses all three.


### 0.3.47

- **Neighbouring numbers of a record are updated two at once** on x64, in lines such as `b.x += b.vx * time` and `b.y += b.vy * time`, when `x` and `y` are next to each other in the record and `vx` and `vy` are too. Updating 10,000 records takes 26% less time. The results are the same to the last bit, and records are shared as before.
- Lines that would get slower this way stay as they are, for example when one of the fields was just set alone.

### 0.3.46

- The test of 0.3.45 expects the right output. Nothing else changed.

### 0.3.45

- `while length(list) > 0` with only `pop(list)` below it empties the list in one step when its items need no freeing, such as numbers. It was already possible to write `clear(list)`, and both take the same time now.

### 0.3.44

- **Building programs that use a part of a large library is faster.** `noira build` and `noira run` leave out the functions of libraries that the program can't reach before they check anything. Building Noice's counter takes 0.75 seconds instead of 1.0, and 709 MB of memory instead of 945 MB.
- A mistake inside a library function that nothing calls no longer stops a build. `noira check` still looks at every function of every library, and all functions of the program itself are always checked.

### 0.3.43

- **Checking and building programs with a large library, such as Noice, is faster.** `noira check` on Noice's counter takes 0.62 seconds instead of 0.93, and building it takes 1.0 seconds instead of 1.3, with 945 MB of memory instead of 1285 MB. The compiler finds records, constants and lists of owners by hash, and shares lists that it used to copy. The programs it builds stay the same.

### 0.3.42

- **Small functions that call themselves** take up to a third less time, because they are put into themselves once or twice. How many calls can be inside each other stays the same.
- Loops over tables of ints with a product in the index, such as `b[k * size + j]`, take a fifth less time.
- `split` and `slice` on texts are about 10% faster.

### 0.3.41

- **New: `flush()`** sends everything that was printed to the file or program that gets it, right away. Since 0.3.37, lines for those can wait until there are 64 KB of them. Use it after a line that somebody should see at once, such as the progress of a long calculation. A function of your own with this name needs another one now.
- **To watch a program live** without changing it, for example in a log viewer, start it with `NOIRA_PRINT` set to `now` in its environment: `NOIRA_PRINT=now ./server | viewer`. Each line then goes out at once. In a terminal it always does.
- When a program stops with a mistake, everything it printed before still comes out first.

### 0.3.40

- `number(...)` and `is_number` read a text such as `886.905527` in 40% less time. The result is still the closest number.

### 0.3.39

- **Dictionaries whose keys are ints that count up,** such as ids or places in a grid, take a third to half of the time they took. Random ints take about as long as before.

### 0.3.38

- **Loops over a part of a list or a text take up to 40% less time,** such as `for x in 0..wide` with `cells[y * wide + x]` in it. When both ends of the loop are in the list, everything in between is too, so the program asks once in front of the loop instead of in each round. An index that isn't there still stops the program at the same place, with the same message.
- Loops read how long a list is, and where it starts, only once, also when the function made the list itself.

### 0.3.37

- **Printing many lines to a file or another program is much faster:** a million lines take 13 milliseconds instead of 218. `print` and `write` now collect up to 64 KB there before they ask the system to write. In a terminal, each line still comes at once.
- All of it is written before the program ends, also after a mistake, and before it prints with `print_error`, waits for input, sleeps, or starts another program. What waits is only lost when something else kills the program. Programs that use libraries still write each line at once, such as games.

### 0.3.36

- Programs with many small functions run a few percent faster, and the compiler itself builds 5% faster. A function that begins with something like `if n < 2` and `return n` does that before it puts anything on the stack.
- Trees of records are freed in about a quarter less time.

### 0.3.35

- **Searching texts is 2 to 4 times as fast**: `find`, `contains`, `replace`, `lines`, and `split` at spaces. They look at 8 bytes at once. `split` with something to split at takes about 15% less time.
- `int(word)` takes less than half the time, and `number(word)` about a quarter less for short numbers.
- Dictionaries take about 10% less time. A key that is there already is changed without a call.

### 0.3.34

- A line `files` in `app.txt` puts files into an app for Android, and names without a folder mean the app's own one there.

### 0.3.33

- Making a short text takes about a third less time, as in `f"Item {n}"`, on a Linux computer in the cloud. Ints are written 8 digits at a time, which takes the same time for 1 digit as for 8, and short words between them no longer need a call. Cutting out a short part with `slice` takes about 30% less. Texts and records also get and give back their memory in fewer steps.

### 0.3.32

- `a // b` and `a % b` divide only once when a program needs both and `b` isn't a fixed number. Loops that do little else, such as those that get the row and column of a place in a grid, take 40 to 50% less time.

### 0.3.31

- Apps for Android can play sound, through a fourth socket to the part in Java.

### 0.3.30

- The menu for copying in Android apps closes when the person types.

### 0.3.29

- **New:** `app.txt` next to a program gives its Android app a name, an icon, a version and an id, and can make it a home screen.
- Apps for Android can list the other apps, get their icons and open them, and can use the button for going back themselves.

### 0.3.28

- Keyboards on Android know the text around the cursor. Without that, some of them deleted nothing after the cursor was moved. The menu for copying shows "Cut" and "Copy" only when something is selected, and stays open after "Select all".

### 0.3.27

- Apps for Android can copy and paste text, and show the menu of Android for that. This makes them 4 KB larger.

### 0.3.26

- The Java part of Android apps is next to the other files of the compiler, so the tests of the compiler can copy it.

### 0.3.25

- Apps for Android can open the keyboard and get what is typed, also from input methods such as Telex. This makes them 8 KB larger.

### 0.3.24

- Apps for Android find the functions of C that have another name there, or that are in another library.

### 0.3.23

- **New: apps for Android.** `noira build notes.na --for android` makes `notes.apk`, which a phone can install. "Apps for Android" above says how. So far, they were only tried in an emulated ARM processor and with Android's tools for checking apps, and not on a phone.
- A program only asks a library for the functions that it calls, and doesn't ask for a library at all when it calls nothing in it. Until now, it asked for everything that a `library` line named.

### 0.3.22

- Fixed: a call of a C function with three or more numbers could hand over a wrong first number on x64, without any message. It happened when some of the numbers had to change places on their way to C.

### 0.3.21

- The build of a changed game in NoirEngine takes 15 to 20% less time and a third less memory. The compiler used to copy long lists of what a function changes, and it made the list of newer built-in functions again each time it looked for one.

### 0.3.20

- Fixed: `bootstrap.bat` can build Noira from its first compiler again. 0.3.19 used `//` in a place that this one reads.

### 0.3.19

- The build of a changed game in NoirEngine takes about a quarter less time. Functions that nothing in a tool's program can call are left out before they are read, and the compiler makes fewer copies of its own lists.
- In programs that a tool writes, long lists grow in larger steps, so they leave less memory behind.

### 0.3.18

- When nothing in a program makes a kind of record, the code that frees and copies it is left out. Programs with Noice are about 9 KB smaller.

### 0.3.17

- NoirEngine gets a changed game back in about 150 ms instead of 270, because reading a program takes less time and functions of an engine that a game never calls are left out.
- `max` and `min` of numbers are one instruction on x64, without a jump.
- Fixed: a loop of NoirEngine or Noice that carries 8 numbers at once from one round to the next lost half of them on x64 and ARM.

### 0.3.16

- Comparing a part of a text, as in `slice(line, 0, 4) == "name"`, no longer makes a new text for the part. The bytes are compared where they are.

### 0.3.15

- Programs for x64 are 6 to 8% smaller again, and a call takes one instruction less. The lines that stop a program after a mistake share what they have in common.

### 0.3.14

- **New: `uses(play_music)`** says whether something in the program can call this function, so that a library can leave out what a program doesn't need. "Libraries" above has an example. A program with its own function `uses` keeps it.

### 0.3.13

- Programs for x64 are about a fifth smaller, and those that jump a lot are faster: the compiler itself needs 15% less time. Jumps take 2 bytes where their goal is near, functions that nothing calls any more are left out, and the place of a mistake takes half as much room. ARM programs only get the last two, and programs for browsers none.

### 0.3.12

- A `number` becomes text about 3 times faster, with the same digits as before. Numbers from about 0.0000000001 to 9000000000000000 no longer need ints of any size for that.

### 0.3.11

- For tools that write programs, such as NoirEngine: `--runtime-functions --part` makes a DLL that a running program loads, and both can use the same records. NoirEngine needs it to change the rules of a game while somebody plays. This changes nothing for other programs, and [CONTRIBUTING.md](CONTRIBUTING.md) has the details.

### 0.3.10

- Programs that use a large library are checked and built much faster. A window with Noice takes 1.9 seconds instead of 8, and a game with a window 3.6 instead of 10.4. The compiler looked for the name of each function that a library calls in the whole library, and went through all calls again until nothing changed. What it builds is the same, byte for byte. Version 0.3.9 was the same, but `noira version` didn't know which one it was.

### 0.3.8

- For tools that write programs, such as NoirEngine: a program from `--runtime-functions` can now use libraries and open a window. This changes nothing for other programs, and [CONTRIBUTING.md](CONTRIBUTING.md) has the details.

### 0.3.7

- **Records take less memory.** A number in a record takes 4 bytes and a bool 1, where each took 8 before. The order of the fields in the program doesn't matter for that. In Noice, the record `Input` with its 50 fields went from 400 bytes to 184.
- Loops over many records with numbers or bools take 5 to 30% less time for it, and making such records about 20% less, on a Linux computer in the cloud. Programs whose records hold only ints, texts and lists stay as fast as they were.

### 0.3.6

- **Putting texts together takes less than half the time**, as in `f"{name} is {age}"` or `a + ", " + b`. The program works out how long the text gets, and writes it once in one place, where it made a new text for every `+` before.
- `text(n)` for an int writes up to 8 digits at once.
- A list or text isn't asked for its size again when the condition of a loop or `if` around it has already checked the place.

### 0.3.5

- **Loops over tables that are kept in one list run up to 9 times as fast**, on Windows and Linux. A loop could work on eight numbers at once for `list[j]`, and now also for `list[at + j]` and `list[row * width + j]`. Multiplying two tables of 300 by 300 numbers takes 2.6 milliseconds instead of 25, on a Linux computer in the cloud. The results are the same to the last bit.

### 0.3.4

- **Functions that call themselves or many others are up to 3 times as fast**, on Windows and Linux. How many calls are inside each other stays in a register of the processor now, where each call wrote it to memory before. `fib(35)` takes 33 milliseconds instead of 108, on a Linux computer in the cloud. Too many calls still stop the program as before.

### 0.3.3

- **Comparing a text with a short one that is written there takes half the time or less**, as in `if kind == "circle"`. For up to 16 bytes the program compares the bytes on the spot, 8 at a time, where it called a function before. Asking a text for three names in a row takes 1.9 nanoseconds instead of 4.3, on a Linux computer in the cloud.

### 0.3.2

- **The compiler builds itself in 0.86 seconds instead of 1.24**, on a Linux computer in the cloud. It finds functions and texts by a hash of their name now, where it went through all of them before. What it builds is the same to the last byte.

### 0.3.1

- **`sin` and `cos` take a third to a half of the time**, on Windows and Linux. With the loop around it, a sine takes 9.7 nanoseconds instead of 33 for numbers in no order, and 9.6 instead of 22.6 for numbers that go up step by step, on a Ryzen 7 5700X3D.
- The results are the same to the last bit. We compared both functions for all 4.3 billion numbers there are.

### 0.3.0

The big update for speed. It brings together everything since 0.2.22, and each part has its own entry below.

**What programs have to change**

- **An int that gets too large stops the program**, with the place and the two ints. Hashes and random numbers that relied on starting again at the other end use `wrapping_add`, `wrapping_sub` and `wrapping_mul` now.
- **`create_folder` and `delete_file` can go wrong**, like `write_file`. They need `try` or `else`, and `noira fix` puts `try` in front of them.
- Taking something out of a list while a loop goes through it is a mistake, unless the loop ends right after that.
- `number("1e99")` is a mistake, and no longer `inf`.

**What is faster**, on a Ryzen 7 5700X3D and compared with 0.2.22

- Drawing into `bytes` without a graphics card: 10,000 see-through pictures take 5.7 ms (39.1), 10,000 letters 1.9 ms (4.8), and 10,000 boxes 0.64 ms (2.9).
- The big drawing board of Noice takes 10.4 ms a frame (15.9), with a trial copy of Noice that uses the new functions.
- Sums with small records, such as vectors, are 6 to 14 times as fast as with 0.2.28 when the records are only used on the spot.

### 0.2.29

- **Small records that a function only uses on the spot need no memory any more.** Their fields stay in the processor's registers. This is for records with only ints, numbers, choices, and true and false, such as a vector that is made to add it to another one. It also works when a function gives such a record back, if that function is short.
- 10 million rounds with three such vectors each take 19 ms, and took 265. Moving a point along takes 13 ms (176), and making vectors one long takes 36 (231), on a Ryzen 7 5700X3D.
- A record still takes memory when it goes into a list or another record, when a longer function gets it, or when a field changes inside an `if` or a loop that the record was made outside of.

### 0.2.28

- **Loops that mix dots in `bytes` run for eight at once** on Windows and Linux, as a program does when it draws without a graphics card. This works for loops such as `for i in 0..count` that end in `put_int32(to, at + i * 4, ...)`, with `get_int32`, `get_byte`, `if`, sums, products and the bit functions. The results are the same to the last bit. A loop that doesn't fit runs one at a time as before.
- On a Ryzen 7 5700X3D, 10,000 see-through pictures of 32 x 32 dots take 5.7 ms (36.6 with 0.2.27), 10,000 letters of 8 x 12 take 1.9 ms (4.3), and 10,000 boxes of 20 x 12 take 0.65 ms (2.3).

### 0.2.27

- Programs need fewer checks for ints that get too large, because Noira now knows more values that always fit: a byte, 32 bits out of `bytes`, and what is left when one of those is subtracted. Programs still stop at the same places.
- Drawing see-through pictures into `bytes` takes 36.6 ms, for 10,000 of them with 32 x 32 dots. It took 43.4 with 0.2.26, and 39.1 with 0.2.22, which had no such checks.

### 0.2.26

- **A library of C can take a list of numbers**, as `corners: [number]`, and gets the numbers themselves without a copy. `slice(corners, a, b)` in such a call isn't copied either.
- `push(list, a, b, c)` puts several values into a list. With 8 numbers, it takes half as long as 8 lines with `push`.
- **New:** `push_all(list, other)` puts everything from another list to the end of one. It works for ints, numbers, texts, choices, and true and false.
- **New:** `put_numbers(block, at, list)`, `put_bytes(block, at, other)` and `fill_int32(block, at, count, n)` write many values into `bytes` at once. For 1.84 million numbers, `put_numbers` takes 0.3 ms.
- **New:** `noira.clear(list)` is the `clear` of Noira, for libraries that have a `clear` of their own. That goes for every built-in function.
- Comparing long `bytes`, texts and lists of ints or numbers takes a small part of the time: 8.3 MB went from 8.0 ms to 0.2.
- Small lists, records and texts are made and freed a little faster. The big drawing board of Noice takes 10.5 ms a frame with all of this, and took 15.9 with 0.2.22, on a Ryzen 7 5700X3D.
- `slice` of `bytes` crashed the program. Now it gives a part of them.

### 0.2.25

- **An int that gets too large stops the program.** Before, it quietly started again at the other end: `4294967296 * 4294967296` was 0. Now `+`, `-`, `*`, `//`, `-n` and `abs(n)` say which two ints didn't fit, and where. The largest int is 9223372036854775807.
- **New:** `wrapping_add(a, b)`, `wrapping_sub(a, b)` and `wrapping_mul(a, b)` start again at the other end, as hashes and random numbers need it. Functions for bits, such as `shift_left`, are as before.
- What that costs, on a cloud machine with Linux: nothing that could be measured for sorting, trees, matrices and long texts, 3% for a SHA-256, and a third for a loop that does little else than `3 * n + 1`. The compiler leaves out what can't get too large.

### 0.2.24

- **`create_folder` and `delete_file` can go wrong now**, like `write_file`. Before, they gave `false`, and most programs didn't look. `noira fix` puts `try` in front of them.
- A mistake with a file or program says why: it isn't there, it's a folder, or the system doesn't allow it.
- **Taking something out of a list while a loop goes through it** is a mistake, because the loop would skip the next item. `noira check` finds it where it can, and otherwise the program stops. It is fine when the loop ends right after that.
- `number("1e99")` is a mistake, and no longer `inf`. `is_number` gives `false` for it.
- `int(" 7\n")` and `number(" 1.5")` ignore spaces and new lines around the number.

### 0.2.23

- `noira check` accepts more programs that take something apart and put it together again. What a function makes, and what `take` took out of something, no longer counts as a part of where it came from.

### 0.2.22

- Linux on Intel and AMD processors is supported again. All tests run there too, and the next release has a file for it.

### 0.2.21

- **Fixed on Windows:** when a program had no console, as with some AI tools and build servers, everything was lost that the programs it started with `run` or `start` printed. They also couldn't read its input, and could wait for it forever.

### 0.2.20

- The random programs that test the compiler use dictionaries, `enum` with `match`, `for i, name in` and loops over `split` now. Each is compared with the same work on a list or an int.

### 0.2.19

- **`write(text)`** prints without a new line at the end.
- `print`, `print_error` and `write` take ints, numbers, `true` and `false`, and choices too: `print(5)`.
- `\r` works in texts, and an int can be written up to 9223372036854775807.
- The fields of a `record` and the choices of an `enum` can stand on indented lines below its name.
- After `use shapes`, `shapes.area()` works for a file of your own as well. Before, only libraries could be called like that.
- A `return` after a loop that never ends, or after an `if` that returns in every part, is no mistake any more. Neither is a second `try` on a line.
- `noira check` says the same mistake once and lists the other lines that have it.

### 0.2.18

- **Fixed:** a function could give back something that it had freed just before, as in `return head(list)` after a line that replaced that list. The program then used memory that was gone. `noira check` finds that now.
- Changing one thing that a function got no longer counts as a change to everything else it got. So code that goes through a tree and changes it is refused less often.

### 0.2.12

- **Dictionaries with texts as keys** are faster. Comparing two keys took most of the time, and it looks at 8 letters at once now. Counting 2.9 million words takes 212 ms instead of 294.

### 0.2.11

- **Faster `//` and `%`** where the compiler can tell that a value is never below 0, such as a letter, a length or a counter. Rounding down takes extra steps for values below 0, and it leaves them out there. A program that builds a text of 39 million bytes and goes through it takes 458 ms instead of 519.

### 0.2.10

- **Fixed:** a library can use its own `enum` as the key of a dictionary, such as `{Color: int}`. Before, `noira check` said that there is no type `Color`.

### 0.2.9

- `noira help` and the README said that Noira files can also end in `.noi` or `.noira`. Since 0.2.3 only `.na` works, and both say so now. Without a name, `noira` only looks for `main.na`.

### 0.2.8

- `noira guide` is about a sixth shorter, although it now has dictionaries too. Its example shows more of the language.

### 0.2.7

- **Loops over `split` and `lines`** make one text at a time instead of a list first. Counting 2.9 million words takes 200 ms instead of 335, and 27 MB instead of 166.

### 0.2.6

- **Dictionaries** find a value by its key: `let ages = {"An": 31}`, `ages["An"]`, `get(ages, "Zoe", 0)`, `for name, age in ages`.
- **`for i, name in names`** goes through a list with the place of each item.
- `noira check` knows what Python, Rust, Go and JavaScript write for dictionaries, and shows the same line in Noira.

### 0.2.5

- **`const`** gives a value a name that the whole program can use: `const width = 80`.
- **`f"{name} is {age}"`** is a text with values in it.

### 0.2.4

- **`enum` and `match`** are new. A `match` that forgets a choice is a mistake, and the message names the choice.
- **Mistakes have a kind**, so a program can tell a missing file from one that it may not read: `problem.kind == Mistake.missing`.

### 0.2.3

- **There is one kind of program now, and its files need no first line any more.** Every program gives memory back. Files that begin with `noira 1` or `noira 2` aren't read, and `noira fix` brings them up to date.
- **`7 / 2` is 3.5, and `7 // 2` is 3.** `//` and `%` round down, also below 0, as they do in Python. Before, `/` between two ints gave an int, and both rounded towards 0. When an int is needed, the message says to write `//`.
- **`==` compares what is in two records**, as it already did for lists. Before, two records were only equal when they were the same one. It works for bytes too.
- `all`, `component`, `on`, `spawn`, `test`, `wait` and `within` can be names. `const` and `enum` can't any more, because the next versions use them.
- Only files whose names end in `.na` are read. `.noi` and `.noira` worked before too.
- `noira fix` can also bring a library up to date when you name its file.

### 0.2.1

- Noira's tests now include random programs that aren't games. Every function in them is there twice: once as anybody would write it, and once so that the compiler can't make it faster. Both have to give the same results. In 1,620 of these programs, with about 39,000 functions, Noira made no mistake. `tests/ordinary.na` says how to try others.

### 0.2.0

- **Noira is a language for any kind of program now, and everything for games is in [NoirEngine](https://github.com/kynthesis/NoirEngine).** `noira` no longer checks, runs or builds games. It says so when it gets one, and that `noir run --scene FOLDER` plays it. The rules of a game stay as they are.
- `noira check --speed`, `noira components`, and `--engine` and `--scenes` of `noira build` are gone. NoirEngine does all of that itself.
- The compiler is a third smaller: 1.6 MB instead of 2.4.
- A file for a newer Noira, such as one that begins with `noira 3`, now gets a message that says so.

### 0.1.82

- A loop that only counts how often a letter is in a text looks at eight letters at once, such as `for i in 0..length(a)` with `if a[i] == 10` and `n += 1` in it. Counting the lines of a file with 115 MB takes 15 milliseconds on a Ryzen 7 5700X3D, and took 73.

### 0.1.81

- An `if` that only picks between a few ints takes no jump any more on Intel and AMD processors, such as `if b > a` with `out = b` in it. The processor can't guess wrong there, which costs the most when it's a matter of chance.
- After `if n % 2 == 0`, `n / 2` is a single shift there, and `n * 3`, `n * 5` and `n * 9` take one step instead of three.
- With both, a program that divides a lot takes 282 milliseconds on a Ryzen 7 5700X3D, and took 564. Sorting three million ints takes 94, and took 103.

### 0.1.80

- Noira's own tests run side by side in groups, and leave a quarter of the processor free. On a Ryzen 7 5700X3D they take 37 seconds, and took 179.

### 0.1.79

- `noira run` and `noira test` always delete what they built for a program, also when there is a folder `build` next to the file.
- When `noira check` finds mistakes that can be put right by themselves, it also names `noi fix`, for those who have Noi.

### 0.1.78

- Loops that only work with lists of numbers run for eight at once, such as `for i in 0..length(a)` with `a[i] += by * b[i]` in it. Multiplying two matrices of 700 by 700 took 348 milliseconds on a Ryzen 7 5700X3D, and takes 49 now. The results are the same to the last bit. It works for `+`, `-`, `*`, `/`, `sqrt` and `let` in the loop, when every list there is used at the place of the loop.

### 0.1.77

- **A program can use a library that only one system has.** Put each call under `if platform() == "windows"`, and the program still builds for Linux, without the call and without the library. Before, building stopped with "this library has no name for linux", even if nothing used the library there. If a call is left that can run on a system without the library, the message names its line.

### 0.1.76

- Linux is paused too, so only Windows on Intel and AMD processors is supported for now. `--for linux` still builds programs, but new releases have no file for Linux.

### 0.1.75

- **New in programs:** `bit_xor(a, b)` gives the bits that are in only one of two ints. `rotate_right(n, by)` turns the lowest 32 bits of an int, as hashes and random numbers need it.
- Work with ints of 32 bits takes less time. The program that makes a SHA-256 of 22 MB went from 282 to 211 milliseconds on a Ryzen 7 5700X3D without a change to it, and takes 165 with the two new functions. The compiler sees that `bit_or(a, b) - bit_and(a, b)` is `bit_xor`, and that `bit_and(n, 4294967295)` only has to cut something off when `n` can be larger.

### 0.1.74

- Macs, ARM processors and Android are paused, so that work goes to Windows and Linux on Intel and AMD processors first. `--for mac` and `--for linux-arm` still build programs, but nothing is tested there for now, and new releases have no files for them.

### 0.1.73

- **Changed in programs:** when something can't be used any more because a function may have freed it, `noira check` names the line in that function which does it. When one such line causes several mistakes, it reports the first and lists the lines of the others.

### 0.1.72

- **New:** `noira outline` shows the files of a program, what is in one, and who uses a function or record.
- **Changed in programs:** `noira run` and `noira test` no longer leave a folder `build` behind. Their programs go into a folder of Noira's own and are deleted at the end. When there is a `build` next to the file, it's used as before, so libraries for Windows in it are still found.
- **Changed in programs:** a line such as `print "a"` says that a call needs brackets.

### 0.1.71

- **Changed:** Noira no longer builds for Macs with an Intel processor, and new releases have no file for them. Apple stopped selling those in 2023. `--for mac` still builds for Macs with an Apple chip, and `--for mac-intel` says that it's gone. The releases up to 0.1.53 stay where they are.

### 0.1.70

- **New in programs:** with `noira 2`, a function can give back something that it found in what it got, such as `return board.tasks[i]`. Before, only a `copy` was allowed there, and changing that didn't change the one in the list.
- **New in programs:** with `noira 2`, a name still works after `push(list, task)` and `board.best = task`.
- **New in programs:** the block after `else` can end with a function of your own that always ends with `exit`.
- **Changed:** `noira check` says what `copy` does where it suggests one, and to whom something belongs that can't be used any more.
- **Fixed in programs:** `fail problem` keeps the line where the mistake started. `let task = tasks[int(word)] else none` was refused with `noira 2`.

### 0.1.69

- `sort` is about four times as fast for long lists of ints: three million of them took 457 milliseconds on a Ryzen 7 5700X3D, and take 110 now. Lists of numbers are faster too. Lists with fewer than 128 items are sorted as before, and so are texts and records.
- **Fixed in programs with `noira 1`:** every `sort` of more than 8 items kept a little memory until the program ended. A program that sorted a thousand ints 100,000 times grew to 767 MB, and now stays at 4.

### 0.1.68

- Dividing by a number that the program names, such as `n / 10` or `n % 7`, takes about a third of the time it took on Intel, AMD and ARM processors, and `n % 2 == 0` no division at all. A program that divides a lot took 22% less time, and one that turns five million ints into text 10% less.

### 0.1.67

- **New for programs in Rust and the like:** `noira build walls.na --library --out walls.s` writes assembly text for functions with `export fn`. A Rust program can have their code inside of it, so it needs no library file. "Functions for other programs" above says how.
- Copying more than 128 bytes takes about a quarter less time than in 0.1.65, such as when `filled` makes a long list.

### 0.1.66

- **Changed in programs:** in `noira 2`, a line that can go wrong needs `try` or `else`. That goes for `read_file`, `write_file`, `write_bytes`, `rename_file`, `list_folder`, `run`, and `int` and `number` of a text. `noira fix main.na` adds what is missing, and the program then does the same as before.
- **New in programs:** `or mistake`, `try`, `else` at the end of a line and `fail`, to handle what went wrong.
- **New:** `noira fix` brings a program for an older Noira up to date.
- **Fixed in programs:** with `noira 2`, a program could use memory that was freed after `break` or `continue`, when a name from outside of the loop borrowed something from inside it. `noira check` finds that now.

### 0.1.65

- **Changed in libraries with `export fn`:** calls take less time. On a Ryzen 7 5700X3D, an empty one went from 149 to 90 nanoseconds, one that makes two lists of 64 ints from 557 to 185, and handing over 1.9 MB to read from 266 to 48 microseconds. `bytes` that a function only reads aren't written back. All others are, so their memory has to allow that. "Functions for other programs" above says how to hand over memory that nobody may write to.
- Copying texts and lists no longer uses the slow `rep movsb` on Intel and AMD processors, which helps most with short ones.

### 0.1.64

- **Changed in programs:** in `noira 2`, a line that is never reached is a mistake. So is a call that changes nothing when nothing uses what it gives back, such as `area(3, 4)` on a line of its own. In `noira 1` both are warnings, so old programs still build.
- **New in programs:** `noira check` and `noira build` warn about a `let` that nothing reads, and about a function that nothing calls. A name that begins with `_` gets no warning.
- **New in programs:** `noira check` warns when two variables stand in each other's places, as in `area(height, width)` for `fn area(width: int, height: int)`.
- **New in programs:** `let _ = f()` throws a value away. It can be written as often as needed.

### 0.1.63

- Reading and writing `bytes` is about as fast as with a list. `get_byte`, `get_int32`, `get_number` and the `put_` functions took 4.1 to 4.5 nanoseconds each, and now take 0.65 to 1.0 on a Ryzen 7 5700X3D. They still stop the program when the place isn't inside.

### 0.1.62

- **New in programs:** a line that looks like Python, Rust, Go, C or JavaScript gets the right line as its answer. For `l.append(4)` that is: in Noira this line is `push(l, 4)`.

### 0.1.61

- **New:** `noira guide` prints the whole language on one page, for programs. It's written for AI models, and always fits the version that prints it.
- **New:** `\t` in a text is a tab.

### 0.1.58

- **New in programs:** `read_line` and `read_input`, for what somebody types or another program sends.
- **Fixed:** two `noira run` that start at the same moment in the same folder no longer get in each other's way.

### 0.1.57

- **Fixed:** a library that uses another library can be checked and tested alone, as in `noira test libraries/physics.na`.
- **Fixed:** `noira run` and `noira test` take negative exit codes for what they are.
- **Fixed:** `noira test` works on Macs with an Intel processor.
- **Changed:** a test that calls `exit(0)` fails, and `noira test` ends with 3 when it finds no tests.

### 0.1.56

- **New in programs:** `==` and `!=` compare two lists by what is in them. `expect` says where long ones differ.

### 0.1.55

- **New in programs:** `noira test` runs functions such as `fn test_add()`, and `expect(add(1, 2) == 3)` in them says what it got instead. "Tests" above has an example.
- **New in programs:** `noira run hello.na a b` builds a program and runs it with the words `a` and `b`.
- **Changed:** words that `noira` doesn't know now give a short list of its commands. `noira help` has all of it.

### 0.1.54

- **Changed in programs:** `noira check` and `noira build` list every mistake at once, as they already did for games. When one function can't be read, the others are still checked. After 30 mistakes, the rest are only counted, in games too.
- **Changed:** a file without `fn main()` or `export fn` that has a `record` or a `library` is checked as a program. Before, it was taken for a game, and nearly every line of it was wrong.

### 0.1.53

- **New in programs:** `library` works on Linux and Macs too, with the name of the file on each system: `library "SDL3.dll", "libSDL3.so.0", "libSDL3.dylib"`. "Libraries in C" above says more.

### 0.1.52

- **New in programs:** `rename_file`, `list_folder`, `is_folder`, and `platform`, which says for which system the program was built. "Files" above has examples.

### 0.1.51

- **For tools that write programs:** `noira shared FOLDER` writes the files of the compiler that such a tool can use into a new folder, and `noira build LIST --runtime-functions --out FILE` builds what the tool wrote. That program can read and write memory without a check, so only use it for text that a tool of yours made. It can't use libraries. NoirEngine will need both when the part for games moves there.
- Nothing changes for games and programs. The compiler makes the same bytes from them as 0.1.50.

### 0.1.50

- **New in games:** `int` works in functions that say their types, and means the same as in programs. One library with `fn middle(items: [int]) -> int` now gives the same results in both. `length(list)`, `int(x)` and `number(x)` are new in games too.
- **Changed in games:** in functions that say their types, `length`, `count`, `frame()`, `whole` fields and numbers without a dot are ints, so `/` between two of them drops the part after the dot. `noira check` reports a mistake where such a result is used as a number. Functions without types stay as they were.

### 0.1.49

- **New in programs:** `sort(jobs, by=name)` puts records in the order of a field, `reverse` turns a list around, and `without_accents` gives `Hue` for `Huệ`.

### 0.1.48

- **Changed in programs with `noira 2`:** adding to a text again and again with `+=` no longer copies all of it each time. Making a text of 400,000 letters one by one took 1.7 seconds, and now 2 milliseconds.

### 0.1.47

- **Fixed:** programs for Windows can use the functions for text and lists that are new in 0.1.46. Before, they didn't build.

### 0.1.46

- **New in programs:** `split`, `lines`, `trim`, `replace`, `starts_with`, `ends_with`, `lower` and `upper` for text, `insert`, `remove`, `clear` and `sort` for lists, and `find` and `contains` for both. "Lists and text" above has an example of each. If your program has a function with one of these names, that one is used.
- **New in programs:** `int("12")` and `number("1.5")` read a text. `is_int` and `is_number` say whether they can.

### 0.1.45

- Comparing two texts takes a fifth of the time it took, and less for long ones.

### 0.1.44

- **New in programs:** `export fn`. Programs in other languages can call these functions, in a library that `noira build --library` makes from any file with at least one of them. "Functions for other programs" above says how.

### 0.1.43

- **Fixed:** the example Swarm ended a lost game one frame too early. It now ends in the same frame as the one in NoirEngine.

### 0.1.42

- **Changed in games:** a library can't see the things in the scene any more, and its names can be the same as theirs. Before, a library with `fn turn(guard)` didn't work in a game with a `guard` in its scene. Things from the scene have to come in as parameters now.

### 0.1.41

- **New in programs:** the math that games have, such as `abs`, `min`, `sqrt` and `sin`, with the same results to the last bit. If your program has a function with one of these names, that one is used.
- **New in programs:** `filled(count, value)` makes a list with that many of one value, such as `filled(width * height, -1.0)`. It takes ints, numbers, `true` or `false`, and text.

### 0.1.37

- For games, a loop over what is near can add a plain number to a `whole` field about as fast as another `whole` one.

### 0.1.36

- **New in games:** a game and its libraries can begin with `noira 2` too. That changes nothing in a game, but one library can now be for games and programs. `take` and `copy` do nothing there, because lists never change in a game. `for take`, and `take` in front of a field or an item, are only for programs.
- **New in games:** functions can say their types, such as `fn half(x: number) -> number`. Programs need those, so a library for both has them. In a game you can still leave them out.

### 0.1.35

- **New in games:** `use`. A game can have several files, and use libraries from the folder `libraries`. Only the first file can have events.
- `noira run` also watches the files that a game uses.
- **For engines:** when a game has more than one file, `noira components` and what a library says about itself have a line such as `file libraries/patrol.na` for each. Watch those for changes.

### 0.1.32

- **New in programs:** a program with `noira 1` can use libraries with `noira 2`, so one library is enough for both.

### 0.1.31

- For games, a loop over what is near that changes a `whole` field is as fast as with a number.

### 0.1.30

- **New in programs:** a program that begins with `noira 2` gives memory back while it runs, so it can stay open for hours. "Memory with `noira 2`" above describes `take` and `copy`. Programs with `noira 1` and games work as before.

### 0.1.29

- **New in programs:** libraries. `use physics` finds `libraries/physics.na` or `libraries/physics/physics.na` too, and then you write `physics.load()`. Two libraries can have functions with the same name.
- **Changed in programs:** `embed` looks next to the file that says it. For files in one folder, that is the same as before.

### 0.1.26

- **New:** `noira check --speed` says how each loop over things in a game runs: for eight things at a time, with a grid or one at a time. It names the lines that keep a loop slow.
- **Changed:** a loop that uses a yes or no value from outside of it, such as `if edge`, can run for eight things at a time too.

### 0.1.24

- **Changed in programs:** `start` gives 0 when it can't start the program or can't write its output file. Before, that stopped your program. The number of a started program is 1 or more. `finished(0)` and the like stop with a message, and so does `run` when it can't run something.
- **New in programs:** `start_alone("game.exe", [], "")` starts a program that goes on when yours ends, and is true when that worked. You can't ask how it is doing, and what it prints goes nowhere.
- **Fixed:** a program built with `--window` opened a console window for each console program that it started.

### 0.1.23

- **New in programs:** `library "SDL3.dll"` lets a program call the functions of a `.dll` file. It only works on Windows so far. `noira build` says so for other systems.
- **New in programs:** `bytes(size)`, and `get_` and `put_` functions for what is in it. They work on every system. A function of your own with one of these names needs another one.
- **New:** `noira build --window` is for a program that opens windows itself, so Windows doesn't open a console next to it.

### 0.1.22

- **New in programs:** `create_folder("saves/old")` makes a folder and the ones around it, and is true when the folder is there afterwards. `delete_file("old.txt")` is true when it deleted the file. It doesn't delete folders.
- **New in programs:** `environment("PATH")` is the text of an environment variable, or `""` when there is none.
- All three do nothing in a program for browsers. A program that has a function with one of these names has to rename it.

### 0.1.21

- Loops over many things can work on eight at once when they use `whole` fields too. On our test machine, a rule that reads one field and counts another down for 10,000 enemies takes 0.009 ms a frame, and with 0.1.19 it took 0.049. Results stay the same.

### 0.1.20

- **Fixed:** the rules in a library for the web could go wrong, such as skip things or say that a thing has no `Counter`, depending on what else was in the memory of the page. It happened when the rules looked through things while the memory after a list held something else than zeros and ones. Every version since 0.0.89 has this mistake. Windows, Linux, macOS and phones don't.

### 0.1.19

- **Changed:** a `whole` field is a real whole number from -2,147,483,648 to 2,147,483,647. It counts exactly, so 20,000,000 + 1 is 20,000,001, and it can go below 0. `+`, `-` and `*` stop at the two limits. Before, a `whole` field stopped the game below 0 and above 16,777,216. Use `max(coins, 0)` if yours must not go below 0.
- **Changed:** names, parameters, results and lists that only get whole numbers are whole too. `coins / 2` is always a number, so `coins /= 2` works for 8 and stops the game for 7, with a message about `floor` and `round`.
- **Changed:** `coins = 0.5` is a mistake that `noira check` finds, and `coins % 0` stops the game.
- **Changed:** in a library, the column of such a field has the type `int`, with 32-bit whole numbers in it. An engine has to know that type.

### 0.1.12

- **New:** `distance(a, b)` is how far apart two things are, and `atan2(y, x)` is the angle of a direction, from `-pi` to `pi`.
- **New:** `clamp(x, low, high)` keeps a number between two others. `lerp(a, b, t)` is the number between `a` and `b`, with `a` at 0 and `b` at 1. `round(x)` is the nearest whole number, and 2.5 becomes 3.
- **New:** `pi`, and `dt` for the 1/60 of a second that a frame takes: `bird.y += bird.vy * dt`. A name you make with `let` or `fn` still wins over all of these.

### 0.1.11

- **New:** `noira components main.na` prints the components that a game declares, with the type and starting value of each field. An engine has to know them before it can load the game's scene.

### 0.1.7

- Android can load what `noira build --library` makes for `linux-arm` and `linux`. Its loader wants more headers in the file than Linux does, and they were missing.

### 0.1.6

- **New:** `for alien in all Alien touching shot` visits every alien whose box touches the shot's. With 1,000 shots and 10,000 enemies it takes 0.2 ms a frame, and comparing the boxes in a rule takes about 5 ms.
- **Changed:** `overlap(a, b)` uses the engine's `Collider` when a thing has one, and its `Sprite` otherwise. It used to look only at the `Sprite`.

### 0.1.4

- **New:** `let rocket = spawn` gives a name to what `spawn` makes, so the lines below can use it: `rocket.target = player`.
- **New:** a game can have a function with the name of a built-in one, such as `sign`, and then its own is used. This was a mistake before. It means that new built-in functions won't break your game.

### 0.1.0

- **Changed:** Noira no longer needs Rust. The compiler written in Noira is the only one now, and it builds itself. It has every command of the old one and finds the same mistakes, and games give the same hashes. One difference is that a line can have at most 1,000 operators.
- **Changed:** `noira build` makes a program in about a tenth of a second for the examples, because it no longer starts Cargo. The program is in `build`, and there is no Rust project next to it.
- **Changed:** `cargo install noira` stays at version 0.0.
- **Gone:** the Rust library `noira`, with `Host` and `compile_module`. An engine uses `noira build --library` instead.
- **New:** `noira version` prints the version, and the text about a library starts with it, such as `noira 0.1.0`.

### 0.0.106

- **Fixed:** in games built without Rust, a loop over `near` things could miss one that moved during the loop. It only happened to things that got new components in an engine or in a change to a running game.

### 0.0.105

- **Fixed:** a library tells its engine about every change to a `Move`, with its line and column. NoirEngine only takes some names for actions, and had no way to refuse the others.

### 0.0.102

- Rules that follow other things, such as in `examples/follow`, are about 14% faster on ARM processors with Linux, in games built without Rust.

### 0.0.100

- **New:** the compiler in `compiler/` also builds programs, games and libraries for Macs with an Intel processor, with `--for mac-intel`, and runs there without Rust.

### 0.0.99

- **New:** `noira build --library --scenes FILE` tells the checker what the things in a game's levels and prefabs have, so that rules can use it. `FILE` has them all, written as one scene.
- **Fixed:** counters in a library lost their last digits above 16,777,216. They now count as exactly as in NoirEngine.

### 0.0.96

- **Fixed:** in a game built with Rust, `near` could find nothing for the rest of a frame. That took a search with a distance like `0 / 0`, while everything it looks for was in one place. This came in with 0.0.21. `noira run` and games from the compiler in `compiler/` were always right.

### 0.0.95

- **New:** `noira build --library --engine FILE` lets the rules in a library use components that only the engine has, such as `Body` in NoirEngine. `FILE` declares them as a game does. The engine gets every change to them with its line and column, and can refuse a value.

### 0.0.94

- **New:** `noira build --library` also makes libraries for `mac`, as a `.dylib`. So it works for every system that Noira builds for.

### 0.0.93

- Games built for `web` work on eight things at once too. The whole game in our benchmarks takes 0.78 ms a frame in Node on our test machine. With 0.0.92 it took 1.75 ms, and built with Rust it takes 1.21 ms. This needs a browser from the spring of 2023 or later.

### 0.0.91

- **Fixed:** 0.0.90 couldn't build anything for `web` without Rust.

### 0.0.90

- Loops that only count nearby things check eight at a time on ARM processors too, in games built without Rust. With this and the two versions for ARM before it, the whole game in our benchmarks takes 0.67 ms a frame on GitHub's ARM machine with Linux and 0.43 ms on its Mac. With 0.0.85 it took 1.27 and 1.78 ms, and built with Rust it takes 0.90 and 0.70 ms. Those machines are shared, so the numbers are rough.

### 0.0.89

- **New:** `noira build --library` also makes libraries for `linux-arm`, which Android phones use, and for `web`. The rules in a page share the memory of their engine.

### 0.0.88

- **New:** `noira build --library`, in the compiler in `compiler/`, turns a game's rules into a library for an engine, such as a `.dll` or `.so`. The engine keeps all things and calls the rules for each event, and the library never talks to the system. It works for `windows` and `linux` on x64. Engine components that Noira doesn't know, such as `Body`, can be used since 0.0.95. No engine uses this yet.

### 0.0.87

- **New:** the compiler in `compiler/` also builds programs and games for Macs with an Apple processor, with `--for mac`, and runs there without Rust. They give the same results. macOS may refuse to open a downloaded one, because no registered developer signed it.
- Loops over many things work on eight at a time on ARM processors too, on Linux and Macs.

### 0.0.86

- Games built for ARM processors without Rust search for nearby things eight at a time.

### 0.0.85

- **Fixed:** a game built with Rust could miss nearby things, or stop with an error from Rust, when one loop had two `near` loops in it. This came in with 0.0.38. `noira run` and games from the compiler in `compiler/` were always right.

### 0.0.82

- **New:** the compiler in `compiler/` also builds programs and games as WebAssembly, with `--for web`. They give the same results, and the compiler runs that way too. Nothing works on eight things at once there yet, so large games are slower. There are no other programs to start there, and calls inside each other may run out of room before there are 10,000.

### 0.0.79

- **Changed:** games built with the compiler in `compiler/` are much faster than before 0.0.61, in most of our benchmarks about as fast as when Rust builds them. This needs an x64 processor with AVX2.
- **Changed:** that compiler refuses a line with more than 1,000 operators, and says where it is. Before, such a line could stop the compiler with a message about its own code.

### 0.0.78

- **New:** the compiler in `compiler/` also builds programs for Linux on ARM processors with 64 bits, with `--for linux-arm`, and runs there. They give the same results. Loops and searches don't work on eight things at once there yet, so large games are slower than they could be.

### 0.0.65

- **Changed:** a game can be played several times at once with the compiler in `compiler/`, also from the same folder.

### 0.0.64

- **New:** the compiler in `compiler/` has `help`, and like the one in Rust it takes `main.na` when `check` and `build` get no file. `build` without `--out` puts the program into `build` next to the file. A game is named after its folder, and a program after its file.
- **Changed:** `run` in that compiler no longer starts files with `fn main()`, which aren't games.

### 0.0.58

- **New in programs:** `own_path()` is the full path of the program that is running.

### 0.0.56

- **New in programs:** `start(program, args, folder, output)` starts another program and goes on, and gives its number back. `""` as the folder means the current one, and `""` as the output lets both print to the same place. `finished` says whether it has ended, `exit_code` waits for that, and `kill` ends it. It also ends when the program that started it does, except in programs built with Rust.
- **New in programs:** `changed_at(path)` is a number that changes when a file does, or -1 without one. `can_read(path)` says whether `read_file` would work right now.
- **New in programs:** `clock()` and `sleep(time)`, in microseconds.
- **Changed:** programs can't have functions with these names anymore.

### 0.0.48

- **New:** the compiler in `compiler/` also builds programs for Linux on x64, and runs there. `build FILE --out PROGRAM --for linux` works on both systems, and so does `--for windows`. Without `--for`, a program is for the system it is built on.

### 0.0.35

- **Changed:** all syntax errors in a game are reported at once. Programs still stop at the first one.

### 0.0.34

- **New:** `--hashes` prints a hash after every frame.
- **Changed:** without it, `--frames` and `--replay` print only the last hash, and then the texts.

### 0.0.31

- **New:** programs, with everything in the table above. `noira build` and `noira check` take them, and `--out FILE` says where the built program goes.
- **New:** a compiler written in Noira, in `compiler/`. It has two commands: `check FILE`, and `build FILE --out PROGRAM` for Windows on x64, without Rust. Both also take games, with the scene next to them. Such a game plays exactly like one that Rust builds, but much slower, and it reads replays a little differently: only ordinary spaces separate words, and the message for a file that can't be opened is another one. It finds the same mistakes as the Rust compiler. It also builds itself, and gets the same bytes each time.
- **New:** `bootstrap.bat` builds that compiler with an earlier one, and `bootstrap.bat verify` checks that Rust leads to the same bytes.
- **Changed:** a file with `fn main()` is no longer read as a game.
- **Used by the compiler:** most of what is new. This is allowed only now, because the Rust compiler still builds it. From here on, `stage0` names the version that has to understand the compiler's source.

### 0.0.24

- **Changed:** games in NoirEngine count exactly past 16,777,216.

### 0.0.23

- **New:** a Noira file can end in `.na`, `.noi` or `.noira`.

### 0.0.21

- **Changed:** compiled games find what is nearby faster.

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

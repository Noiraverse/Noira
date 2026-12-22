# The exam

42 checks of what Noira can do, from the error messages to the speed of a compiled game. It scores every version on the same list, so you can see what got better or worse.

```
cargo run --release --manifest-path exam/Cargo.toml
```

It takes about a minute and needs [Rust](https://rustup.rs), Python 3 and GitHub's `gh`, which it asks whether the systems still agree. The speed items use [the benchmarks](../benchmarks), so close other programs first.

Noira 0.0.11 passes 25, fails 4 and has 13 to be built. The 4 are speed items: it is slower than Rust in the whole game and when enemies follow each other, against both the plain and the tuned version.

A `todo` item isn't built yet. It stays on the list so that the score shows how far Noira has to go. A `FAIL` item is built and misses its mark. The speed items compare Noira with two versions of the same rule in Rust: a simple one, which Noira should match, and one tuned by hand, where up to twice the time passes.

`--list` prints every item and what it takes to pass. `--only speed` runs the items with `speed` in their name. The exit code is 0 when everything that is built passes, 1 when something fails and 2 when the options are wrong. The results are also saved in `exam/target/exam-result.json`.

To add an item, add a line to `ITEMS` in [src/main.rs](src/main.rs). Keep the marks fixed when Noira misses them, or scores from different versions can't be compared.

# The exam

42 checks of what Noira can do, from the error messages to the speed of a built game. It scores every version on the same list, so you can see what got better or worse.

```
python exam/run.py
```

It takes a few minutes and needs Python 3. The environment variable `NOIRA` names the compiler to score. Without it, the exam takes the one that `bootstrap.bat` makes. The speed items compare with Rust, so they need [`rustc`](https://rustup.rs), and they use [the benchmarks](../benchmarks), so close other programs first. The last item asks GitHub's `gh` whether the systems still agree.

Noira 0.1.0 passes 24, fails 5 and has 13 to be built. The 5 are all about time, measured on a slow cloud machine: checking 10,000 lines takes 187 ms instead of 100, and building a changed Swarm takes 72 ms instead of 16. The whole game takes 2.3 times as long as Rust tuned by hand, and enemies that follow each other 2.2 times, where 2 would pass. Enemies that follow each other are also 4% slower than plain Rust. Version 0.0.11, whose compiler was written in Rust, passed 25 and failed 4.

A `todo` item isn't built yet. It stays on the list so that the score shows how far Noira has to go. A `FAIL` item is built and misses its mark. The speed items compare Noira with two versions of the same rule in Rust: a simple one, which Noira should match, and one tuned by hand, where up to twice the time passes.

`--list` prints every item and what it takes to pass. `--only speed` runs the items with `speed` in their name. The exit code is 0 when everything that is built passes, 1 when something fails and 2 when the options are wrong. The results are also saved in `exam/build/exam-result.json`.

To add an item, add a line to `ITEMS` in [run.py](run.py). Keep the marks fixed when Noira misses them, or scores from different versions can't be compared.

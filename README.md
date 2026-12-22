<p align="center"><img src="assets/logo/noira_logo.png" alt="Noira logo: a cream cat sitting between two grey curly braces" width="320"></p>

# Noira

An open-source, AI-first programming language for games, built on Rust for [NoirEngine](https://github.com/kynthesis/NoirEngine). Designed for less code, instant reloads and fast native builds.

**Status:** early design, not usable yet. Noira can check a game file for mistakes, but it can't run or compile one. The syntax will change.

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

[examples/](examples) has this file, two small games ([Flappy](examples/flappy/main.noira) and [Swarm](examples/swarm/main.noira)) and two more short rules.

## Check a file

You need [Rust](https://rustup.rs) 1.88 or newer.

```
cargo run -- check examples/flappy/main.noira
```

Noira also reads the `main.scene` next to the file, so it knows which entities exist and what they have. It lists every mistake with its line and column, and suggests a fix when it can:

```
main.noira:10:35: a thing with `Enemy` has no field `sped`. Did you mean `speed`? Its fields are speed, vx, vy, x, y.
main.noira:13:18: expected a number, but this is text.
```

A syntax error is reported alone, because the lines after it can't be read reliably. The exit code is 0 when the file is fine, 1 when it has mistakes and 2 when a file can't be read.

## The language so far

- The first line is `noira 1`. Blocks are indented by two spaces. `# ` starts a comment, and `#4cb05a` is a color.
- `component Enemy speed=30 target:Enemy` declares data. A field's starting value gives its type: number, true/false, text or color. `every:whole=90` holds a whole number, and `target:Enemy` refers to another thing that has an `Enemy`.
- `on start` runs once. `on tick` runs every frame before physics, and `on late` runs after it.
- `thing.speed` reads a field. `x y`, `vx vy` and `w h` are short for the fields of `Position`, `Velocity` and `Sprite`. If two components share a field name, write `thing.Enemy.hp`.
- Entities in the scene can be used by their id, like `player` above.
- `let` makes a name and `=` changes it. There are also `if`, `else if`, `else`, `and`, `or`, `not`, `break`, `continue`, `return` and `fn`.
- `for enemy in all Enemy` visits every enemy. Add `near shot within 8` to visit only the close ones. `for i in 0..4` counts from 0 to 3.
- `spawn` makes a new entity from the component lines under it.

Noira has no `while` loop and no recursion, so every tick finishes. It has no global variables either: all game state lives in components, where saves and replays can find it.

## What's next

1. Run a game file, and reload it on save without losing the game's state.
2. Compile the same file to Rust.
3. Test that both ways give identical results on every frame.
4. Make the compiled loops fast and publish measurements.

NoirEngine support comes after that. Until then, the checker knows only three of the engine's components: `Position`, `Velocity` and `Sprite`.

## License

[Apache 2.0](LICENSE)

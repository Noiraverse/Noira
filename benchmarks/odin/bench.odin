// The four rules and the game in Odin. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
package bench

import "base:intrinsics"
import "core:fmt"
import "core:math"
import "core:os"
import "core:simd"
import "core:slice"
import "core:time"

DT: f32 : 1.0 / 60.0
PX: f32 : 1536
PY: f32 : 764
ENEMIES :: 10_000
SHOTS :: 1_000

Dice :: struct {
	sx, sy: i32,
}
roll :: proc(d: ^Dice) {
	d.sx = (d.sx * 1229 + 1) % 4096
	d.sy = (d.sy * 1013 + 7) % 2039
}

hash: u32
total: f64
add :: proc(values: ..f32) {
	h: u32 = 2166136261
	for v in values {
		h = (h ~ transmute(u32)v) * 16777619
		total += f64(v)
	}
	hash += h
}

// Each rule is a game with its own data, and a procedure that plays one frame of it.
median :: proc(frames: int, game: ^$T, frame: proc(game: ^T)) -> f64 {
	times: [dynamic]f64
	for i in 0 ..< frames {
		start := time.tick_now()
		frame(game)
		t := time.duration_milliseconds(time.tick_since(start))
		if i >= frames / 2 do append(&times, t)
	}
	slice.sort(times[:])
	return times[len(times) / 2]
}

// Plain: a list of structs with everything an enemy has, and the rule as a loop.

Enemy :: struct {
	x, y, vx, vy, speed, hp: f32,
	target:                  int,
}
Shot :: struct {
	x, y, vx, vy, damage: f32,
	life:                 i32,
}
Plain :: struct {
	dice:    Dice,
	enemies: [dynamic]Enemy,
	shots:   [dynamic]Shot,
}

plain :: proc(vy: f32 = 0) -> (g: Plain) {
	g.dice = {1, 1}
	for _ in 0 ..< ENEMIES {
		roll(&g.dice)
		append(&g.enemies, Enemy{x = f32(g.dice.sx) * 0.75, y = f32(g.dice.sy) * 0.75, vy = vy, speed = 30, hp = 100})
	}
	return
}
move :: proc(things: []$T) {
	for &t in things {
		t.x += t.vx * DT
		t.y += t.vy * DT
	}
}
walk :: proc(e: ^Enemy, tx, ty: f32) {
	dx, dy := tx - e.x, ty - e.y
	far := math.sqrt(dx * dx + dy * dy)
	if far > 4 {
		e.vx = dx / far * e.speed
		e.vy = dy / far * e.speed
	} else {
		e.vx, e.vy = 0, 0
	}
}
add_all :: proc(things: []$T) {
	for t in things do add(t.x, t.y, t.vx, t.vy)
}

chase_plain :: proc(frames: int) -> f64 {
	g := plain()
	t := median(frames, &g, proc(g: ^Plain) {
		for &e in g.enemies do walk(&e, PX, PY)
		move(g.enemies[:])
	})
	add_all(g.enemies[:])
	return t
}
follow_plain :: proc(frames: int) -> f64 {
	g := plain()
	for &e in g.enemies {
		roll(&g.dice)
		e.target = int(g.dice.sx * 625 / 256)
	}
	t := median(frames, &g, proc(g: ^Plain) {
		for &e in g.enemies {
			target := &g.enemies[e.target]
			walk(&e, target.x, target.y)
		}
		move(g.enemies[:])
	})
	add_all(g.enemies[:])
	return t
}
hits_plain :: proc(frames: int) -> f64 {
	g := plain(15)
	for _ in 0 ..< SHOTS {
		roll(&g.dice)
		append(&g.shots, Shot{x = f32(g.dice.sx) * 0.75, y = f32(g.dice.sy) * 0.75, vx = 60, damage = 1})
	}
	t := median(frames, &g, proc(g: ^Plain) {
		for s in g.shots {
			for &e in g.enemies {
				dx, dy := e.x - s.x, e.y - s.y
				if dx * dx + dy * dy < 64 do e.hp -= s.damage
			}
		}
		move(g.enemies[:])
		move(g.shots[:])
	})
	for e in g.enemies do add(e.x, e.y, e.hp)
	return t
}
spray_plain :: proc(frames: int) -> f64 {
	g := Plain {
		dice = {1, 1},
	}
	t := median(frames, &g, proc(g: ^Plain) {
		for _ in 0 ..< 100 {
			roll(&g.dice)
			vx, vy := f32(g.dice.sx - 2048) * 0.125, f32(g.dice.sy - 1019) * 0.25
			append(&g.shots, Shot{PX, PY, vx, vy, 1, 64 + g.dice.sx / 64})
		}
		kept := 0
		for s in g.shots {
			if s.life <= 1 do continue
			g.shots[kept] = s
			g.shots[kept].life -= 1
			kept += 1
		}
		resize(&g.shots, kept)
		move(g.shots[:])
	})
	add_all(g.shots[:])
	return t
}

// Tuned: one list per field, four at a time with #simd, a grid for the hits, and dead shots swapped with the last one.

F4 :: #simd[4]f32

Columns :: struct {
	x, y, vx, vy: [dynamic]f32,
}
W :: 100
H :: 50
SIDE: f32 : 1.0 / 32.0
Tuned :: struct {
	dice:               Dice,
	enemies, shots:     Columns,
	speed, hp, damage:  []f32,
	target:             []i32,
	life:               [dynamic]i32,
	start, items, cell: []i32,
}

load :: #force_inline proc(column: []f32, i: int) -> F4 {
	return simd.from_slice(F4, column[i:i + 4])
}
store :: #force_inline proc(column: []f32, i: int, value: F4) {
	(^[4]f32)(raw_data(column[i:i + 4]))^ = simd.to_array(value)
}
push :: proc(c: ^Columns, x, y, vx, vy: f32) {
	append(&c.x, x)
	append(&c.y, y)
	append(&c.vx, vx)
	append(&c.vy, vy)
}
remove :: proc(c: ^Columns, i: int) {
	unordered_remove(&c.x, i)
	unordered_remove(&c.y, i)
	unordered_remove(&c.vx, i)
	unordered_remove(&c.vy, i)
}
placed :: proc(dice: ^Dice, n: int, vx, vy: f32) -> (c: Columns) {
	for _ in 0 ..< n {
		roll(dice)
		push(&c, f32(dice.sx) * 0.75, f32(dice.sy) * 0.75, vx, vy)
	}
	return
}
filled :: proc(n: int, value: f32) -> []f32 {
	column := make([]f32, n)
	slice.fill(column, value)
	return column
}
tuned :: proc(vy: f32 = 0) -> (g: Tuned) {
	g.dice = {1, 1}
	g.enemies = placed(&g.dice, ENEMIES, 0, vy)
	g.speed = filled(ENEMIES, 30)
	return
}
go :: proc(at, v: []f32) {
	fours := len(at) / 4 * 4
	for i := 0; i < fours; i += 4 do store(at, i, load(at, i) + load(v, i) * F4(DT))
	for i in fours ..< len(at) do at[i] += v[i] * DT
}
move_columns :: proc(c: ^Columns) {
	go(c.x[:], c.vx[:])
	go(c.y[:], c.vy[:])
}
// ENEMIES is a multiple of four, so there are no leftovers.
walk4 :: #force_inline proc(g: ^Tuned, i: int, tx, ty: F4) {
	c := &g.enemies
	dx, dy := tx - load(c.x[:], i), ty - load(c.y[:], i)
	far := simd.sqrt(dx * dx + dy * dy)
	moves, speed := simd.lanes_gt(far, F4(4)), load(g.speed, i)
	store(c.vx[:], i, simd.select(moves, dx / far * speed, F4(0)))
	store(c.vy[:], i, simd.select(moves, dy / far * speed, F4(0)))
}
add_columns :: proc(c: Columns) {
	for i in 0 ..< len(c.x) do add(c.x[i], c.y[i], c.vx[i], c.vy[i])
}

chase_tuned :: proc(frames: int) -> f64 {
	g := tuned()
	t := median(frames, &g, proc(g: ^Tuned) {
		for i := 0; i < ENEMIES; i += 4 do walk4(g, i, F4(PX), F4(PY))
		move_columns(&g.enemies)
	})
	add_columns(g.enemies)
	return t
}
follow_tuned :: proc(frames: int) -> f64 {
	g := tuned()
	g.target = make([]i32, ENEMIES)
	for &t in g.target {
		roll(&g.dice)
		t = g.dice.sx * 625 / 256
	}
	t := median(frames, &g, proc(g: ^Tuned) {
		four :: #force_inline proc(column: []f32, at: []i32) -> F4 {
			return F4{column[at[0]], column[at[1]], column[at[2]], column[at[3]]}
		}
		for i := 0; i < ENEMIES; i += 4 {
			at := g.target[i:i + 4]
			walk4(g, i, four(g.enemies.x[:], at), four(g.enemies.y[:], at))
		}
		move_columns(&g.enemies)
	})
	add_columns(g.enemies)
	return t
}
hits_tuned :: proc(frames: int) -> f64 {
	g := tuned(15)
	g.hp = filled(ENEMIES, 100)
	g.shots = placed(&g.dice, SHOTS, 60, 0)
	g.damage = filled(SHOTS, 1)
	g.start = make([]i32, W * H + 1)
	g.items = make([]i32, ENEMIES)
	g.cell = make([]i32, ENEMIES)
	t := median(frames, &g, proc(g: ^Tuned) {
		xs, ys := g.enemies.x[:], g.enemies.y[:]
		slice.zero(g.start)
		for &cell, i in g.cell {
			cell = i32(ys[i] * SIDE) * W + i32(xs[i] * SIDE)
			g.start[cell] += 1
		}
		n: i32
		for &first in g.start {
			n += first
			first = n
		}
		#reverse for cell, i in g.cell {
			g.start[cell] -= 1
			g.items[g.start[cell]] = i32(i)
		}
		for damage, k in g.damage {
			x, y := g.shots.x[k], g.shots.y[k]
			left, right := max(0, i32((x - 8) * SIDE)), min(W - 1, i32((x + 8) * SIDE))
			top, bottom := max(0, i32((y - 8) * SIDE)), min(H - 1, i32((y + 8) * SIDE))
			for row in top ..= bottom {
				for i in g.items[g.start[row * W + left]:g.start[row * W + right + 1]] {
					dx, dy := xs[i] - x, ys[i] - y
					if dx * dx + dy * dy < 64 do g.hp[i] -= damage
				}
			}
		}
		move_columns(&g.enemies)
		move_columns(&g.shots)
	})
	for hp, i in g.hp do add(g.enemies.x[i], g.enemies.y[i], hp)
	return t
}
spray_tuned :: proc(frames: int) -> f64 {
	g := Tuned {
		dice = {1, 1},
	}
	t := median(frames, &g, proc(g: ^Tuned) {
		c := &g.shots
		for _ in 0 ..< 100 {
			roll(&g.dice)
			push(c, PX, PY, f32(g.dice.sx - 2048) * 0.125, f32(g.dice.sy - 1019) * 0.25)
			append(&g.life, 64 + g.dice.sx / 64)
		}
		for i := 0; i < len(g.life); {
			g.life[i] -= 1
			if g.life[i] > 0 {
				i += 1
				continue
			}
			// The last one comes here and takes its turn next.
			remove(c, i)
			unordered_remove(&g.life, i)
		}
		move_columns(c)
	})
	add_columns(g.shots)
	return t
}

// The whole game: 10,000 enemies hunt a player who fires 100 shots a frame. See rules/game/main.noira.

ACROSS :: 96
DOWN :: 48

Hero :: struct {
	x, y, vx, vy: f32,
}
HERO :: Hero{PX, PY, 90, 60}
turn :: proc(h: ^Hero) {
	if h.x > 2400 do h.vx = -90
	if h.x < 600 do h.vx = 90
	if h.y > 1100 do h.vy = -60
	if h.y < 400 do h.vy = 60
}
step :: proc(h: ^Hero) {
	h.x += h.vx * DT
	h.y += h.vy * DT
}
// The cells of the grid, along one side, that something within reach can be in. Empty when it's off the map.
cells :: #force_inline proc(at, within: f32, end: i32) -> (from, to: i32) {
	return max(0, i32((at - within) * SIDE)), min(end, i32((at + within) * SIDE) + 1)
}
spark :: proc(i: int) -> (vx, vy: f32) {
	return f32(i / 2) * 40 - 60, f32(i % 2) * 100 - 50
}

Game_Plain :: struct {
	dice:                 Dice,
	hero:                 Hero,
	missing, score, hurt: int,
	enemies:              [dynamic]Enemy,
	shots, sparks:        [dynamic]Shot,
	grid:                 [][dynamic]i32,
}
age :: proc(things: ^[dynamic]Shot) {
	kept := 0
	for s in things {
		if s.life <= 1 do continue
		things[kept] = s
		things[kept].life -= 1
		kept += 1
	}
	resize(things, kept)
}
shot_hits :: proc(g: ^Game_Plain, s: Shot) -> (hit: bool) {
	top, bottom := cells(s.y, 8, DOWN)
	left, right := cells(s.x, 8, ACROSS)
	for row in top ..< bottom {
		for column in left ..< right {
			for i in g.grid[row * ACROSS + column] {
				e := &g.enemies[i]
				dx, dy := e.x - s.x, e.y - s.y
				if dx * dx + dy * dy < 64 {
					e.hp -= s.damage
					hit = true
				}
			}
		}
	}
	return
}
game_plain :: proc(frames: int) -> f64 {
	g := Game_Plain {
		dice    = {1, 1},
		hero    = HERO,
		missing = ENEMIES,
		grid    = make([][dynamic]i32, ACROSS * DOWN),
	}
	t := median(frames, &g, proc(g: ^Game_Plain) {
		for _ in 0 ..< g.missing {
			roll(&g.dice)
			append(&g.enemies, Enemy{x = f32(g.dice.sx) * 0.75, y = f32(g.dice.sy) * 0.75, speed = 60, hp = 3})
		}
		g.missing = 0
		turn(&g.hero)
		for &cell in g.grid do clear(&cell)
		for e, i in g.enemies do append(&g.grid[i32(e.y * SIDE) * ACROSS + i32(e.x * SIDE)], i32(i))
		enemies := g.enemies[:]
		for &e in enemies {
			crowd := 0
			x, y := e.x, e.y
			top, bottom := cells(e.y, 16, DOWN)
			left, right := cells(e.x, 16, ACROSS)
			for row in top ..< bottom {
				for column in left ..< right {
					for i in g.grid[row * ACROSS + column] {
						dx, dy := enemies[i].x - x, enemies[i].y - y
						crowd += int(dx * dx + dy * dy < 256)
					}
				}
			}
			dx, dy := g.hero.x - e.x, g.hero.y - e.y
			far, speed := math.sqrt(dx * dx + dy * dy), e.speed / f32(crowd)
			e.vx = dx / far * speed if far > 4 else 0
			e.vy = dy / far * speed if far > 4 else 0
		}
		for _ in 0 ..< 100 {
			roll(&g.dice)
			vx, vy := f32(g.dice.sx - 2048) * 0.125, f32(g.dice.sy - 1019) * 0.25
			append(&g.shots, Shot{g.hero.x, g.hero.y, vx, vy, 1, 64 + g.dice.sx / 64})
		}
		kept := 0
		for s in g.shots {
			if shot_hits(g, s) || s.life <= 1 do continue
			g.shots[kept] = s
			g.shots[kept].life -= 1
			kept += 1
		}
		resize(&g.shots, kept)
		kept = 0
		for e in g.enemies {
			dx, dy := g.hero.x - e.x, g.hero.y - e.y
			if e.hp <= 0 {
				g.score += 1
				for i in 0 ..< 8 {
					vx, vy := spark(i)
					append(&g.sparks, Shot{e.x, e.y, vx, vy, 0, 30})
				}
			} else if dx * dx + dy * dy < 144 {
				g.hurt += 1
			} else {
				g.enemies[kept] = e
				kept += 1
				continue
			}
			g.missing += 1
		}
		resize(&g.enemies, kept)
		age(&g.sparks)
		step(&g.hero)
		move(g.enemies[:])
		move(g.shots[:])
		move(g.sparks[:])
	})
	for e in g.enemies do add(e.x, e.y, e.vx, e.vy, e.hp)
	add_all(g.shots[:])
	add_all(g.sparks[:])
	add(f32(g.score), f32(g.hurt))
	return t
}

Game_Tuned :: struct {
	using rules:          Tuned,
	hero:                 Hero,
	missing, score, hurt: int,
	health, top_speed:    [dynamic]f32,
	pace:                 []f32,
	dead:                 [dynamic]int,
	sparks:               Columns,
	spark_life:           [dynamic]i32,
	// The enemies' places in the order of their cells, so that a search reads them from one stretch of memory.
	xs, ys:               []f32,
}
build :: proc(g: ^Game_Tuned) {
	x, y := g.enemies.x[:], g.enemies.y[:]
	slice.zero(g.start)
	for &cell, i in g.cell {
		cell = i32(y[i] * SIDE) * ACROSS + i32(x[i] * SIDE)
		g.start[cell] += 1
	}
	n: i32
	for &first in g.start {
		n += first
		first = n
	}
	#reverse for cell, i in g.cell {
		g.start[cell] -= 1
		at := g.start[cell]
		g.items[at] = i32(i)
		g.xs[at] = x[i]
		g.ys[at] = y[i]
	}
}
// One bit for each of the four things from `at` on that are within reach.
reach4 :: #force_inline proc(g: ^Game_Tuned, at, to: int, x, y, reach: F4) -> u8 {
	dx, dy := load(g.xs, at) - x, load(g.ys, at) - y
	bits := transmute(u8)simd.extract_lsbs(simd.lanes_lt(dx * dx + dy * dy, reach))
	return bits & (1 << uint(to - at) - 1) if to - at < 4 else bits
}
age_columns :: proc(c: ^Columns, life: ^[dynamic]i32) {
	for i := 0; i < len(life); {
		life[i] -= 1
		if life[i] > 0 {
			i += 1
			continue
		}
		remove(c, i)
		unordered_remove(life, i)
	}
}
game_tuned :: proc(frames: int) -> f64 {
	g := Game_Tuned {
		hero    = HERO,
		missing = ENEMIES,
		pace    = make([]f32, ENEMIES),
		// Three more, so that four can be read at the end.
		xs      = make([]f32, ENEMIES + 3),
		ys      = make([]f32, ENEMIES + 3),
	}
	g.dice = {1, 1}
	g.start = make([]i32, ACROSS * DOWN + 1)
	g.items = make([]i32, ENEMIES)
	g.cell = make([]i32, ENEMIES)
	t := median(frames, &g, proc(g: ^Game_Tuned) {
		// How many of four bits are set.
		@(static, rodata) COUNT := [16]i32{0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4}
		e, s := &g.enemies, &g.shots
		// There are ENEMIES again after this, a multiple of four.
		for _ in 0 ..< g.missing {
			roll(&g.dice)
			push(e, f32(g.dice.sx) * 0.75, f32(g.dice.sy) * 0.75, 0, 0)
			append(&g.health, 3)
			append(&g.top_speed, 60)
		}
		turn(&g.hero)
		build(g)
		// In the order of the grid, where one search needs the same cells as the last.
		for i, k in g.items {
			crowd: i32
			x, y := g.xs[k], g.ys[k]
			top, bottom := cells(y, 16, DOWN)
			left, right := cells(x, 16, ACROSS)
			for row in top ..< bottom {
				to := int(g.start[row * ACROSS + right])
				for at := int(g.start[row * ACROSS + left]); at < to; at += 4 {
					crowd += COUNT[reach4(g, at, to, F4(x), F4(y), F4(256))]
				}
			}
			g.pace[i] = g.top_speed[i] / f32(crowd)
		}
		g.speed = g.pace
		for i := 0; i < ENEMIES; i += 4 do walk4(g, i, F4(g.hero.x), F4(g.hero.y))
		for _ in 0 ..< 100 {
			roll(&g.dice)
			push(s, g.hero.x, g.hero.y, f32(g.dice.sx - 2048) * 0.125, f32(g.dice.sy - 1019) * 0.25)
			append(&g.life, 64 + g.dice.sx / 64)
		}
		for i := 0; i < len(g.life); {
			hit := false
			x, y := s.x[i], s.y[i]
			top, bottom := cells(y, 8, DOWN)
			left, right := cells(x, 8, ACROSS)
			for row in top ..< bottom {
				if left >= right do break
				to := int(g.start[row * ACROSS + right])
				for at := int(g.start[row * ACROSS + left]); at < to; at += 4 {
					bits := reach4(g, at, to, F4(x), F4(y), F4(64))
					for ; bits != 0; bits &= bits - 1 {
						g.health[g.items[at + int(intrinsics.count_trailing_zeros(bits))]] -= 1
						hit = true
					}
				}
			}
			g.life[i] -= 1
			if g.life[i] > 0 && !hit {
				i += 1
				continue
			}
			remove(s, i)
			unordered_remove(&g.life, i)
		}
		for i := 0; i < ENEMIES; i += 4 {
			dx, dy := F4(g.hero.x) - load(e.x[:], i), F4(g.hero.y) - load(e.y[:], i)
			near := simd.lanes_lt(dx * dx + dy * dy, F4(144))
			shot := simd.lanes_le(load(g.health[:], i), F4(0))
			bits := transmute(u8)simd.extract_lsbs(near | shot)
			for ; bits != 0; bits &= bits - 1 do append(&g.dead, i + int(intrinsics.count_trailing_zeros(bits)))
		}
		g.missing = len(g.dead)
		// From the end, so that the enemy that takes the place of a dead one is alive.
		#reverse for i in g.dead {
			if g.health[i] <= 0 {
				g.score += 1
				for k in 0 ..< 8 {
					push(&g.sparks, e.x[i], e.y[i], spark(k))
					append(&g.spark_life, 30)
				}
			} else {
				g.hurt += 1
			}
			remove(e, i)
			unordered_remove(&g.health, i)
			unordered_remove(&g.top_speed, i)
		}
		clear(&g.dead)
		age_columns(&g.sparks, &g.spark_life)
		step(&g.hero)
		move_columns(e)
		move_columns(s)
		move_columns(&g.sparks)
	})
	e := &g.enemies
	for hp, i in g.health do add(e.x[i], e.y[i], e.vx[i], e.vy[i], hp)
	add_columns(g.shots)
	add_columns(g.sparks)
	add(f32(g.score), f32(g.hurt))
	return t
}

main :: proc() {
	is_tuned := os.args[2] == "tuned"
	run: proc(frames: int) -> f64
	switch os.args[1] {
	case "chase":
		run = chase_tuned if is_tuned else chase_plain
	case "follow":
		run = follow_tuned if is_tuned else follow_plain
	case "hits":
		run = hits_tuned if is_tuned else hits_plain
	case "spray":
		run = spray_tuned if is_tuned else spray_plain
	case "game":
		run = game_tuned if is_tuned else game_plain
	}
	t := run(120 if os.args[1] == "hits" else 600)
	fmt.printf("%.6f %08x %.3f\n", t, hash, total)
}

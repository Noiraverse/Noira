// The four rules in Odin. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
package bench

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
			unordered_remove(&c.x, i)
			unordered_remove(&c.y, i)
			unordered_remove(&c.vx, i)
			unordered_remove(&c.vy, i)
			unordered_remove(&g.life, i)
		}
		move_columns(c)
	})
	add_columns(g.shots)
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
	}
	t := run(120 if os.args[1] == "hits" else 600)
	fmt.printf("%.6f %08x %.3f\n", t, hash, total)
}

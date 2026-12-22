//! The four rules and the game in Zig. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
const std = @import("std");

const DT: f32 = 1.0 / 60.0;
const PX: f32 = 1536;
const PY: f32 = 764;
const ENEMIES = 10_000;
const SHOTS = 1_000;

var io: std.Io = undefined;
var gpa: std.mem.Allocator = undefined;

const Dice = struct {
    sx: i32 = 1,
    sy: i32 = 1,
    fn roll(d: *Dice) void {
        d.sx = @mod(d.sx * 1229 + 1, 4096);
        d.sy = @mod(d.sy * 1013 + 7, 2039);
    }
    fn x(d: Dice) f32 {
        return @as(f32, @floatFromInt(d.sx)) * 0.75;
    }
    fn y(d: Dice) f32 {
        return @as(f32, @floatFromInt(d.sy)) * 0.75;
    }
    fn vx(d: Dice) f32 {
        return @as(f32, @floatFromInt(d.sx - 2048)) * 0.125;
    }
    fn vy(d: Dice) f32 {
        return @as(f32, @floatFromInt(d.sy - 1019)) * 0.25;
    }
    fn target(d: *Dice) u32 {
        d.roll();
        return @intCast(@divFloor(d.sx * 625, 256));
    }
};

var hash: u32 = 0;
var total: f64 = 0;
fn add(values: []const f32) void {
    var h: u32 = 2166136261;
    for (values) |v| {
        h = (h ^ @as(u32, @bitCast(v))) *% 16777619;
        total += v;
    }
    hash +%= h;
}

fn median(frames: usize, game: anytype) !f64 {
    var times: std.ArrayList(f64) = .empty;
    for (0..frames) |i| {
        const start = std.Io.Clock.Timestamp.now(io, .awake);
        try game.frame();
        const t: f64 = @floatFromInt(start.untilNow(io).raw.nanoseconds);
        if (i >= frames / 2) try times.append(gpa, t / 1e6);
    }
    std.mem.sort(f64, times.items, {}, std.sort.asc(f64));
    return times.items[times.items.len / 2];
}

// Plain: a list of structs with everything an enemy has, and the rule as a loop.

const Enemy = struct { x: f32, y: f32, vx: f32 = 0, vy: f32 = 0, speed: f32 = 30, hp: f32 = 100, target: u32 = 0 };
const Shot = struct { x: f32, y: f32, vx: f32, vy: f32, damage: f32 = 1, life: i32 = 0 };

fn enemies(dice: *Dice, vy: f32) ![]Enemy {
    const list = try gpa.alloc(Enemy, ENEMIES);
    for (list) |*e| {
        dice.roll();
        e.* = .{ .x = dice.x(), .y = dice.y(), .vy = vy };
    }
    return list;
}
fn move(things: anytype) void {
    for (things) |*t| {
        t.x += t.vx * DT;
        t.y += t.vy * DT;
    }
}
fn walk(e: *Enemy, tx: f32, ty: f32) void {
    const dx = tx - e.x;
    const dy = ty - e.y;
    const far = @sqrt(dx * dx + dy * dy);
    if (far > 4) {
        e.vx = dx / far * e.speed;
        e.vy = dy / far * e.speed;
    } else {
        e.vx = 0;
        e.vy = 0;
    }
}
fn addAll(things: anytype) void {
    for (things) |t| add(&.{ t.x, t.y, t.vx, t.vy });
}

const ChasePlain = struct {
    list: []Enemy,
    fn init() !ChasePlain {
        var dice: Dice = .{};
        return .{ .list = try enemies(&dice, 0) };
    }
    fn frame(g: *ChasePlain) !void {
        for (g.list) |*e| walk(e, PX, PY);
        move(g.list);
    }
    fn sum(g: *ChasePlain) void {
        addAll(g.list);
    }
};
const FollowPlain = struct {
    list: []Enemy,
    fn init() !FollowPlain {
        var dice: Dice = .{};
        const list = try enemies(&dice, 0);
        for (list) |*e| e.target = dice.target();
        return .{ .list = list };
    }
    fn frame(g: *FollowPlain) !void {
        for (g.list) |*e| walk(e, g.list[e.target].x, g.list[e.target].y);
        move(g.list);
    }
    fn sum(g: *FollowPlain) void {
        addAll(g.list);
    }
};
const HitsPlain = struct {
    list: []Enemy,
    shots: []Shot,
    fn init() !HitsPlain {
        var dice: Dice = .{};
        const list = try enemies(&dice, 15);
        const shots = try gpa.alloc(Shot, SHOTS);
        for (shots) |*s| {
            dice.roll();
            s.* = .{ .x = dice.x(), .y = dice.y(), .vx = 60, .vy = 0 };
        }
        return .{ .list = list, .shots = shots };
    }
    fn frame(g: *HitsPlain) !void {
        for (g.shots) |s| {
            for (g.list) |*e| {
                const dx = e.x - s.x;
                const dy = e.y - s.y;
                if (dx * dx + dy * dy < 64) e.hp -= s.damage;
            }
        }
        move(g.list);
        move(g.shots);
    }
    fn sum(g: *HitsPlain) void {
        for (g.list) |e| add(&.{ e.x, e.y, e.hp });
    }
};
const SprayPlain = struct {
    dice: Dice = .{},
    shots: std.ArrayList(Shot) = .empty,
    fn init() !SprayPlain {
        return .{};
    }
    fn frame(g: *SprayPlain) !void {
        for (0..100) |_| {
            g.dice.roll();
            const life = 64 + @divFloor(g.dice.sx, 64);
            try g.shots.append(gpa, .{ .x = PX, .y = PY, .vx = g.dice.vx(), .vy = g.dice.vy(), .life = life });
        }
        var kept: usize = 0;
        for (g.shots.items) |s| {
            if (s.life <= 1) continue;
            g.shots.items[kept] = s;
            g.shots.items[kept].life -= 1;
            kept += 1;
        }
        g.shots.shrinkRetainingCapacity(kept);
        move(g.shots.items);
    }
    fn sum(g: *SprayPlain) void {
        addAll(g.shots.items);
    }
};

// Tuned: one list per field, four at a time with @Vector, a grid for the hits, and dead shots swapped with the last one.

const F4 = @Vector(4, f32);
fn all(v: f32) F4 {
    return @splat(v);
}
fn filled(n: usize, value: f32) ![]f32 {
    const column = try gpa.alloc(f32, n);
    @memset(column, value);
    return column;
}

const Columns = struct {
    x: std.ArrayList(f32) = .empty,
    y: std.ArrayList(f32) = .empty,
    vx: std.ArrayList(f32) = .empty,
    vy: std.ArrayList(f32) = .empty,

    fn push(c: *Columns, x: f32, y: f32, vx: f32, vy: f32) !void {
        try c.x.append(gpa, x);
        try c.y.append(gpa, y);
        try c.vx.append(gpa, vx);
        try c.vy.append(gpa, vy);
    }
    fn placed(dice: *Dice, n: usize, vx: f32, vy: f32) !Columns {
        var c: Columns = .{};
        for (0..n) |_| {
            dice.roll();
            try c.push(dice.x(), dice.y(), vx, vy);
        }
        return c;
    }
    fn go(at: []f32, v: []const f32) void {
        var i: usize = 0;
        while (i + 4 <= at.len) : (i += 4) {
            at[i..][0..4].* = @as(F4, at[i..][0..4].*) + @as(F4, v[i..][0..4].*) * all(DT);
        }
        while (i < at.len) : (i += 1) at[i] += v[i] * DT;
    }
    fn moveAll(c: *Columns) void {
        go(c.x.items, c.vx.items);
        go(c.y.items, c.vy.items);
    }
    // ENEMIES is a multiple of four, so there are no leftovers.
    inline fn walk4(c: *Columns, speed: []const f32, i: usize, tx: F4, ty: F4) void {
        const dx = tx - @as(F4, c.x.items[i..][0..4].*);
        const dy = ty - @as(F4, c.y.items[i..][0..4].*);
        const far = @sqrt(dx * dx + dy * dy);
        const moves = far > all(4);
        const s: F4 = speed[i..][0..4].*;
        c.vx.items[i..][0..4].* = @select(f32, moves, dx / far * s, all(0));
        c.vy.items[i..][0..4].* = @select(f32, moves, dy / far * s, all(0));
    }
    fn remove(c: *Columns, i: usize) void {
        inline for (.{ &c.x, &c.y, &c.vx, &c.vy }) |column| _ = column.swapRemove(i);
    }
    fn addAllOf(c: *Columns) void {
        for (c.x.items, c.y.items, c.vx.items, c.vy.items) |x, y, vx, vy| add(&.{ x, y, vx, vy });
    }
};

const ChaseTuned = struct {
    c: Columns,
    speed: []f32,
    fn init() !ChaseTuned {
        var dice: Dice = .{};
        return .{ .c = try .placed(&dice, ENEMIES, 0, 0), .speed = try filled(ENEMIES, 30) };
    }
    fn frame(g: *ChaseTuned) !void {
        var i: usize = 0;
        while (i < ENEMIES) : (i += 4) g.c.walk4(g.speed, i, all(PX), all(PY));
        g.c.moveAll();
    }
    fn sum(g: *ChaseTuned) void {
        g.c.addAllOf();
    }
};
const FollowTuned = struct {
    c: Columns,
    speed: []f32,
    target: []u32,
    fn init() !FollowTuned {
        var dice: Dice = .{};
        const c: Columns = try .placed(&dice, ENEMIES, 0, 0);
        const target = try gpa.alloc(u32, ENEMIES);
        for (target) |*t| t.* = dice.target();
        return .{ .c = c, .speed = try filled(ENEMIES, 30), .target = target };
    }
    fn four(column: []const f32, at: *const [4]u32) F4 {
        return .{ column[at[0]], column[at[1]], column[at[2]], column[at[3]] };
    }
    fn frame(g: *FollowTuned) !void {
        var i: usize = 0;
        while (i < ENEMIES) : (i += 4) {
            const at = g.target[i..][0..4];
            g.c.walk4(g.speed, i, four(g.c.x.items, at), four(g.c.y.items, at));
        }
        g.c.moveAll();
    }
    fn sum(g: *FollowTuned) void {
        g.c.addAllOf();
    }
};
const HitsTuned = struct {
    const W = 100;
    const H = 50;
    const SIDE: f32 = 1.0 / 32.0;
    c: Columns,
    hp: []f32,
    s: Columns,
    damage: []f32,
    start: []u32,
    items: []u32,
    cell: []u32,
    fn init() !HitsTuned {
        var dice: Dice = .{};
        return .{
            .c = try .placed(&dice, ENEMIES, 0, 15),
            .hp = try filled(ENEMIES, 100),
            .s = try .placed(&dice, SHOTS, 60, 0),
            .damage = try filled(SHOTS, 1),
            .start = try gpa.alloc(u32, W * H + 1),
            .items = try gpa.alloc(u32, ENEMIES),
            .cell = try gpa.alloc(u32, ENEMIES),
        };
    }
    fn whole(v: f32) i32 {
        return @intFromFloat(v * SIDE);
    }
    fn frame(g: *HitsTuned) !void {
        const xs = g.c.x.items;
        const ys = g.c.y.items;
        @memset(g.start, 0);
        for (xs, ys, g.cell) |x, y, *cell| {
            cell.* = @intCast(whole(y) * W + whole(x));
            g.start[cell.*] += 1;
        }
        var n: u32 = 0;
        for (g.start) |*first| {
            n += first.*;
            first.* = n;
        }
        var k: u32 = ENEMIES;
        while (k > 0) {
            k -= 1;
            const first = &g.start[g.cell[k]];
            first.* -= 1;
            g.items[first.*] = k;
        }
        for (g.s.x.items, g.s.y.items, g.damage) |x, y, damage| {
            const left: usize = @intCast(@max(0, whole(x - 8)));
            const right: usize = @intCast(@min(W - 1, whole(x + 8)));
            const top: usize = @intCast(@max(0, whole(y - 8)));
            const bottom: usize = @intCast(@min(H - 1, whole(y + 8)));
            for (top..bottom + 1) |row| {
                for (g.items[g.start[row * W + left]..g.start[row * W + right + 1]]) |i| {
                    const dx = xs[i] - x;
                    const dy = ys[i] - y;
                    if (dx * dx + dy * dy < 64) g.hp[i] -= damage;
                }
            }
        }
        g.c.moveAll();
        g.s.moveAll();
    }
    fn sum(g: *HitsTuned) void {
        for (g.c.x.items, g.c.y.items, g.hp) |x, y, hp| add(&.{ x, y, hp });
    }
};
const SprayTuned = struct {
    dice: Dice = .{},
    c: Columns = .{},
    life: std.ArrayList(i32) = .empty,
    fn init() !SprayTuned {
        return .{};
    }
    fn frame(g: *SprayTuned) !void {
        for (0..100) |_| {
            g.dice.roll();
            try g.c.push(PX, PY, g.dice.vx(), g.dice.vy());
            try g.life.append(gpa, 64 + @divFloor(g.dice.sx, 64));
        }
        var i: usize = 0;
        while (i < g.life.items.len) {
            g.life.items[i] -= 1;
            if (g.life.items[i] > 0) {
                i += 1;
                continue;
            }
            // The last one comes here and takes its turn next.
            g.c.remove(i);
            _ = g.life.swapRemove(i);
        }
        g.c.moveAll();
    }
    fn sum(g: *SprayTuned) void {
        g.c.addAllOf();
    }
};

// The whole game: 10,000 enemies hunt a player who fires 100 shots a frame. See rules/game/main.noira.

const ACROSS = 96;
const DOWN = 48;
fn cellOf(v: f32) i32 {
    return @intFromFloat(v * (1.0 / 32.0));
}
fn cellAt(x: f32, y: f32) usize {
    return @intCast(cellOf(y) * ACROSS + cellOf(x));
}

const Hero = struct {
    x: f32 = PX,
    y: f32 = PY,
    vx: f32 = 90,
    vy: f32 = 60,
    fn turn(h: *Hero) void {
        if (h.x > 2400) h.vx = -90;
        if (h.x < 600) h.vx = 90;
        if (h.y > 1100) h.vy = -60;
        if (h.y < 400) h.vy = 60;
    }
    fn go(h: *Hero) void {
        h.x += h.vx * DT;
        h.y += h.vy * DT;
    }
};
/// The cells of the grid, along one side, that something within reach can be in. Empty when it's off the map.
const Cells = struct {
    from: usize,
    to: usize,
    fn of(at: f32, within: f32, end: i32) Cells {
        const from = @max(0, cellOf(at - within));
        return .{ .from = @intCast(from), .to = @intCast(@max(from, @min(end, cellOf(at + within) + 1))) };
    }
};
const Spark = struct {
    fn vx(i: usize) f32 {
        return @as(f32, @floatFromInt(i / 2)) * 40 - 60;
    }
    fn vy(i: usize) f32 {
        return @as(f32, @floatFromInt(i % 2)) * 100 - 50;
    }
};
fn count(n: u32) f32 {
    return @floatFromInt(n);
}

const GamePlain = struct {
    dice: Dice = .{},
    hero: Hero = .{},
    missing: u32 = ENEMIES,
    score: u32 = 0,
    hurt: u32 = 0,
    enemies: std.ArrayList(Enemy) = .empty,
    shots: std.ArrayList(Shot) = .empty,
    sparks: std.ArrayList(Shot) = .empty,
    grid: []std.ArrayList(u32),
    fn init() !GamePlain {
        const grid = try gpa.alloc(std.ArrayList(u32), ACROSS * DOWN);
        @memset(grid, .empty);
        return .{ .grid = grid };
    }
    fn hits(g: *GamePlain, s: Shot) bool {
        var hit = false;
        const rows: Cells = .of(s.y, 8, DOWN);
        const columns: Cells = .of(s.x, 8, ACROSS);
        for (rows.from..rows.to) |row| {
            for (columns.from..columns.to) |column| {
                for (g.grid[row * ACROSS + column].items) |i| {
                    const e = &g.enemies.items[i];
                    const dx = e.x - s.x;
                    const dy = e.y - s.y;
                    if (dx * dx + dy * dy < 64) {
                        e.hp -= s.damage;
                        hit = true;
                    }
                }
            }
        }
        return hit;
    }
    fn frame(g: *GamePlain) !void {
        for (0..g.missing) |_| {
            g.dice.roll();
            try g.enemies.append(gpa, .{ .x = g.dice.x(), .y = g.dice.y(), .speed = 60, .hp = 3 });
        }
        g.missing = 0;
        g.hero.turn();
        for (g.grid) |*cell| cell.clearRetainingCapacity();
        for (g.enemies.items, 0..) |e, i| try g.grid[cellAt(e.x, e.y)].append(gpa, @intCast(i));
        for (g.enemies.items) |*e| {
            var crowd: u32 = 0;
            const rows: Cells = .of(e.y, 16, DOWN);
            const columns: Cells = .of(e.x, 16, ACROSS);
            for (rows.from..rows.to) |row| {
                for (columns.from..columns.to) |column| {
                    for (g.grid[row * ACROSS + column].items) |other| {
                        const dx = g.enemies.items[other].x - e.x;
                        const dy = g.enemies.items[other].y - e.y;
                        if (dx * dx + dy * dy < 256) crowd += 1;
                    }
                }
            }
            const dx = g.hero.x - e.x;
            const dy = g.hero.y - e.y;
            const far = @sqrt(dx * dx + dy * dy);
            const speed = e.speed / count(crowd);
            e.vx = if (far > 4) dx / far * speed else 0;
            e.vy = if (far > 4) dy / far * speed else 0;
        }
        for (0..100) |_| {
            g.dice.roll();
            const life = 64 + @divFloor(g.dice.sx, 64);
            try g.shots.append(gpa, .{ .x = g.hero.x, .y = g.hero.y, .vx = g.dice.vx(), .vy = g.dice.vy(), .life = life });
        }
        var kept: usize = 0;
        for (g.shots.items) |s| {
            if (g.hits(s) or s.life <= 1) continue;
            g.shots.items[kept] = s;
            g.shots.items[kept].life -= 1;
            kept += 1;
        }
        g.shots.shrinkRetainingCapacity(kept);
        kept = 0;
        for (g.enemies.items) |e| {
            const dx = g.hero.x - e.x;
            const dy = g.hero.y - e.y;
            if (e.hp <= 0) {
                g.score += 1;
                for (0..8) |i| {
                    try g.sparks.append(gpa, .{ .x = e.x, .y = e.y, .vx = Spark.vx(i), .vy = Spark.vy(i), .life = 30 });
                }
            } else if (dx * dx + dy * dy < 144) {
                g.hurt += 1;
            } else {
                g.enemies.items[kept] = e;
                kept += 1;
                continue;
            }
            g.missing += 1;
        }
        g.enemies.shrinkRetainingCapacity(kept);
        kept = 0;
        for (g.sparks.items) |s| {
            if (s.life <= 1) continue;
            g.sparks.items[kept] = s;
            g.sparks.items[kept].life -= 1;
            kept += 1;
        }
        g.sparks.shrinkRetainingCapacity(kept);
        g.hero.go();
        move(g.enemies.items);
        move(g.shots.items);
        move(g.sparks.items);
    }
    fn sum(g: *GamePlain) void {
        for (g.enemies.items) |e| add(&.{ e.x, e.y, e.vx, e.vy, e.hp });
        addAll(g.shots.items);
        addAll(g.sparks.items);
        add(&.{ count(g.score), count(g.hurt) });
    }
};

/// The enemies' places in the order of their cells, so that a search reads them from one stretch of memory.
const Grid = struct {
    start: []u32,
    cell: []u32,
    items: []u32,
    x: []f32,
    y: []f32,
    fn init() !Grid {
        return .{
            .start = try gpa.alloc(u32, ACROSS * DOWN + 1),
            .cell = try gpa.alloc(u32, ENEMIES),
            .items = try gpa.alloc(u32, ENEMIES),
            // Three more, so that four can be read at the end.
            .x = try filled(ENEMIES + 3, 0),
            .y = try filled(ENEMIES + 3, 0),
        };
    }
    fn build(g: *Grid, xs: []const f32, ys: []const f32) void {
        @memset(g.start, 0);
        for (xs, ys, g.cell) |x, y, *cell| {
            cell.* = @intCast(cellAt(x, y));
            g.start[cell.*] += 1;
        }
        var n: u32 = 0;
        for (g.start) |*first| {
            n += first.*;
            first.* = n;
        }
        var i: u32 = ENEMIES;
        while (i > 0) {
            i -= 1;
            const first = &g.start[g.cell[i]];
            first.* -= 1;
            g.items[first.*] = i;
            g.x[first.*] = xs[i];
            g.y[first.*] = ys[i];
        }
    }
    /// Gives a place in `items` and four bits, one for each of the four things there that are within reach.
    const Near = struct {
        g: *const Grid,
        x: F4,
        y: F4,
        reach: F4,
        columns: Cells,
        row: usize,
        last: usize,
        i: usize = 0,
        to: usize = 0,
        inline fn next(n: *Near) ?struct { usize, u4 } {
            while (n.i >= n.to) {
                if (n.row >= n.last) return null;
                n.i = n.g.start[n.row * ACROSS + n.columns.from];
                n.to = n.g.start[n.row * ACROSS + n.columns.to];
                n.row += 1;
            }
            const i = n.i;
            const dx = @as(F4, n.g.x[i..][0..4].*) - n.x;
            const dy = @as(F4, n.g.y[i..][0..4].*) - n.y;
            const bits: u4 = @bitCast(dx * dx + dy * dy < n.reach);
            const left = n.to - i;
            const real: u4 = if (left < 4) (@as(u4, 1) << @intCast(left)) - 1 else 15;
            n.i += 4;
            return .{ i, bits & real };
        }
    };
    inline fn near(g: *const Grid, x: f32, y: f32, within: f32) Near {
        const rows: Cells = .of(y, within, DOWN);
        const columns: Cells = .of(x, within, ACROSS);
        const last = if (columns.from < columns.to) rows.to else rows.from;
        return .{ .g = g, .x = all(x), .y = all(y), .reach = all(within * within), .columns = columns, .row = rows.from, .last = last };
    }
};
/// Things that fly in a line until their time is up.
const Flying = struct {
    c: Columns = .{},
    life: std.ArrayList(i32) = .empty,
    fn push(f: *Flying, x: f32, y: f32, vx: f32, vy: f32, life: i32) !void {
        try f.c.push(x, y, vx, vy);
        try f.life.append(gpa, life);
    }
    fn age(f: *Flying, game: ?*GameTuned) void {
        var i: usize = 0;
        while (i < f.life.items.len) {
            f.life.items[i] -= 1;
            const hit = if (game) |g| g.hits(f.c.x.items[i], f.c.y.items[i]) else false;
            if (!hit and f.life.items[i] > 0) {
                i += 1;
                continue;
            }
            f.c.remove(i);
            _ = f.life.swapRemove(i);
        }
    }
};

const GameTuned = struct {
    dice: Dice = .{},
    hero: Hero = .{},
    missing: usize = ENEMIES,
    score: u32 = 0,
    hurt: u32 = 0,
    enemies: Columns = .{},
    hp: std.ArrayList(f32) = .empty,
    speed: std.ArrayList(f32) = .empty,
    dead: std.ArrayList(usize) = .empty,
    shots: Flying = .{},
    sparks: Flying = .{},
    pace: []f32,
    grid: Grid,
    fn init() !GameTuned {
        return .{ .pace = try filled(ENEMIES, 0), .grid = try .init() };
    }
    fn hits(g: *GameTuned, x: f32, y: f32) bool {
        var hit = false;
        var near = g.grid.near(x, y, 8);
        while (near.next()) |found| {
            var bits = found[1];
            hit = hit or bits != 0;
            while (bits != 0) : (bits &= bits - 1) g.hp.items[g.grid.items[found[0] + @ctz(bits)]] -= 1;
        }
        return hit;
    }
    fn frame(g: *GameTuned) !void {
        // There are ENEMIES again after this, a multiple of four.
        for (0..g.missing) |_| {
            g.dice.roll();
            try g.enemies.push(g.dice.x(), g.dice.y(), 0, 0);
            try g.hp.append(gpa, 3);
            try g.speed.append(gpa, 60);
        }
        g.hero.turn();
        g.grid.build(g.enemies.x.items, g.enemies.y.items);
        // In the order of the grid, where one search needs the same cells as the last.
        for (g.grid.items, g.grid.x[0..ENEMIES], g.grid.y[0..ENEMIES]) |i, x, y| {
            var crowd: u32 = 0;
            var near = g.grid.near(x, y, 16);
            while (near.next()) |found| crowd += ([16]u8{ 0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4 })[found[1]];
            g.pace[i] = g.speed.items[i] / count(crowd);
        }
        var i: usize = 0;
        while (i < ENEMIES) : (i += 4) g.enemies.walk4(g.pace, i, all(g.hero.x), all(g.hero.y));
        for (0..100) |_| {
            g.dice.roll();
            try g.shots.push(g.hero.x, g.hero.y, g.dice.vx(), g.dice.vy(), 64 + @divFloor(g.dice.sx, 64));
        }
        g.shots.age(g);
        i = 0;
        while (i < ENEMIES) : (i += 4) {
            const dx = all(g.hero.x) - @as(F4, g.enemies.x.items[i..][0..4].*);
            const dy = all(g.hero.y) - @as(F4, g.enemies.y.items[i..][0..4].*);
            const near: u4 = @bitCast(dx * dx + dy * dy < all(144));
            const shot: u4 = @bitCast(@as(F4, g.hp.items[i..][0..4].*) <= all(0));
            var bits = near | shot;
            while (bits != 0) : (bits &= bits - 1) try g.dead.append(gpa, i + @ctz(bits));
        }
        g.missing = g.dead.items.len;
        // From the end, so that the enemy that takes the place of a dead one is alive.
        while (g.dead.pop()) |at| {
            if (g.hp.items[at] <= 0) {
                g.score += 1;
                for (0..8) |k| try g.sparks.push(g.enemies.x.items[at], g.enemies.y.items[at], Spark.vx(k), Spark.vy(k), 30);
            } else g.hurt += 1;
            g.enemies.remove(at);
            _ = g.hp.swapRemove(at);
            _ = g.speed.swapRemove(at);
        }
        g.sparks.age(null);
        g.hero.go();
        g.enemies.moveAll();
        g.shots.c.moveAll();
        g.sparks.c.moveAll();
    }
    fn sum(g: *GameTuned) void {
        const e = &g.enemies;
        for (e.x.items, e.y.items, e.vx.items, e.vy.items, g.hp.items) |x, y, vx, vy, hp| add(&.{ x, y, vx, vy, hp });
        g.shots.c.addAllOf();
        g.sparks.c.addAllOf();
        add(&.{ count(g.score), count(g.hurt) });
    }
};

pub fn main(process: std.process.Init) !void {
    io = process.io;
    gpa = process.gpa;
    const args = try process.minimal.args.toSlice(process.arena.allocator());
    const frames: usize = if (std.mem.eql(u8, args[1], "hits")) 120 else 600;
    inline for (.{
        .{ "chase", "plain", ChasePlain },   .{ "chase", "tuned", ChaseTuned },
        .{ "follow", "plain", FollowPlain }, .{ "follow", "tuned", FollowTuned },
        .{ "hits", "plain", HitsPlain },     .{ "hits", "tuned", HitsTuned },
        .{ "spray", "plain", SprayPlain },   .{ "spray", "tuned", SprayTuned },
        .{ "game", "plain", GamePlain },     .{ "game", "tuned", GameTuned },
    }) |rule| {
        if (std.mem.eql(u8, args[1], rule[0]) and std.mem.eql(u8, args[2], rule[1])) {
            var game: rule[2] = try .init();
            const t = try median(frames, &game);
            game.sum();
            std.debug.print("{d:.6} {x:0>8} {d:.3}\n", .{ t, hash, total });
        }
    }
}

// The four rules and the game in C. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
#include <emmintrin.h>
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define DT (1.0f / 60.0f)
#define PX 1536.0f
#define PY 764.0f
#define ENEMIES 10000
#define SHOTS 1000

// A list that grows. The benchmark ends when a push finds no memory.
#define List(T) struct { T* at; int n, room; }
#define push(list, ...) do { \
    if ((list)->n == (list)->room) { \
        (list)->room = (list)->room ? (list)->room * 2 : 16; \
        (list)->at = realloc((list)->at, (list)->room * sizeof *(list)->at); \
        if (!(list)->at) abort(); \
    } \
    (list)->at[(list)->n++] = __VA_ARGS__; \
} while (0)
#define drop(list, i) ((list)->at[i] = (list)->at[--(list)->n])

static int sx = 1, sy = 1;
static void roll(void) { sx = (sx * 1229 + 1) % 4096; sy = (sy * 1013 + 7) % 2039; }

static uint32_t hash;
static double total;
static void add(int n, const float* values) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) {
        uint32_t bits;
        memcpy(&bits, &values[i], 4);
        h = (h ^ bits) * 16777619u;
        total += values[i];
    }
    hash += h;
}
#define ADD(...) add(sizeof((float[]){__VA_ARGS__}) / 4, (float[]){__VA_ARGS__})

static int compare(const void* a, const void* b) {
    double x = *(const double*)a, y = *(const double*)b;
    return (x > y) - (x < y);
}
#ifdef _WIN32
#include <windows.h>
static double now(void) {
    LARGE_INTEGER count, second;
    QueryPerformanceCounter(&count);
    QueryPerformanceFrequency(&second);
    return count.QuadPart * 1000.0 / second.QuadPart;
}
#else
static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1000.0 + t.tv_nsec / 1e6;
}
#endif
// Always inlined, so that each rule gets a loop of its own.
static inline __attribute__((always_inline)) double median(int frames, void (*frame)(void)) {
    double times[600];
    int n = 0;
    for (int i = 0; i < frames; i++) {
        double start = now();
        frame();
        double t = now() - start;
        if (i >= frames / 2) times[n++] = t;
    }
    qsort(times, n, sizeof *times, compare);
    return times[n / 2];
}

// Plain: a list of structs with everything an enemy has, and the rule as a loop.

typedef struct { float x, y, vx, vy, speed, hp; int target; } Enemy;
typedef struct { float x, y, vx, vy, damage; int life; } Shot;
typedef List(Shot) Shots;

static List(Enemy) enemies;
static Shots shots, sparks;

static void place(float vy) {
    for (int i = 0; i < ENEMIES; i++) { roll(); push(&enemies, (Enemy){sx * 0.75f, sy * 0.75f, 0, vy, 30, 100, 0}); }
}
#define MOVE(list) for (int i = 0; i < (list).n; i++) { \
    (list).at[i].x += (list).at[i].vx * DT; \
    (list).at[i].y += (list).at[i].vy * DT; \
}
#define ADD_ALL(list) for (int i = 0; i < (list).n; i++) ADD((list).at[i].x, (list).at[i].y, (list).at[i].vx, (list).at[i].vy)

static void walk(Enemy* e, float tx, float ty) {
    float dx = tx - e->x, dy = ty - e->y;
    float far_ = sqrtf(dx * dx + dy * dy);
    if (far_ > 4) {
        e->vx = dx / far_ * e->speed;
        e->vy = dy / far_ * e->speed;
    } else {
        e->vx = e->vy = 0;
    }
}
static void chase_frame(void) {
    for (int i = 0; i < enemies.n; i++) walk(&enemies.at[i], PX, PY);
    MOVE(enemies);
}
static double chase_plain(void) {
    place(0);
    double t = median(600, chase_frame);
    ADD_ALL(enemies);
    return t;
}
static void follow_frame(void) {
    for (int i = 0; i < enemies.n; i++) {
        Enemy* e = &enemies.at[i];
        walk(e, enemies.at[e->target].x, enemies.at[e->target].y);
    }
    MOVE(enemies);
}
static double follow_plain(void) {
    place(0);
    for (int i = 0; i < ENEMIES; i++) { roll(); enemies.at[i].target = sx * 625 / 256; }
    double t = median(600, follow_frame);
    ADD_ALL(enemies);
    return t;
}
static void hits_frame(void) {
    for (int k = 0; k < shots.n; k++) {
        Shot s = shots.at[k];
        for (int i = 0; i < enemies.n; i++) {
            float dx = enemies.at[i].x - s.x, dy = enemies.at[i].y - s.y;
            if (dx * dx + dy * dy < 64) enemies.at[i].hp -= s.damage;
        }
    }
    MOVE(enemies);
    MOVE(shots);
}
static double hits_plain(void) {
    place(15);
    for (int i = 0; i < SHOTS; i++) { roll(); push(&shots, (Shot){sx * 0.75f, sy * 0.75f, 60, 0, 1, 0}); }
    double t = median(120, hits_frame);
    for (int i = 0; i < ENEMIES; i++) ADD(enemies.at[i].x, enemies.at[i].y, enemies.at[i].hp);
    return t;
}
static void fire(float x, float y) {
    for (int i = 0; i < 100; i++) {
        roll();
        push(&shots, (Shot){x, y, (sx - 2048) * 0.125f, (sy - 1019) * 0.25f, 1, 64 + sx / 64});
    }
}
static void age(Shots* list) {
    int kept = 0;
    for (int i = 0; i < list->n; i++) {
        Shot s = list->at[i];
        if (--s.life > 0) list->at[kept++] = s;
    }
    list->n = kept;
}
static void spray_frame(void) {
    fire(PX, PY);
    age(&shots);
    MOVE(shots);
}
static double spray_plain(void) {
    double t = median(600, spray_frame);
    ADD_ALL(shots);
    return t;
}

// Tuned: one list per field, four at a time with SSE2, a grid for the hits, and dead shots swapped with the last one.

typedef List(float) Column;
typedef List(int) Numbers;
typedef struct { Column x, y, vx, vy; } Columns;

static Columns e, s;
static Column speed, hp, damage;
static Numbers target, life;

static void push4(Columns* c, float x, float y, float vx, float vy) {
    push(&c->x, x);
    push(&c->y, y);
    push(&c->vx, vx);
    push(&c->vy, vy);
}
static void drop4(Columns* c, int i) {
    drop(&c->x, i);
    drop(&c->y, i);
    drop(&c->vx, i);
    drop(&c->vy, i);
}
static void move4(Columns* c) {
    float *restrict x = c->x.at, *restrict y = c->y.at, *restrict vx = c->vx.at, *restrict vy = c->vy.at;
    __m128 dt = _mm_set1_ps(DT);
    int i = 0;
    for (; i + 4 <= c->x.n; i += 4) {
        _mm_storeu_ps(&x[i], _mm_add_ps(_mm_loadu_ps(&x[i]), _mm_mul_ps(_mm_loadu_ps(&vx[i]), dt)));
        _mm_storeu_ps(&y[i], _mm_add_ps(_mm_loadu_ps(&y[i]), _mm_mul_ps(_mm_loadu_ps(&vy[i]), dt)));
    }
    for (; i < c->x.n; i++) { x[i] += vx[i] * DT; y[i] += vy[i] * DT; }
}
// ENEMIES is a multiple of four, so there are no leftovers.
static inline void walk4(const float* pace, int i, __m128 tx, __m128 ty) {
    __m128 dx = _mm_sub_ps(tx, _mm_loadu_ps(&e.x.at[i])), dy = _mm_sub_ps(ty, _mm_loadu_ps(&e.y.at[i]));
    __m128 far_ = _mm_sqrt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)));
    __m128 moves = _mm_cmpgt_ps(far_, _mm_set1_ps(4)), v = _mm_loadu_ps(&pace[i]);
    _mm_storeu_ps(&e.vx.at[i], _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dx, far_), v)));
    _mm_storeu_ps(&e.vy.at[i], _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dy, far_), v)));
}
static void place4(float vy) {
    for (int i = 0; i < ENEMIES; i++) { roll(); push4(&e, sx * 0.75f, sy * 0.75f, 0, vy); push(&speed, 30); push(&hp, 100); }
}
static void add4(const Columns* c) {
    for (int i = 0; i < c->x.n; i++) ADD(c->x.at[i], c->y.at[i], c->vx.at[i], c->vy.at[i]);
}

static void chase_frame4(void) {
    __m128 px = _mm_set1_ps(PX), py = _mm_set1_ps(PY);
    for (int i = 0; i < ENEMIES; i += 4) walk4(speed.at, i, px, py);
    move4(&e);
}
static double chase_tuned(void) {
    place4(0);
    double t = median(600, chase_frame4);
    add4(&e);
    return t;
}
static void follow_frame4(void) {
    const float *x = e.x.at, *y = e.y.at;
    for (int i = 0; i < ENEMIES; i += 4) {
        const int* at = &target.at[i];
        walk4(speed.at, i, _mm_setr_ps(x[at[0]], x[at[1]], x[at[2]], x[at[3]]), _mm_setr_ps(y[at[0]], y[at[1]], y[at[2]], y[at[3]]));
    }
    move4(&e);
}
static double follow_tuned(void) {
    place4(0);
    for (int i = 0; i < ENEMIES; i++) { roll(); push(&target, sx * 625 / 256); }
    double t = median(600, follow_frame4);
    add4(&e);
    return t;
}

// The enemies' places in the order of their cells, so that a search reads them from one stretch of memory.
#define W 96
#define H 49
#define SIDE (1.0f / 32)
// Three more, so that four can be read at the end.
static float gx[ENEMIES + 3], gy[ENEMIES + 3];
static int start[W * H + 1], items[ENEMIES], cell[ENEMIES];

static int most(int a, int b) { return a > b ? a : b; }
static int least(int a, int b) { return a < b ? a : b; }
static inline void build(bool places) {
    memset(start, 0, sizeof start);
    for (int i = 0; i < ENEMIES; i++) start[cell[i] = (int)(e.y.at[i] * SIDE) * W + (int)(e.x.at[i] * SIDE)]++;
    for (int i = 0, n = 0; i <= W * H; i++) start[i] = n += start[i];
    for (int i = ENEMIES; i-- > 0;) {
        int at = --start[cell[i]];
        items[at] = i;
        if (!places) continue;
        gx[at] = e.x.at[i];
        gy[at] = e.y.at[i];
    }
}
// Runs its last argument with `at`, a place in items, and `bits`, one for each of the four things there within reach.
#define FIND(px, py, within, ...) do { \
    float px_ = px, py_ = py; \
    int left = most(0, (int)((px_ - within) * SIDE)), right = least(W, (int)((px_ + within) * SIDE) + 1); \
    int top = most(0, (int)((py_ - within) * SIDE)), bottom = least(H, (int)((py_ + within) * SIDE) + 1); \
    __m128 x4 = _mm_set1_ps(px_), y4 = _mm_set1_ps(py_), reach = _mm_set1_ps((float)(within * within)); \
    for (int row = top; left < right && row < bottom; row++) \
        for (int at = start[row * W + left], to = start[row * W + right]; at < to; at += 4) { \
            __m128 dx = _mm_sub_ps(_mm_loadu_ps(&gx[at]), x4), dy = _mm_sub_ps(_mm_loadu_ps(&gy[at]), y4); \
            unsigned bits = _mm_movemask_ps(_mm_cmplt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)), reach)); \
            if (to - at < 4) bits &= (1u << (to - at)) - 1; \
            __VA_ARGS__ \
        } \
} while (0)

static void hits_frame4(void) {
    build(false);
    // One at a time here, because so few enemies are around a shot that four at once are slower.
    for (int k = 0; k < SHOTS; k++) {
        float x = s.x.at[k], y = s.y.at[k];
        int left = most(0, (int)((x - 8) * SIDE)), right = least(W, (int)((x + 8) * SIDE) + 1);
        int top = most(0, (int)((y - 8) * SIDE)), bottom = least(H, (int)((y + 8) * SIDE) + 1);
        for (int row = top; left < right && row < bottom; row++)
            for (int at = start[row * W + left]; at < start[row * W + right]; at++) {
                int i = items[at];
                float dx = e.x.at[i] - x, dy = e.y.at[i] - y;
                if (dx * dx + dy * dy < 64) hp.at[i] -= damage.at[k];
            }
    }
    move4(&e);
    move4(&s);
}
static double hits_tuned(void) {
    place4(15);
    for (int i = 0; i < SHOTS; i++) { roll(); push4(&s, sx * 0.75f, sy * 0.75f, 60, 0); push(&damage, 1); }
    double t = median(120, hits_frame4);
    for (int i = 0; i < ENEMIES; i++) ADD(e.x.at[i], e.y.at[i], hp.at[i]);
    return t;
}
static void fire4(float x, float y) {
    for (int i = 0; i < 100; i++) {
        roll();
        push4(&s, x, y, (sx - 2048) * 0.125f, (sy - 1019) * 0.25f);
        push(&life, 64 + sx / 64);
    }
}
static void age4(Columns* c, Numbers* life) {
    for (int i = 0; i < life->n;) {
        if (--life->at[i] > 0) { i++; continue; }
        // The last one comes here and takes its turn next.
        drop4(c, i);
        drop(life, i);
    }
}
static void spray_frame4(void) {
    fire4(PX, PY);
    age4(&s, &life);
    move4(&s);
}
static double spray_tuned(void) {
    double t = median(600, spray_frame4);
    add4(&s);
    return t;
}

// The whole game: 10,000 enemies hunt a player who fires 100 shots a frame. See rules/game/main.noira.

static struct { float x, y, vx, vy; } hero = {PX, PY, 90, 60};
static int missing = ENEMIES, score, hurt;
static Numbers grid[W * H];

static void turn(void) {
    if (hero.x > 2400) hero.vx = -90;
    if (hero.x < 600) hero.vx = 90;
    if (hero.y > 1100) hero.vy = -60;
    if (hero.y < 400) hero.vy = 60;
}
static void go(void) { hero.x += hero.vx * DT; hero.y += hero.vy * DT; }

// Runs its last argument for each enemy in the cells around a place, as `other`.
#define AROUND(px, py, within, ...) do { \
    int left = most(0, (int)((px - within) * SIDE)), right = least(W, (int)((px + within) * SIDE) + 1); \
    int top = most(0, (int)((py - within) * SIDE)), bottom = least(H, (int)((py + within) * SIDE) + 1); \
    for (int row = top; row < bottom; row++) \
        for (int column = left; column < right; column++) \
            for (int k = 0; k < grid[row * W + column].n; k++) { \
                Enemy* other = &enemies.at[grid[row * W + column].at[k]]; \
                float dx = other->x - px, dy = other->y - py; \
                if (dx * dx + dy * dy < within * within) { __VA_ARGS__ } \
            } \
} while (0)

static void game_frame(void) {
    for (int i = 0; i < missing; i++) { roll(); push(&enemies, (Enemy){sx * 0.75f, sy * 0.75f, 0, 0, 60, 3, 0}); }
    missing = 0;
    turn();
    for (int i = 0; i < W * H; i++) grid[i].n = 0;
    for (int i = 0; i < enemies.n; i++) push(&grid[(int)(enemies.at[i].y * SIDE) * W + (int)(enemies.at[i].x * SIDE)], i);
    for (int i = 0; i < enemies.n; i++) {
        Enemy* e = &enemies.at[i];
        int crowd = 0;
        AROUND(e->x, e->y, 16, crowd++;);
        float dx = hero.x - e->x, dy = hero.y - e->y;
        float far_ = sqrtf(dx * dx + dy * dy), pace = e->speed / crowd;
        e->vx = far_ > 4 ? dx / far_ * pace : 0;
        e->vy = far_ > 4 ? dy / far_ * pace : 0;
    }
    fire(hero.x, hero.y);
    int kept = 0;
    for (int i = 0; i < shots.n; i++) {
        Shot s = shots.at[i];
        bool hit = false;
        AROUND(s.x, s.y, 8, other->hp -= s.damage; hit = true;);
        if (--s.life > 0 && !hit) shots.at[kept++] = s;
    }
    shots.n = kept;
    kept = 0;
    for (int i = 0; i < enemies.n; i++) {
        Enemy e = enemies.at[i];
        float dx = hero.x - e.x, dy = hero.y - e.y;
        if (e.hp <= 0) {
            score++;
            for (int k = 0; k < 8; k++) push(&sparks, (Shot){e.x, e.y, k / 2 * 40.0f - 60, k % 2 * 100.0f - 50, 0, 30});
        } else if (dx * dx + dy * dy < 144) {
            hurt++;
        } else {
            enemies.at[kept++] = e;
            continue;
        }
        missing++;
    }
    enemies.n = kept;
    age(&sparks);
    go();
    MOVE(enemies);
    MOVE(shots);
    MOVE(sparks);
}
static double game_plain(void) {
    double t = median(600, game_frame);
    for (int i = 0; i < enemies.n; i++) {
        Enemy* e = &enemies.at[i];
        ADD(e->x, e->y, e->vx, e->vy, e->hp);
    }
    ADD_ALL(shots);
    ADD_ALL(sparks);
    ADD(score, hurt);
    return t;
}

static float pace[ENEMIES];
static Numbers dead, spark_life;
static Columns sp;

static void game_frame4(void) {
    // How many of four bits are set.
    static const int COUNT[16] = {0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4};
    // There are ENEMIES again after this, a multiple of four.
    for (int i = 0; i < missing; i++) { roll(); push4(&e, sx * 0.75f, sy * 0.75f, 0, 0); push(&hp, 3); push(&speed, 60); }
    turn();
    build(true);
    // In the order of the grid, where one search needs the same cells as the last.
    for (int k = 0; k < ENEMIES; k++) {
        int crowd = 0;
        FIND(gx[k], gy[k], 16, crowd += COUNT[bits];);
        pace[items[k]] = speed.at[items[k]] / crowd;
    }
    __m128 px = _mm_set1_ps(hero.x), py = _mm_set1_ps(hero.y);
    for (int i = 0; i < ENEMIES; i += 4) walk4(pace, i, px, py);
    fire4(hero.x, hero.y);
    for (int i = 0; i < life.n;) {
        unsigned hit = 0;
        FIND(s.x.at[i], s.y.at[i], 8, hit |= bits; for (; bits; bits &= bits - 1) hp.at[items[at + __builtin_ctz(bits)]] -= 1;);
        if (--life.at[i] > 0 && !hit) { i++; continue; }
        drop4(&s, i);
        drop(&life, i);
    }
    for (int i = 0; i < ENEMIES; i += 4) {
        __m128 dx = _mm_sub_ps(px, _mm_loadu_ps(&e.x.at[i])), dy = _mm_sub_ps(py, _mm_loadu_ps(&e.y.at[i]));
        __m128 near4 = _mm_cmplt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)), _mm_set1_ps(144));
        unsigned bits = _mm_movemask_ps(_mm_or_ps(near4, _mm_cmple_ps(_mm_loadu_ps(&hp.at[i]), _mm_setzero_ps())));
        for (; bits; bits &= bits - 1) push(&dead, i + __builtin_ctz(bits));
    }
    missing = dead.n;
    // From the end, so that the enemy that takes the place of a dead one is alive.
    while (dead.n) {
        int i = dead.at[--dead.n];
        if (hp.at[i] <= 0) {
            score++;
            for (int k = 0; k < 8; k++) {
                push4(&sp, e.x.at[i], e.y.at[i], k / 2 * 40.0f - 60, k % 2 * 100.0f - 50);
                push(&spark_life, 30);
            }
        } else {
            hurt++;
        }
        drop4(&e, i);
        drop(&hp, i);
        drop(&speed, i);
    }
    age4(&sp, &spark_life);
    go();
    move4(&e);
    move4(&s);
    move4(&sp);
}
static double game_tuned(void) {
    double t = median(600, game_frame4);
    for (int i = 0; i < hp.n; i++) ADD(e.x.at[i], e.y.at[i], e.vx.at[i], e.vy.at[i], hp.at[i]);
    add4(&s);
    add4(&sp);
    ADD(score, hurt);
    return t;
}

int main(int count, char** args) {
    struct { const char* rule; double (*run[2])(void); } rules[] = {
        {"chase", {chase_plain, chase_tuned}},
        {"follow", {follow_plain, follow_tuned}},
        {"hits", {hits_plain, hits_tuned}},
        {"spray", {spray_plain, spray_tuned}},
        {"game", {game_plain, game_tuned}},
    };
    for (int i = 0; count > 2 && i < 5; i++)
        if (!strcmp(args[1], rules[i].rule)) {
            double t = rules[i].run[!strcmp(args[2], "tuned")]();
            printf("%.6f %08x %.3f\n", t, hash, total);
            return 0;
        }
    return 2;
}

// The four rules and the game in C++. Usage: bench <rule> <plain|tuned>. See ../README.md for what every version must do.
#include <algorithm>
#include <bit>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>
#include <emmintrin.h>

const float DT = 1.0f / 60.0f;
const float PX = 1536, PY = 764;
const int ENEMIES = 10000, SHOTS = 1000;

struct Dice {
    int sx = 1, sy = 1;
    void roll() { sx = (sx * 1229 + 1) % 4096; sy = (sy * 1013 + 7) % 2039; }
};

struct Sum {
    uint32_t hash = 0;
    double total = 0;
    void add(std::initializer_list<float> values) {
        uint32_t h = 2166136261u;
        for (float v : values) {
            uint32_t bits;
            memcpy(&bits, &v, 4);
            h = (h ^ bits) * 16777619u;
            total += v;
        }
        hash += h;
    }
};

template <class Frame> double median(int frames, Frame frame) {
    std::vector<double> times;
    for (int i = 0; i < frames; i++) {
        auto start = std::chrono::steady_clock::now();
        frame();
        std::chrono::duration<double, std::milli> t = std::chrono::steady_clock::now() - start;
        if (i >= frames / 2) times.push_back(t.count());
    }
    std::sort(times.begin(), times.end());
    return times[times.size() / 2];
}

// Plain: a list of structs with everything an enemy has, and the rule as a loop.

struct Enemy { float x, y, vx, vy, speed, hp; int target; };
struct Shot { float x, y, vx, vy, damage; int life; };

std::vector<Enemy> enemies(Dice& dice) {
    std::vector<Enemy> list;
    for (int i = 0; i < ENEMIES; i++) {
        dice.roll();
        list.push_back({dice.sx * 0.75f, dice.sy * 0.75f, 0, 0, 30, 100, 0});
    }
    return list;
}
template <class T> void move(std::vector<T>& things) {
    for (auto& t : things) { t.x += t.vx * DT; t.y += t.vy * DT; }
}
void walk(Enemy& e, float tx, float ty) {
    float dx = tx - e.x, dy = ty - e.y;
    float far_ = std::sqrt(dx * dx + dy * dy);
    if (far_ > 4) {
        e.vx = dx / far_ * e.speed;
        e.vy = dy / far_ * e.speed;
    } else {
        e.vx = e.vy = 0;
    }
}

double chase_plain(int frames, Sum& sum) {
    Dice dice;
    auto list = enemies(dice);
    double t = median(frames, [&] {
        for (auto& e : list) walk(e, PX, PY);
        move(list);
    });
    for (auto& e : list) sum.add({e.x, e.y, e.vx, e.vy});
    return t;
}
double follow_plain(int frames, Sum& sum) {
    Dice dice;
    auto list = enemies(dice);
    for (auto& e : list) { dice.roll(); e.target = dice.sx * 625 / 256; }
    double t = median(frames, [&] {
        for (auto& e : list) walk(e, list[e.target].x, list[e.target].y);
        move(list);
    });
    for (auto& e : list) sum.add({e.x, e.y, e.vx, e.vy});
    return t;
}
double hits_plain(int frames, Sum& sum) {
    Dice dice;
    auto list = enemies(dice);
    for (auto& e : list) e.vy = 15;
    std::vector<Shot> shots;
    for (int i = 0; i < SHOTS; i++) { dice.roll(); shots.push_back({dice.sx * 0.75f, dice.sy * 0.75f, 60, 0, 1, 0}); }
    double t = median(frames, [&] {
        for (auto& s : shots)
            for (auto& e : list) {
                float dx = e.x - s.x, dy = e.y - s.y;
                if (dx * dx + dy * dy < 64) e.hp -= s.damage;
            }
        move(list);
        move(shots);
    });
    for (auto& e : list) sum.add({e.x, e.y, e.hp});
    return t;
}
double spray_plain(int frames, Sum& sum) {
    Dice dice;
    std::vector<Shot> shots;
    double t = median(frames, [&] {
        for (int i = 0; i < 100; i++) {
            dice.roll();
            shots.push_back({PX, PY, (dice.sx - 2048) * 0.125f, (dice.sy - 1019) * 0.25f, 1, 64 + dice.sx / 64});
        }
        std::erase_if(shots, [](Shot& s) { return --s.life <= 0; });
        move(shots);
    });
    for (auto& s : shots) sum.add({s.x, s.y, s.vx, s.vy});
    return t;
}

// Tuned: one array per field, four at a time with SSE2, a grid for the hits, and dead shots swapped with the last one.

using Column = std::vector<float>;

struct Columns {
    Column x, y, vx, vy;
    void push(float px, float py, float pvx, float pvy) {
        x.push_back(px); y.push_back(py); vx.push_back(pvx); vy.push_back(pvy);
    }
    void move() {
        size_t n = x.size(), i = 0;
        __m128 dt = _mm_set1_ps(DT);
        for (; i + 4 <= n; i += 4) {
            _mm_storeu_ps(&x[i], _mm_add_ps(_mm_loadu_ps(&x[i]), _mm_mul_ps(_mm_loadu_ps(&vx[i]), dt)));
            _mm_storeu_ps(&y[i], _mm_add_ps(_mm_loadu_ps(&y[i]), _mm_mul_ps(_mm_loadu_ps(&vy[i]), dt)));
        }
        for (; i < n; i++) { x[i] += vx[i] * DT; y[i] += vy[i] * DT; }
    }
};
// ENEMIES is a multiple of four, so there are no leftovers.
void walk4(Columns& c, const Column& speed, size_t i, __m128 tx, __m128 ty) {
    __m128 dx = _mm_sub_ps(tx, _mm_loadu_ps(&c.x[i])), dy = _mm_sub_ps(ty, _mm_loadu_ps(&c.y[i]));
    __m128 far_ = _mm_sqrt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)));
    __m128 moves = _mm_cmpgt_ps(far_, _mm_set1_ps(4)), s = _mm_loadu_ps(&speed[i]);
    _mm_storeu_ps(&c.vx[i], _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dx, far_), s)));
    _mm_storeu_ps(&c.vy[i], _mm_and_ps(moves, _mm_mul_ps(_mm_div_ps(dy, far_), s)));
}
Columns enemy_columns(Dice& dice, float vy) {
    Columns c;
    for (int i = 0; i < ENEMIES; i++) { dice.roll(); c.push(dice.sx * 0.75f, dice.sy * 0.75f, 0, vy); }
    return c;
}

double chase_tuned(int frames, Sum& sum) {
    Dice dice;
    auto c = enemy_columns(dice, 0);
    Column speed(ENEMIES, 30);
    double t = median(frames, [&] {
        __m128 px = _mm_set1_ps(PX), py = _mm_set1_ps(PY);
        for (int i = 0; i < ENEMIES; i += 4) walk4(c, speed, i, px, py);
        c.move();
    });
    for (int i = 0; i < ENEMIES; i++) sum.add({c.x[i], c.y[i], c.vx[i], c.vy[i]});
    return t;
}
double follow_tuned(int frames, Sum& sum) {
    Dice dice;
    auto c = enemy_columns(dice, 0);
    Column speed(ENEMIES, 30);
    std::vector<int> target;
    for (int i = 0; i < ENEMIES; i++) { dice.roll(); target.push_back(dice.sx * 625 / 256); }
    double t = median(frames, [&] {
        for (int i = 0; i < ENEMIES; i += 4) {
            const int* at = &target[i];
            walk4(c, speed, i, _mm_setr_ps(c.x[at[0]], c.x[at[1]], c.x[at[2]], c.x[at[3]]),
                  _mm_setr_ps(c.y[at[0]], c.y[at[1]], c.y[at[2]], c.y[at[3]]));
        }
        c.move();
    });
    for (int i = 0; i < ENEMIES; i++) sum.add({c.x[i], c.y[i], c.vx[i], c.vy[i]});
    return t;
}
double hits_tuned(int frames, Sum& sum) {
    const int W = 100, H = 50;
    const float SIDE = 1.0f / 32;
    Dice dice;
    auto c = enemy_columns(dice, 15);
    Column hp(ENEMIES, 100);
    Columns s;
    for (int i = 0; i < SHOTS; i++) { dice.roll(); s.push(dice.sx * 0.75f, dice.sy * 0.75f, 60, 0); }
    Column damage(SHOTS, 1);
    std::vector<int> start(W * H + 1), items(ENEMIES), cell(ENEMIES);
    double t = median(frames, [&] {
        std::fill(start.begin(), start.end(), 0);
        for (int i = 0; i < ENEMIES; i++) start[cell[i] = int(c.y[i] * SIDE) * W + int(c.x[i] * SIDE)]++;
        for (int i = 0, n = 0; i <= W * H; i++) start[i] = n += start[i];
        for (int i = ENEMIES; i-- > 0;) items[--start[cell[i]]] = i;
        for (int k = 0; k < SHOTS; k++) {
            float x = s.x[k], y = s.y[k];
            int left = std::max(0, int((x - 8) * SIDE)), right = std::min(W - 1, int((x + 8) * SIDE));
            int top = std::max(0, int((y - 8) * SIDE)), bottom = std::min(H - 1, int((y + 8) * SIDE));
            for (int row = top; row <= bottom; row++)
                for (int j = start[row * W + left]; j < start[row * W + right + 1]; j++) {
                    int i = items[j];
                    float dx = c.x[i] - x, dy = c.y[i] - y;
                    if (dx * dx + dy * dy < 64) hp[i] -= damage[k];
                }
        }
        c.move();
        s.move();
    });
    for (int i = 0; i < ENEMIES; i++) sum.add({c.x[i], c.y[i], hp[i]});
    return t;
}
double spray_tuned(int frames, Sum& sum) {
    Dice dice;
    Columns c;
    std::vector<int> life;
    double t = median(frames, [&] {
        for (int i = 0; i < 100; i++) {
            dice.roll();
            c.push(PX, PY, (dice.sx - 2048) * 0.125f, (dice.sy - 1019) * 0.25f);
            life.push_back(64 + dice.sx / 64);
        }
        for (size_t i = 0; i < life.size();) {
            if (--life[i] > 0) { i++; continue; }
            // The last one comes here and takes its turn next.
            for (Column* column : {&c.x, &c.y, &c.vx, &c.vy}) { (*column)[i] = column->back(); column->pop_back(); }
            life[i] = life.back();
            life.pop_back();
        }
        c.move();
    });
    for (size_t i = 0; i < life.size(); i++) sum.add({c.x[i], c.y[i], c.vx[i], c.vy[i]});
    return t;
}

// The whole game: 10,000 enemies hunt a player who fires 100 shots a frame. See rules/game/main.noira.

const int W = 96, H = 48;
const float SIDE = 1.0f / 32;

struct Hero {
    float x = PX, y = PY, vx = 90, vy = 60;
    void turn() {
        if (x > 2400) vx = -90;
        if (x < 600) vx = 90;
        if (y > 1100) vy = -60;
        if (y < 400) vy = 60;
    }
    void move() { x += vx * DT; y += vy * DT; }
};
// The cells of the grid, along one side, that something within reach can be in. Empty when it's off the map.
struct Cells { int from, to; };
Cells cells(float at, float within, int end) {
    return {std::max(0, int((at - within) * SIDE)), std::min(end, int((at + within) * SIDE) + 1)};
}

double game_plain(int frames, Sum& sum) {
    Dice dice;
    Hero hero;
    int missing = ENEMIES, score = 0, hurt = 0;
    std::vector<Enemy> enemies;
    std::vector<Shot> shots, sparks;
    std::vector<std::vector<int>> grid(W * H);
    double t = median(frames, [&] {
        for (int i = 0; i < missing; i++) {
            dice.roll();
            enemies.push_back({dice.sx * 0.75f, dice.sy * 0.75f, 0, 0, 60, 3, 0});
        }
        missing = 0;
        hero.turn();
        for (auto& cell : grid) cell.clear();
        for (int i = 0; i < int(enemies.size()); i++) grid[int(enemies[i].y * SIDE) * W + int(enemies[i].x * SIDE)].push_back(i);
        for (auto& e : enemies) {
            int crowd = 0;
            Cells rows = cells(e.y, 16, H), columns = cells(e.x, 16, W);
            for (int row = rows.from; row < rows.to; row++)
                for (int column = columns.from; column < columns.to; column++)
                    for (int other : grid[row * W + column]) {
                        float dx = enemies[other].x - e.x, dy = enemies[other].y - e.y;
                        if (dx * dx + dy * dy < 256) crowd++;
                    }
            float dx = hero.x - e.x, dy = hero.y - e.y;
            float far_ = std::sqrt(dx * dx + dy * dy), speed = e.speed / crowd;
            e.vx = far_ > 4 ? dx / far_ * speed : 0;
            e.vy = far_ > 4 ? dy / far_ * speed : 0;
        }
        for (int i = 0; i < 100; i++) {
            dice.roll();
            shots.push_back({hero.x, hero.y, (dice.sx - 2048) * 0.125f, (dice.sy - 1019) * 0.25f, 1, 64 + dice.sx / 64});
        }
        std::erase_if(shots, [&](Shot& s) {
            bool hit = false;
            Cells rows = cells(s.y, 8, H), columns = cells(s.x, 8, W);
            for (int row = rows.from; row < rows.to; row++)
                for (int column = columns.from; column < columns.to; column++)
                    for (int i : grid[row * W + column]) {
                        float dx = enemies[i].x - s.x, dy = enemies[i].y - s.y;
                        if (dx * dx + dy * dy < 64) {
                            enemies[i].hp -= s.damage;
                            hit = true;
                        }
                    }
            return --s.life <= 0 || hit;
        });
        std::erase_if(enemies, [&](Enemy& e) {
            float dx = hero.x - e.x, dy = hero.y - e.y;
            if (e.hp <= 0) {
                score++;
                for (int i = 0; i < 8; i++) sparks.push_back({e.x, e.y, i / 2 * 40.0f - 60, i % 2 * 100.0f - 50, 0, 30});
            } else if (dx * dx + dy * dy < 144) {
                hurt++;
            } else {
                return false;
            }
            missing++;
            return true;
        });
        std::erase_if(sparks, [](Shot& s) { return --s.life <= 0; });
        hero.move();
        move(enemies);
        move(shots);
        move(sparks);
    });
    for (auto& e : enemies) sum.add({e.x, e.y, e.vx, e.vy, e.hp});
    for (auto* list : {&shots, &sparks})
        for (auto& s : *list) sum.add({s.x, s.y, s.vx, s.vy});
    sum.add({float(score), float(hurt)});
    return t;
}

void drop(Column& column, size_t i) {
    column[i] = column.back();
    column.pop_back();
}
void drop(Columns& c, size_t i) {
    for (Column* column : {&c.x, &c.y, &c.vx, &c.vy}) drop(*column, i);
}
int first_bit(unsigned bits) { return std::countr_zero(bits); }

// The enemies' places in the order of their cells, so that a search reads them from one stretch of memory.
struct Grid {
    std::vector<int> start = std::vector<int>(W * H + 1), cell, items;
    Column x, y;
    void build(const Columns& c) {
        size_t n = c.x.size();
        cell.resize(n);
        items.resize(n);
        // Three more, so that four can be read at the end.
        x.resize(n + 3);
        y.resize(n + 3);
        std::fill(start.begin(), start.end(), 0);
        for (size_t i = 0; i < n; i++) start[cell[i] = int(c.y[i] * SIDE) * W + int(c.x[i] * SIDE)]++;
        for (int i = 0, sum = 0; i <= W * H; i++) start[i] = sum += start[i];
        for (size_t i = n; i-- > 0;) {
            int at = --start[cell[i]];
            items[at] = int(i);
            x[at] = c.x[i];
            y[at] = c.y[i];
        }
    }
    // Calls found with a place in items and four bits, one for each of the four things there that are within reach.
    template <class Found> void near_(float px, float py, float within, Found found) const {
        Cells rows = cells(py, within, H), columns = cells(px, within, W);
        if (columns.from >= columns.to) return;
        __m128 x4 = _mm_set1_ps(px), y4 = _mm_set1_ps(py), reach = _mm_set1_ps(within * within);
        for (int row = rows.from; row < rows.to; row++) {
            int to = start[row * W + columns.to];
            for (int i = start[row * W + columns.from]; i < to; i += 4) {
                __m128 dx = _mm_sub_ps(_mm_loadu_ps(&x[i]), x4), dy = _mm_sub_ps(_mm_loadu_ps(&y[i]), y4);
                __m128 far_ = _mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy));
                unsigned real = to - i < 4 ? (1u << (to - i)) - 1 : 15;
                found(i, unsigned(_mm_movemask_ps(_mm_cmplt_ps(far_, reach))) & real);
            }
        }
    }
};
// Things that fly in a line until their time is up.
struct Flying {
    Columns c;
    std::vector<int> life;
    void push(float x, float y, float vx, float vy, int time) {
        c.push(x, y, vx, vy);
        life.push_back(time);
    }
    template <class Keep> void age(Keep keep) {
        for (size_t i = 0; i < life.size();) {
            life[i]--;
            if (keep(c.x[i], c.y[i]) && life[i] > 0) { i++; continue; }
            drop(c, i);
            life[i] = life.back();
            life.pop_back();
        }
    }
};

double game_tuned(int frames, Sum& sum) {
    // How many of four bits are set.
    const int COUNT[16] = {0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4};
    Dice dice;
    Hero hero;
    int missing = ENEMIES, score = 0, hurt = 0;
    Columns enemies;
    Column hp, speed, pace(ENEMIES);
    std::vector<int> dead;
    Flying shots, sparks;
    Grid grid;
    double t = median(frames, [&] {
        // There are ENEMIES again after this, a multiple of four.
        for (int i = 0; i < missing; i++) {
            dice.roll();
            enemies.push(dice.sx * 0.75f, dice.sy * 0.75f, 0, 0);
            hp.push_back(3);
            speed.push_back(60);
        }
        hero.turn();
        grid.build(enemies);
        // In the order of the grid, where one search needs the same cells as the last.
        for (int at = 0; at < ENEMIES; at++) {
            int crowd = 0, i = grid.items[at];
            grid.near_(grid.x[at], grid.y[at], 16, [&](int, unsigned bits) { crowd += COUNT[bits]; });
            pace[i] = speed[i] / crowd;
        }
        __m128 px = _mm_set1_ps(hero.x), py = _mm_set1_ps(hero.y);
        for (int i = 0; i < ENEMIES; i += 4) walk4(enemies, pace, i, px, py);
        for (int i = 0; i < 100; i++) {
            dice.roll();
            shots.push(hero.x, hero.y, (dice.sx - 2048) * 0.125f, (dice.sy - 1019) * 0.25f, 64 + dice.sx / 64);
        }
        shots.age([&](float x, float y) {
            bool hit = false;
            grid.near_(x, y, 8, [&](int at, unsigned bits) {
                hit |= bits != 0;
                for (; bits; bits &= bits - 1) hp[grid.items[at + first_bit(bits)]] -= 1;
            });
            return !hit;
        });
        for (int i = 0; i < ENEMIES; i += 4) {
            __m128 dx = _mm_sub_ps(px, _mm_loadu_ps(&enemies.x[i])), dy = _mm_sub_ps(py, _mm_loadu_ps(&enemies.y[i]));
            __m128 near4 = _mm_cmplt_ps(_mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy)), _mm_set1_ps(144));
            __m128 shot = _mm_cmple_ps(_mm_loadu_ps(&hp[i]), _mm_setzero_ps());
            for (unsigned bits = _mm_movemask_ps(_mm_or_ps(near4, shot)); bits; bits &= bits - 1) dead.push_back(i + first_bit(bits));
        }
        missing = int(dead.size());
        // From the end, so that the enemy that takes the place of a dead one is alive.
        for (; !dead.empty(); dead.pop_back()) {
            int i = dead.back();
            if (hp[i] <= 0) {
                score++;
                for (int k = 0; k < 8; k++) sparks.push(enemies.x[i], enemies.y[i], k / 2 * 40.0f - 60, k % 2 * 100.0f - 50, 30);
            } else {
                hurt++;
            }
            drop(enemies, i);
            drop(hp, i);
            drop(speed, i);
        }
        sparks.age([](float, float) { return true; });
        hero.move();
        enemies.move();
        shots.c.move();
        sparks.c.move();
    });
    for (size_t i = 0; i < hp.size(); i++) sum.add({enemies.x[i], enemies.y[i], enemies.vx[i], enemies.vy[i], hp[i]});
    for (auto* f : {&shots, &sparks})
        for (size_t i = 0; i < f->life.size(); i++) sum.add({f->c.x[i], f->c.y[i], f->c.vx[i], f->c.vy[i]});
    sum.add({float(score), float(hurt)});
    return t;
}

int main(int count, char** args) {
    std::string rule = count > 2 ? args[1] : "", style = count > 2 ? args[2] : "";
    bool tuned = style == "tuned";
    Sum sum;
    double t;
    if (rule == "chase") t = (tuned ? chase_tuned : chase_plain)(600, sum);
    else if (rule == "follow") t = (tuned ? follow_tuned : follow_plain)(600, sum);
    else if (rule == "hits") t = (tuned ? hits_tuned : hits_plain)(120, sum);
    else if (rule == "spray") t = (tuned ? spray_tuned : spray_plain)(600, sum);
    else if (rule == "game") t = (tuned ? game_tuned : game_plain)(600, sum);
    else return 2;
    printf("%.6f %08x %.3f\n", t, sum.hash, sum.total);
}


// What a game needs when it runs without NoirEngine.

use std::collections::HashSet;

impl World {
    #[cold]
    fn missing(&self, pos: Pos, thing: Thing, component: usize) -> Error {
        let name = SCENE.get((thing.0 as usize).wrapping_sub(1)).copied();
        missing(pos, name, thing.here(self), COMPONENTS[component])
    }
    fn gone(&mut self, _: Thing) {}
    fn frame(&self) -> u32 {
        self.frame
    }
    fn between(&mut self, min: f32, max: f32) -> f32 {
        self.random.between(min, max)
    }
    fn below(&mut self, count: usize) -> usize {
        self.random.below(count)
    }
    fn held(&self, action: &str) -> bool {
        self.held.contains(action)
    }
    fn pressed(&self, action: &str) -> bool {
        self.pressed.contains(action)
    }
    fn play(&mut self, _sound: &str, _volume: f32) {}

    /// Steers what has a `Move`, by the actions that are held.
    fn steer(&mut self) {
        let rows = if USED[MOVE] { self.ids.len() } else { 0 };
        for row in 0..rows {
            if bit(&self.has[MOVE], row) {
                let push = |action: &Text| f32::from(u8::from(self.held.contains(&**action)));
                let (x, y) = (
                    push(&self.c6_right[row]) - push(&self.c6_left[row]),
                    push(&self.c6_down[row]) - push(&self.c6_up[row]),
                );
                mark(&mut self.has[VELOCITY], row);
                self.c1_x[row] = x * self.c6_speed[row];
                self.c1_y[row] = y * self.c6_speed[row];
            }
        }
    }
    /// Slows down what would leave its `Clamp`, then moves everything.
    fn motion(&mut self) {
        self.all_moved();
        let (rows, dt) = (self.ids.len(), F::all(DT));
        for start in (0..rows).step_by(LANES) {
            if start + LANES <= rows && (!USED[CLAMP] || lane_bits(&self.has[CLAMP], start) == 0) {
                let moving = M::of(lane_bits(&self.has[POSITION], start) & lane_bits(&self.has[VELOCITY], start));
                let (x, y) = (F::load(&self.c0_x, start), F::load(&self.c0_y, start));
                let (vx, vy) = (F::load(&self.c1_x, start), F::load(&self.c1_y, start));
                moving.pick(x + vx * dt, x).store(&mut self.c0_x, start);
                moving.pick(y + vy * dt, y).store(&mut self.c0_y, start);
            } else {
                self.move_rows(start..rows.min(start + LANES));
            }
        }
    }
    fn move_rows(&mut self, rows: std::ops::Range<usize>) {
        for row in rows {
            if bit(&self.has[POSITION], row) && bit(&self.has[VELOCITY], row) {
                if bit(&self.has[CLAMP], row) {
                    self.c1_x[row] = clamp(self.c0_x[row], self.c1_x[row], self.c7_min_x[row], self.c7_max_x[row]);
                    self.c1_y[row] = clamp(self.c0_y[row], self.c1_y[row], self.c7_min_y[row], self.c7_max_y[row]);
                }
                self.c0_x[row] += self.c1_x[row] * DT;
                self.c0_y[row] += self.c1_y[row] * DT;
            }
        }
    }
}

impl World {
    fn play_frame(&mut self, input: &[&str]) -> Result<(), Error> {
        self.pressed.clear();
        for action in input {
            if let Some(name) = action.strip_suffix(":up") {
                self.held.remove(name);
            } else {
                self.held.insert(action.to_string());
                self.pressed.insert(action.to_string());
            }
        }
        if self.frame == 0 {
            on_start(self)?;
        }
        self.steer();
        on_tick(self)?;
        self.motion();
        on_late(self)?;
        self.frame += 1;
        Ok(())
    }
    fn all_texts(&self) -> Vec<(&str, &str)> {
        let shown = SCENE.iter().enumerate().filter(|(row, _)| self.ids[*row] >> 32 == 0 && bit(&self.has[TEXT], *row));
        shown.map(|(row, name)| (*name, &*self.c3_text[row])).collect()
    }
    fn hash_all(&self) -> u64 {
        let mut hash = Hash::new(self.frame, &self.random, &self.free);
        for row in 0..self.ids.len() {
            hash.number((self.ids[row] >> 32) as u32);
            self.hash_row(row, &mut hash);
        }
        hash.0
    }
}

impl Play for World {
    fn step(&mut self, input: &[&str]) -> Result<(), Error> {
        // Safe because `main` picks the half with AVX2 only where the processor has it.
        unsafe { self.play_frame(input) }
    }
    fn hash(&self) -> u64 {
        unsafe { self.hash_all() }
    }
    fn texts(&self) -> Vec<(&str, &str)> {
        unsafe { self.all_texts() }
    }
}

/// All of a compiled game's `main`.
pub fn main_of_game(file: &str) -> u8 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let options = read_options(&args).filter(|o| o.file.is_none() && (o.frames.is_some() || o.replay.is_some()));
    let Some(Options { frames, replay, hashes, .. }) = options else {
        eprintln!("This game has no window yet. Play it with `--frames N` or `--replay FILE`.");
        return 2;
    };
    let replay = match load_replay(replay) {
        Ok(replay) => replay,
        Err(code) => return code,
    };
    let mut game = World::new(replay.as_ref().map_or(SEED, |r| r.seed));
    let frames = frames.or(replay.as_ref().map(|r| r.frames)).unwrap_or(0);
    play(&mut game, file, frames, replay.as_ref(), hashes)
}

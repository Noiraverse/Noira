//! Reads recorded input in NoirEngine's `.replay` format.

pub struct Replay {
    pub seed: u64,
    pub frames: u32,
    /// The frame and the action, such as `flap` or `flap:up`.
    pub inputs: Vec<(u32, String)>,
}

impl Replay {
    pub fn at(&self, frame: u32) -> Vec<&str> {
        self.inputs.iter().filter(|i| i.0 == frame).map(|i| i.1.as_str()).collect()
    }
}

/// Reads a replay. The engine's own checkpoints are left out, because Noira hashes its state in another way.
pub fn read_replay(text: &str) -> Result<Replay, String> {
    let (mut seed, mut frames, mut inputs, mut started) = (None, None, vec![], false);
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let bad = |_| format!("{}: `{line}` has a number that can't be read.", i + 1);
        match words[..] {
            [] => {}
            ["noir-replay", "1"] if !started => started = true,
            _ if !started => return Err(format!("{}: the first line must be `noir-replay 1`.", i + 1)),
            ["seed", n] => seed = Some(n.parse().map_err(bad)?),
            ["frames", n] => frames = Some(n.parse().map_err(bad)?),
            ["input", _, action] if action.starts_with("stick:") => {
                return Err(format!("{}: Noira can't play the input of a gamepad stick yet.", i + 1));
            }
            // No rule can ask where the pointer is.
            ["input", _, action] if action.starts_with("pointer:") => {}
            ["input", frame, action] => inputs.push((frame.parse().map_err(bad)?, action.to_string())),
            ["checkpoint_every" | "checkpoint", ..] => {}
            _ => return Err(format!("{}: Noira can't read `{line}` in a replay.", i + 1)),
        }
    }
    let missing = |what| format!("1: this replay has no `{what}` line.");
    Ok(Replay { seed: seed.ok_or_else(|| missing("seed"))?, frames: frames.ok_or_else(|| missing("frames"))?, inputs })
}

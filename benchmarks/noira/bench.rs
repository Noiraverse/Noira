
// Added by benchmarks/run.py: times whole frames, and sums up the game like the other languages do.
pub fn bench(frames: usize) {
    let mut w = World::new(SEED);
    let mut times = vec![];
    for i in 0..frames {
        let start = std::time::Instant::now();
        w.step(&[]).unwrap();
        let t = start.elapsed().as_secs_f64() * 1000.0;
        if i >= frames / 2 {
            times.push(t);
        }
    }
    times.sort_by(f64::total_cmp);
    let (mut hash, mut total) = (0u32, 0f64);
    let mut add = |values: &[f32]| {
        let mut h = 2_166_136_261u32;
        for v in values {
            h = (h ^ v.to_bits()).wrapping_mul(16_777_619);
            total += f64::from(*v);
        }
        hash = hash.wrapping_add(h);
    };
    for row in 0..w.ids.len() {
        /*SUMS*/
    }
    println!("{:.6} {hash:08x} {total:.3} {:016x}", times[times.len() / 2], w.hash());
}

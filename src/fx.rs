//! Glitch effects applied to the finished audio. All of them keep the
//! length unchanged, so sung lines stay on the grid.

#[derive(Clone, Debug, Default)]
pub struct Fx {
    /// Hold every Nth sample (0 or 1 = off). Aliased, lo-fi grit.
    pub downsample: u32,
    /// (slice, every) in beats: in each `every`-beat cell, loop the first `slice`.
    pub stutter: Option<(f32, f32)>,
    /// Mute every other slice of this many beats.
    pub gate: Option<f32>,
    /// Play it backwards.
    pub reverse: bool,
}

impl Fx {
    pub fn is_off(&self) -> bool {
        self.downsample < 2 && self.stutter.is_none() && self.gate.is_none() && !self.reverse
    }
}

/// Order: downsample, stutter, gate, reverse.
pub fn apply(s: &mut [i16], fx: &Fx, rate: u32, bpm: f32) {
    let beat = 60.0 / bpm.max(1.0) as f64 * rate as f64;
    if fx.downsample > 1 {
        let n = fx.downsample as usize;
        for i in 0..s.len() {
            s[i] = s[i - i % n];
        }
    }
    if let Some((slice, every)) = fx.stutter {
        let cell = (every as f64 * beat).max(1.0);
        let sl = ((slice as f64 * beat).round() as usize).max(1);
        let mut k = 0u64;
        loop {
            let a = (k as f64 * cell).round() as usize;
            if a >= s.len() {
                break;
            }
            let b = (((k + 1) as f64 * cell).round() as usize).min(s.len());
            for i in a + sl..b {
                s[i] = s[a + (i - a) % sl];
            }
            k += 1;
        }
    }
    if let Some(g) = fx.gate {
        let seg = (g as f64 * beat).max(1.0);
        for (i, v) in s.iter_mut().enumerate() {
            if (i as f64 / seg) as u64 % 2 == 1 {
                *v = 0;
            }
        }
    }
    if fx.reverse {
        s.reverse();
    }
}

//! Tokens -> frames -> samples.
//!
//! The sound engine is the classic 8-bit trick: three oscillators (two sines
//! and a square) sit on the formant frequencies and all get their phase
//! slammed back to zero at every glottal pulse. That hard reset is the buzz.
//! Hiss comes from a 1-bit shift-register noise source through a resonator.

use crate::markup::{NoteFx, PauseKind, Token};
use crate::phonemes::{Seg, PAUSE, PHONEMES};

#[derive(Clone, Debug)]
pub struct Voice {
    /// Speaking pitch in Hz.
    pub pitch: f32,
    /// 1.0 = normal, 2.0 = twice as fast.
    pub speed: f32,
    /// Scales the second formant (mouth shape).
    pub mouth: f32,
    /// Scales the first formant (throat size).
    pub throat: f32,
    /// No intonation at all.
    pub monotone: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Voice { pitch: 110.0, speed: 1.0, mouth: 1.0, throat: 1.0, monotone: false }
    }
}

pub const VOICES: &[(&str, &str)] = &[
    ("zack", "the default"),
    ("robot", "low and perfectly flat"),
    ("elf", "small, high and quick"),
    ("giant", "huge and slow"),
    ("granny", "high and unhurried"),
    ("alien", "wrong-shaped head"),
];

pub fn voice_preset(name: &str) -> Option<Voice> {
    let v = |pitch, speed, mouth, throat, monotone| Voice { pitch, speed, mouth, throat, monotone };
    Some(match name {
        "zack" => Voice::default(),
        "robot" => v(92.0, 0.95, 1.0, 1.0, true),
        "elf" => v(190.0, 1.15, 1.15, 1.12, false),
        "giant" => v(62.0, 0.8, 0.85, 0.85, false),
        "granny" => v(165.0, 0.88, 1.06, 1.1, false),
        "alien" => v(140.0, 1.0, 1.35, 0.8, false),
        _ => return None,
    })
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Output sample rate.
    pub rate: u32,
    /// Output resolution in bits (1..=16). 4 is the authentic crunch.
    pub bits: u8,
    /// Tempo for `<note:beats>` tags.
    pub bpm: f32,
    /// Shift all sung notes by this many semitones.
    pub transpose: f32,
    /// Vibrato depth on sung notes, in semitones (0 = off).
    pub vibrato: f32,
    /// Vibrato speed in Hz.
    pub vibrato_rate: f32,
    /// Slide into each sung note from the previous one over this many milliseconds.
    pub glide: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options { rate: 22050, bits: 4, bpm: 120.0, transpose: 0.0, vibrato: 0.0, vibrato_rate: 5.5, glide: 0.0 }
    }
}

#[derive(Clone, Copy)]
enum Pitch {
    Speech,
    Fixed(f32),
}

struct Unit {
    seg: Seg,
    frames: usize,
    samples: u64,
    vowel: bool,
    stress: bool,
    pitch: Pitch,
    brk: Option<PauseKind>,
    /// Which note tag this belongs to.
    nid: u32,
}

/// One slice of sound with constant parameters.
#[derive(Clone, Debug)]
pub struct Frame {
    pub f: [f32; 3],
    pub a: [f32; 3],
    pub voiced: bool,
    pub noise: [f32; 3],
    pub pitch: f32,
    pub len: u32,
    /// Loudness multiplier.
    pub gain: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Work out every frame of the utterance.
pub fn plan(tokens: &[Token], voice: &Voice, o: &Options) -> Vec<Frame> {
    plan_hold(tokens, voice, o).0
}

/// Like `plan`, and also says which frame sits in the middle of the main
/// vowel: the one to repeat to hold a sung note for as long as a key is down.
pub fn plan_hold(tokens: &[Token], voice: &Voice, o: &Options) -> (Vec<Frame>, Option<usize>) {
    let rate = o.rate as f64;
    let flen = ((rate * 0.01 / voice.speed.max(0.05) as f64).round() as u64).max(1);
    let tr = 2f32.powf(o.transpose / 12.0);
    let beat = 60.0 / o.bpm.max(1.0) as f64 * rate;

    let mut units: Vec<Unit> = Vec::new();
    let mut note = Pitch::Speech;
    let mut drift = 0f64; // how far sung material has run past the grid, in samples

    let mut nid = 0u32;
    let mut fxs = vec![NoteFx::default()]; // expression for each note tag, by nid
    let push_phon = |units: &mut Vec<Unit>, id: usize, stress: bool, pitch: Pitch, speech: bool, nid: u32| {
        let p = &PHONEMES[id];
        for seg in p.segs {
            let mut frames = seg.dur as usize;
            if speech && p.vowel && stress {
                frames = (frames as f32 * 1.25).round() as usize;
            }
            units.push(Unit { seg: *seg, frames, samples: frames as u64 * flen, vowel: p.vowel, stress, pitch, brk: None, nid });
        }
    };
    let silence = |samples: u64, pitch: Pitch, nid: u32| Unit {
        seg: PAUSE,
        frames: ((samples / flen) as usize).max(1),
        samples,
        vowel: false,
        stress: false,
        pitch,
        brk: None,
        nid,
    };

    let mut i = 0;
    while i < tokens.len() {
        match tokens[i] {
            Token::Word(_) => i += 1,
            Token::Phon { id, stress } => {
                drift = 0.0;
                push_phon(&mut units, id, stress, note, true, nid);
                i += 1;
            }
            Token::Pause(k) => {
                drift = 0.0;
                let frames = if k == PauseKind::Comma { 15 } else { 30 };
                units.push(Unit { seg: PAUSE, frames, samples: frames as u64 * flen, vowel: false, stress: false, pitch: note, brk: Some(k), nid });
                i += 1;
            }
            Token::Rest(b) => {
                let nominal = b as f64 * beat;
                let s = (nominal - drift).round().max(0.0) as u64;
                if s > 0 {
                    units.push(silence(s, note, nid));
                }
                drift += s as f64 - nominal;
                i += 1;
            }
            Token::Note { hz, beats, fx } => {
                note = match hz {
                    Some(h) => Pitch::Fixed(h * tr),
                    None => Pitch::Speech,
                };
                nid += 1;
                fxs.push(fx);
                i += 1;
                let Some(b) = beats else {
                    drift = 0.0;
                    continue;
                };
                // Sing everything up to the next tag in exactly `b` beats by
                // holding the main vowel.
                let start = units.len();
                while i < tokens.len() {
                    match tokens[i] {
                        Token::Phon { id, stress } => push_phon(&mut units, id, stress, note, false, nid),
                        Token::Pause(_) | Token::Word(_) => {}
                        _ => break,
                    }
                    i += 1;
                }
                let nominal = b as f64 * beat;
                let target = (nominal - drift).round().max(0.0) as u64;
                let g = &mut units[start..];
                let pick = g.iter().position(|u| u.vowel && u.stress).or_else(|| g.iter().position(|u| u.vowel));
                let others: u64 = g.iter().enumerate().filter(|(k, _)| Some(*k) != pick).map(|(_, u)| u.samples).sum();
                let total = match pick {
                    Some(p) => {
                        let min = 2 * flen;
                        let vs = if target > others + min { target - others } else { min };
                        g[p].samples = vs;
                        g[p].frames = ((vs / flen) as usize).max(1);
                        others + vs
                    }
                    None if target > others => {
                        units.push(silence(target - others, note, nid));
                        target
                    }
                    None => others,
                };
                drift += total as f64 - nominal;
            }
        }
    }

    // ---- expand to frames
    let target = |u: &Unit| ([u.seg.f[0] * voice.throat, u.seg.f[1] * voice.mouth, u.seg.f[2]], u.seg.a, u.seg.noise);
    let mut frames: Vec<Frame> = Vec::new();
    let mut starts = Vec::with_capacity(units.len() + 1);
    let mut unit_of: Vec<usize> = Vec::new();
    for (ui, u) in units.iter().enumerate() {
        starts.push(frames.len());
        unit_of.extend(std::iter::repeat(ui).take(u.frames));
        let (f, a, noise) = target(u);
        let base = u.samples / u.frames as u64;
        let rem = u.samples - base * u.frames as u64;
        for k in 0..u.frames {
            let len = (base + if k + 1 == u.frames { rem } else { 0 }) as u32;
            frames.push(Frame { f, a, voiced: u.seg.voiced, noise, pitch: 0.0, len, gain: 1.0 });
        }
    }
    starts.push(frames.len());

    // ---- glide between neighbouring targets
    for i in 0..units.len().saturating_sub(1) {
        let (ua, ub) = (&units[i], &units[i + 1]);
        let wa = (ua.seg.blend as usize).min(ua.frames / 2);
        let wb = (ub.seg.blend as usize).min(ub.frames / 2);
        let n = wa + wb;
        if n == 0 {
            continue;
        }
        let (fa, aa, na) = target(ua);
        let (fb, ab, nb) = target(ub);
        let b = starts[i + 1];
        for j in 0..n {
            let fr = &mut frames[b - wa + j];
            let t = (j + 1) as f32 / (n + 1) as f32;
            for k in 0..3 {
                fr.f[k] = lerp(fa[k], fb[k], t);
                fr.a[k] = lerp(aa[k], ab[k], t);
            }
            let own = if j < wa { na } else { nb };
            let other = if j < wa { nb } else { na };
            let shape = if own[2] > 0.0 { own } else { other };
            fr.noise = [shape[0], shape[1], lerp(na[2], nb[2], t)];
        }
    }

    // ---- pitch contour, one phrase at a time
    let mut fixed: Vec<Option<(f32, u32)>> = vec![None; frames.len()];
    let mut ui = 0;
    while ui < units.len() {
        if units[ui].brk.is_some() {
            ui += 1;
            continue;
        }
        let s = ui;
        while ui < units.len() && units[ui].brk.is_none() {
            ui += 1;
        }
        let kind = if ui < units.len() { units[ui].brk.unwrap() } else { PauseKind::Period };
        let (fs, fe) = (starts[s], starts[ui]);
        let total = (fe - fs).max(1) as f32;
        for u in s..ui {
            for k in starts[u]..starts[u + 1] {
                frames[k].pitch = match units[u].pitch {
                    Pitch::Fixed(h) => {
                        fixed[k] = Some((h, units[u].nid));
                        h
                    }
                    Pitch::Speech if voice.monotone => voice.pitch,
                    Pitch::Speech => {
                        let t = (k - fs) as f32 / total;
                        let mut m = 1.06 - 0.14 * t;
                        if t > 0.75 {
                            let e = (t - 0.75) / 0.25;
                            m *= match kind {
                                PauseKind::Period | PauseKind::Exclaim => 1.0 - 0.15 * e,
                                PauseKind::Question => 1.0 + 0.30 * e,
                                PauseKind::Comma => 1.0 + 0.05 * e,
                            };
                        }
                        if units[u].stress && units[u].vowel {
                            m *= 1.08;
                        }
                        voice.pitch * m
                    }
                };
            }
        }
    }

    // ---- per-note expression: slides and vibrato on sung notes, loudness on all
    let usual = |v: Option<f32>, global: f32, fallback: f32| match v {
        None => global,
        Some(n) if n == NoteFx::DEFAULT => if global > 0.0 { global } else { fallback },
        Some(n) => n,
    };
    let mut t = 0f64;
    let mut t0 = 0f64;
    let mut cur_note = u32::MAX;
    let mut cur: Option<u32> = None;
    let mut cur_hz = 0f32;
    let mut from: Option<f32> = None;
    for k in 0..frames.len() {
        let nid_k = units[unit_of[k]].nid;
        let fx = fxs[nid_k as usize];
        if nid_k != cur_note {
            cur_note = nid_k;
            t0 = t;
        }
        let dt = (t - t0) as f32;
        let mut gain = fx.vol;
        if fx.accent {
            gain *= 1.0 + 0.6 * (-dt / 0.09).exp();
        }
        frames[k].gain = gain;
        if let Some((h, id)) = fixed[k] {
            if cur != Some(id) {
                // only slide out of a note that was still sounding
                from = (cur.is_some() && k > 0 && frames[k - 1].voiced).then_some(cur_hz);
                cur = Some(id);
            }
            cur_hz = h;
            let mut p = h;
            let g = usual(fx.slide, o.glide, 80.0) / 1000.0;
            if let Some(f) = from {
                if dt < g {
                    p = f * (h / f).powf(dt / g);
                }
            }
            let depth = usual(fx.vib, o.vibrato, 0.5);
            if depth > 0.0 {
                p *= vibrato(depth, o.vibrato_rate, dt);
            }
            frames[k].pitch = p;
        } else {
            cur = None;
        }
        t += frames[k].len as f64 / rate;
    }

    // the frame to hold: middle of the stressed vowel, else of the first vowel
    let hold = units
        .iter()
        .position(|u| u.vowel && u.stress)
        .or_else(|| units.iter().position(|u| u.vowel))
        .map(|u| starts[u] + units[u].frames / 2);
    (frames, hold)
}

/// Pitch multiplier for vibrato `dt` seconds into a note. It fades in after
/// a short moment so quick notes stay clean.
pub fn vibrato(depth: f32, rate: f32, dt: f32) -> f32 {
    let ramp = ((dt - 0.12) / 0.2).clamp(0.0, 1.0);
    2f32.powf(depth * ramp * (std::f32::consts::TAU * rate * dt).sin() / 12.0)
}

/// The sound generator, one sample at a time. `set` takes a frame's
/// parameters; call it again whenever they change, even mid-frame.
pub struct Synth {
    rate: f32,
    glot: f32,
    ph: [f32; 3],
    voiced: bool,
    lfsr: u16,
    y: [f32; 2],
    inc: [f32; 3],
    ginc: f32,
    a: [f32; 3],
    namp: f32,
    c: [f32; 3],
    gain: f32,
}

impl Synth {
    pub fn new(rate: u32) -> Self {
        Synth {
            rate: rate as f32,
            glot: 0.0,
            ph: [0.0; 3],
            voiced: false,
            lfsr: 0xACE1,
            y: [0.0; 2],
            inc: [0.0; 3],
            ginc: 0.0,
            a: [0.0; 3],
            namp: 0.0,
            c: [0.0; 3],
            gain: 1.0,
        }
    }

    pub fn set(&mut self, fr: &Frame) {
        use std::f32::consts::{PI, TAU};
        let rate = self.rate;
        let voiced = fr.voiced && fr.pitch > 0.0;
        if voiced && !self.voiced {
            self.glot = 0.0;
            self.ph = [0.0; 3];
        }
        self.voiced = voiced;
        self.inc = [fr.f[0] / rate, fr.f[1] / rate, fr.f[2] / rate];
        self.ginc = fr.pitch / rate;
        self.a = fr.a;
        self.gain = fr.gain;
        self.namp = fr.noise[2];
        if self.namp > 0.0 {
            let fc = fr.noise[0].min(rate * 0.45);
            let r = (-PI * fr.noise[1] / rate).exp();
            let c1 = 2.0 * r * (TAU * fc / rate).cos();
            let c2 = -r * r;
            // normalise so white noise in gives unit power out
            let var = (1.0 - c2) / ((1.0 + c2) * ((1.0 - c2) * (1.0 - c2) - c1 * c1));
            self.c = [c1, c2, 1.0 / var.max(1e-6).sqrt()];
        } else {
            self.y = [0.0; 2];
            self.c = [0.0; 3];
        }
    }

    /// The next sample, before bit-crushing, roughly in -1..1.
    pub fn next(&mut self) -> f32 {
        use std::f32::consts::TAU;
        let mut x = 0.0;
        if self.voiced {
            self.glot += self.ginc;
            if self.glot >= 1.0 {
                self.glot -= 1.0;
                self.ph = [0.0; 3];
            }
            let sq = if self.ph[2] < 0.5 { 1.0 } else { -1.0 };
            x = 0.55 * (self.a[0] * (TAU * self.ph[0]).sin() + self.a[1] * (TAU * self.ph[1]).sin() + self.a[2] * sq);
            for k in 0..3 {
                self.ph[k] += self.inc[k];
                self.ph[k] -= self.ph[k].floor();
            }
        }
        if self.namp > 0.0 {
            let l = self.lfsr;
            let bit = (l ^ (l >> 2) ^ (l >> 3) ^ (l >> 5)) & 1;
            self.lfsr = (l >> 1) | (bit << 15);
            let w = if self.lfsr & 1 == 1 { 1.0 } else { -1.0 };
            let y = self.c[2] * w + self.c[0] * self.y[0] + self.c[1] * self.y[1];
            self.y = [y, self.y[0]];
            // voiced hiss only leaks out while the glottis is open
            if !self.voiced || self.glot >= 0.5 {
                x += self.namp * y;
            }
        }
        x * self.gain
    }
}

/// Reduce a sample to `bits` of resolution (1..=16), keeping the -1..1 scale.
pub fn crush(x: f32, bits: u8) -> f32 {
    let bits = bits.clamp(1, 16) as u32;
    if bits == 1 {
        // one bit: pure square, with a dead zone so silence stays silent
        return if x.abs() < 0.04 { 0.0 } else { 0.6 * x.signum() };
    }
    let levels = ((1u32 << (bits - 1)) - 1) as f32;
    (x.clamp(-1.0, 1.0) * levels).round() / levels
}

/// Turn frames into 16-bit samples (already crushed to `bits` of resolution).
pub fn synth(frames: &[Frame], o: &Options) -> Vec<i16> {
    let total: usize = frames.iter().map(|f| f.len as usize).sum();
    let mut out = Vec::with_capacity(total);
    let mut s = Synth::new(o.rate);
    for fr in frames {
        s.set(fr);
        for _ in 0..fr.len {
            out.push((crush(s.next(), o.bits) * 29490.0) as i16);
        }
    }
    out
}

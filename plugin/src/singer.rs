//! The singing part of the plugin, free of any plugin framework so it can be
//! tested on its own.
//!
//! Lyrics are split into syllables and each one is planned once, at the
//! host's sample rate. A note plays its syllable from the start, repeats the
//! frame in the middle of its vowel for as long as the key is down, then
//! plays the rest. Pitch, mouth, throat and speed are applied live, so the
//! plans never have to be redone for a new note.

use zack::markup::{NoteFx, Token};
use zack::render::{crush, plan_hold, vibrato, Frame, Synth};
use zack::Zack;

/// One planned syllable.
pub struct Syllable {
    pub text: String,
    frames: Vec<Frame>,
    hold: Option<usize>,
}

/// Split lyrics and plan every syllable. Returns the syllables and a message
/// for each one that could not be read.
pub fn plan_lyrics(zack: &Zack, lyrics: &str, rate: u32) -> (Vec<Syllable>, Vec<String>) {
    let mut opts = zack::Options { rate, ..Default::default() };
    opts.bits = 16;
    let voice = zack::Voice::default();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    let mut words = zack::midi::syllables(lyrics);
    if words.is_empty() {
        words.push("la".into());
    }
    for w in words {
        let mut tokens = vec![Token::Note { hz: Some(110.0), beats: None, fx: NoteFx::default() }];
        match zack.tokens(&w) {
            Ok(t) if t.iter().any(|t| matches!(t, Token::Phon { .. })) => {
                // a sung syllable keeps only its sounds: pauses and notes would fight the keys
                tokens.extend(t.into_iter().filter(|t| matches!(t, Token::Phon { .. })));
                let (frames, hold) = plan_hold(&tokens, &voice, &opts);
                out.push(Syllable { text: w, frames, hold });
            }
            Ok(_) => errors.push(format!("'{w}' has nothing to sing")),
            Err(e) => errors.push(format!("'{w}': {e}")),
        }
    }
    if out.is_empty() {
        let (frames, hold) = plan_hold(&zack.tokens("<c3>la").unwrap(), &voice, &opts);
        out.push(Syllable { text: "la".into(), frames, hold });
    }
    (out, errors)
}

/// Knob values, read once per block.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub mouth: f32,
    pub throat: f32,
    pub speed: f32,
    pub bits: u8,
    pub downsample: u32,
    /// Vibrato depth in semitones; the mod wheel adds up to one more.
    pub vibrato: f32,
    pub vibrato_rate: f32,
    /// Slide from the previous note, in milliseconds.
    pub glide: f32,
    pub volume: f32,
    /// Pitch bend range in semitones.
    pub bend_range: f32,
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            mouth: 1.0,
            throat: 1.0,
            speed: 1.0,
            bits: 4,
            downsample: 1,
            vibrato: 0.0,
            vibrato_rate: 5.5,
            glide: 0.0,
            volume: 0.8,
            bend_range: 2.0,
        }
    }
}

/// How often the synth's settings are refreshed inside a held frame, in
/// samples. Often enough for smooth vibrato and slides.
const REFRESH: u32 = 32;

pub struct Singer {
    rate: f32,
    synth: Synth,
    /// Which syllable the next note sings.
    pub next: usize,
    playing: Option<usize>,
    frame: usize,
    pos: u32,
    key: Option<u8>,
    gain: f32,
    hz: f32,
    from_hz: Option<f32>,
    last_hz: f32,
    t: f32,
    bend: f32,
    wheel: f32,
    ds_count: u32,
    ds_value: f32,
    since_set: u32,
}

impl Singer {
    pub fn new(rate: f32) -> Self {
        Singer {
            rate,
            synth: Synth::new(rate as u32),
            next: 0,
            playing: None,
            frame: 0,
            pos: 0,
            key: None,
            gain: 1.0,
            hz: 220.0,
            from_hz: None,
            last_hz: 220.0,
            t: 0.0,
            bend: 0.0,
            wheel: 0.0,
            ds_count: 0,
            ds_value: 0.0,
            since_set: u32::MAX,
        }
    }

    pub fn is_sounding(&self) -> bool {
        self.playing.is_some()
    }

    /// Start the next syllable on `note` (MIDI number), `velocity` 0..1.
    pub fn note_on(&mut self, syls: &[Syllable], note: u8, velocity: f32) {
        if syls.is_empty() {
            return;
        }
        let i = self.next % syls.len();
        self.next = (i + 1) % syls.len();
        // slide only out of a note that is still sounding
        self.from_hz = self.playing.map(|_| self.last_hz);
        self.playing = Some(i);
        self.frame = 0;
        self.pos = 0;
        self.key = Some(note);
        self.gain = 0.35 + 0.65 * velocity.clamp(0.0, 1.0);
        self.hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        self.t = 0.0;
        self.since_set = u32::MAX;
    }

    pub fn note_off(&mut self, note: u8) {
        if self.key == Some(note) {
            self.key = None;
        }
    }

    /// Stop at once, for example when the host stops playing.
    pub fn silence(&mut self) {
        self.playing = None;
        self.key = None;
    }

    /// Pitch bend, -1..1.
    pub fn set_bend(&mut self, b: f32) {
        self.bend = b.clamp(-1.0, 1.0);
    }

    /// Mod wheel, 0..1.
    pub fn set_wheel(&mut self, w: f32) {
        self.wheel = w.clamp(0.0, 1.0);
    }

    fn pitch(&self, c: &Controls) -> f32 {
        let target = self.hz * 2f32.powf(self.bend * c.bend_range / 12.0);
        let mut p = target;
        let g = c.glide / 1000.0;
        if let Some(f) = self.from_hz {
            if g > 0.0 && self.t < g {
                p = f * (target / f).powf(self.t / g);
            }
        }
        let depth = c.vibrato + self.wheel;
        if depth > 0.0 {
            p *= vibrato(depth, c.vibrato_rate, self.t);
        }
        p
    }

    /// The next output sample.
    pub fn next(&mut self, syls: &[Syllable], c: &Controls) -> f32 {
        let x = match self.playing.and_then(|i| syls.get(i)) {
            None => {
                self.playing = None;
                0.0
            }
            Some(s) => {
                let fr = &s.frames[self.frame];
                let holding = self.key.is_some() && s.hold == Some(self.frame);
                if self.pos == 0 || self.since_set >= REFRESH {
                    let mut f = fr.clone();
                    f.f[0] *= c.throat;
                    f.f[1] *= c.mouth;
                    f.pitch = self.pitch(c);
                    f.gain = fr.gain * self.gain * c.volume;
                    self.last_hz = f.pitch;
                    self.synth.set(&f);
                    self.since_set = 0;
                }
                self.since_set += 1;
                let x = self.synth.next();
                self.t += 1.0 / self.rate;
                self.pos += 1;
                let len = ((fr.len as f32 / c.speed.max(0.1)).round() as u32).max(1);
                if self.pos >= len {
                    self.pos = 0;
                    if !holding {
                        self.frame += 1;
                        if self.frame >= s.frames.len() {
                            self.playing = None;
                        }
                    }
                }
                x
            }
        };
        // sample hold, then bit crush
        if self.ds_count == 0 {
            self.ds_value = x;
        }
        self.ds_count = (self.ds_count + 1) % c.downsample.max(1);
        crush(self.ds_value, c.bits) * 0.9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48000.0;

    fn pitch_of(x: &[f32]) -> f32 {
        let (mut best, mut lag) = (0.0, 1);
        for l in (RATE / 800.0) as usize..(RATE / 60.0) as usize {
            let c: f32 = x.iter().zip(&x[l..]).map(|(a, b)| a * b).sum();
            if c > best {
                best = c;
                lag = l;
            }
        }
        RATE / lag as f32
    }

    fn run(s: &mut Singer, syls: &[Syllable], c: &Controls, n: usize) -> Vec<f32> {
        (0..n).map(|_| s.next(syls, c)).collect()
    }

    #[test]
    fn holds_while_the_key_is_down_then_finishes() {
        let z = Zack::new();
        let (syls, errs) = plan_lyrics(&z, "hel-lo [W ER1 L D]", RATE as u32);
        assert!(errs.is_empty(), "{errs:?}");
        assert_eq!(syls.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["hel", "lo", "[W ER1 L D]"]);
        let c = Controls { bits: 16, ..Default::default() };
        let mut s = Singer::new(RATE);
        s.note_on(&syls, 57, 1.0); // A3
        let held = run(&mut s, &syls, &c, RATE as usize * 2);
        assert!(s.is_sounding(), "still singing after 2 s with the key down");
        assert!((pitch_of(&held[48000..60000]) - 220.0).abs() < 4.0);
        s.note_off(57);
        let mut tail = 0;
        while s.is_sounding() && tail < RATE as usize {
            s.next(&syls, &c);
            tail += 1;
        }
        assert!(!s.is_sounding() && tail < 12000, "the syllable ends soon after release ({tail} samples)");
        assert_eq!(s.next(&syls, &c), 0.0);
        assert_eq!(s.next, 1, "the next note sings the second syllable");
    }

    #[test]
    fn short_notes_sing_the_whole_syllable_and_wrap_around() {
        let z = Zack::new();
        let (syls, _) = plan_lyrics(&z, "go stop", RATE as u32);
        let c = Controls::default();
        let mut s = Singer::new(RATE);
        for i in 0..5 {
            s.note_on(&syls, 60, 0.8);
            s.note_off(60);
            let n = run(&mut s, &syls, &c, 1000).len();
            assert_eq!(n, 1000);
            while s.is_sounding() {
                s.next(&syls, &c);
            }
            assert_eq!(s.next, (i + 1) % 2);
        }
    }

    #[test]
    fn glide_bend_and_vibrato() {
        let z = Zack::new();
        let (syls, _) = plan_lyrics(&z, "aa aa", RATE as u32);
        let mut c = Controls { bits: 16, glide: 300.0, ..Default::default() };
        let mut s = Singer::new(RATE);
        s.note_on(&syls, 57, 1.0);
        run(&mut s, &syls, &c, 24000);
        s.note_on(&syls, 69, 1.0); // legato up an octave
        let x = run(&mut s, &syls, &c, 48000);
        assert!(pitch_of(&x[3000..6000]) < 330.0, "starts low");
        assert!((pitch_of(&x[30000..42000]) - 440.0).abs() < 8.0, "arrives");
        c.glide = 0.0;
        s.set_bend(1.0); // +2 semitones
        let x = run(&mut s, &syls, &c, 12000);
        assert!((pitch_of(&x) - 440.0 * 2f32.powf(2.0 / 12.0)).abs() < 10.0);
        s.set_bend(0.0);
        s.set_wheel(1.0);
        let x = run(&mut s, &syls, &c, 48000);
        let lo = (0..8).map(|k| pitch_of(&x[k * 6000..k * 6000 + 4000])).fold(f32::MAX, f32::min);
        let hi = (0..8).map(|k| pitch_of(&x[k * 6000..k * 6000 + 4000])).fold(0.0, f32::max);
        assert!(hi - lo > 20.0, "mod wheel adds vibrato ({lo}..{hi})");
    }

    #[test]
    fn bad_and_empty_lyrics() {
        let z = Zack::new();
        let (syls, errs) = plan_lyrics(&z, "", RATE as u32);
        assert_eq!(syls.len(), 1);
        assert!(errs.is_empty());
        let (syls, errs) = plan_lyrics(&z, "ok [XX] ... fine", RATE as u32);
        assert_eq!(syls.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["ok", "fine"]);
        assert_eq!(errs.len(), 2);
    }

    #[test]
    fn crush_and_hold_apply() {
        let z = Zack::new();
        let (syls, _) = plan_lyrics(&z, "aa", RATE as u32);
        let c = Controls { bits: 3, downsample: 4, ..Default::default() };
        let mut s = Singer::new(RATE);
        s.note_on(&syls, 60, 1.0);
        let x = run(&mut s, &syls, &c, 4000);
        assert!(x.chunks(4).all(|ch| ch.iter().all(|&v| v == ch[0])));
        let mut levels: Vec<i32> = x.iter().map(|v| (v * 1000.0) as i32).collect();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.len() <= 7, "{} levels", levels.len());
    }
}

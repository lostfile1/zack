//! Zack: an old-school formant speech synthesizer.
//!
//! ```
//! let zack = zack::Zack::new();
//! let samples = zack.say("hello world").unwrap();
//! assert!(!samples.is_empty());
//! ```

pub mod fx;
pub mod markup;
pub mod midi;
pub mod phonemes;
pub mod play;
pub mod reciter;
pub mod render;
pub mod settings;
pub mod wav;

pub use fx::Fx;
pub use markup::Token;
pub use render::{voice_preset, Options, Voice, VOICES};

pub struct Zack {
    pub voice: Voice,
    pub opts: Options,
    /// Glitch effects applied to everything rendered.
    pub fx: Fx,
    /// Extra voices, as semitone offsets, stacked into a chord. Empty = one voice.
    pub harmony: Vec<f32>,
    reciter: reciter::Reciter,
}

impl Default for Zack {
    fn default() -> Self {
        Self::new()
    }
}

impl Zack {
    pub fn new() -> Self {
        Zack {
            voice: Voice::default(),
            opts: Options::default(),
            fx: Fx::default(),
            harmony: Vec::new(),
            reciter: reciter::Reciter::new(),
        }
    }

    /// Add `word=PHONEMES` pronunciations.
    pub fn add_dict(&mut self, text: &str) -> Result<(), String> {
        self.reciter.add_dict(text)
    }

    /// Parse text and markup into tokens.
    pub fn tokens(&self, input: &str) -> Result<Vec<Token>, String> {
        markup::parse(input, &self.reciter)
    }

    /// Show how Zack will pronounce the input, as markup you can edit and feed back in.
    pub fn phonemes(&self, input: &str) -> Result<String, String> {
        Ok(markup::to_markup(&self.tokens(input)?))
    }

    /// Say the input out loud through the system's audio player.
    pub fn speak(&self, input: &str) -> Result<(), String> {
        play::play(self.opts.rate, &self.say(input)?)
    }

    /// Render the input to 16-bit mono samples at `opts.rate`.
    pub fn say(&self, input: &str) -> Result<Vec<i16>, String> {
        Ok(self.render(&self.tokens(input)?))
    }

    /// Render tokens, with harmony and effects.
    pub fn render(&self, tokens: &[Token]) -> Vec<i16> {
        let voice = |semi: f32| {
            let mut v = self.voice.clone();
            let mut o = self.opts.clone();
            o.transpose += semi;
            v.pitch *= 2f32.powf(semi / 12.0);
            render::synth(&render::plan(tokens, &v, &o), &o)
        };
        let mut out = if self.harmony.len() < 2 {
            voice(self.harmony.first().copied().unwrap_or(0.0))
        } else {
            let parts: Vec<Vec<i16>> = self.harmony.iter().map(|&s| voice(s)).collect();
            let gain = 1.3 / parts.len() as f32;
            let len = parts.iter().map(Vec::len).max().unwrap_or(0);
            (0..len)
                .map(|i| {
                    let sum: f32 = parts.iter().map(|p| p.get(i).copied().unwrap_or(0) as f32).sum();
                    (sum * gain).clamp(-32000.0, 32000.0) as i16
                })
                .collect()
        };
        if !self.fx.is_off() {
            fx::apply(&mut out, &self.fx, self.opts.rate, self.opts.bpm);
        }
        out
    }

    /// Render every word (or every sung syllable) as its own clip, for samplers.
    /// Returns (label, samples) in order; pauses and rests are dropped.
    pub fn slices(&self, input: &str) -> Result<Vec<(String, Vec<i16>)>, String> {
        let mut words = Vec::new();
        let tokens = markup::parse_words(input, &self.reciter, &mut words)?;
        let mut out = Vec::new();
        let mut cur: Vec<Token> = Vec::new();
        let mut label = String::new();
        let mut ctx: Option<Token> = None; // untimed note still in force
        let mut last_note: Option<(f32, markup::NoteFx)> = None;
        let mut timed = false;
        let has_sound = |c: &[Token]| c.iter().any(|t| matches!(t, Token::Phon { .. }));
        let mut flush = |cur: &mut Vec<Token>, label: &mut String| {
            if has_sound(cur) {
                let name = if label.is_empty() {
                    cur.iter()
                        .filter_map(|t| match t {
                            Token::Phon { id, .. } => Some(phonemes::PHONEMES[*id].name.to_lowercase()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("")
                } else {
                    label.clone()
                };
                out.push((name, self.render(cur)));
            }
            cur.clear();
            label.clear();
        };
        for t in tokens {
            match t {
                Token::Note { hz: h, beats, .. } => {
                    flush(&mut cur, &mut label);
                    if let (Some(h), Token::Note { fx, .. }) = (h, t) {
                        last_note = Some((h, fx));
                    } else {
                        last_note = None;
                    }
                    timed = beats.is_some();
                    ctx = if timed { None } else { h.map(|_| t) };
                    if timed {
                        cur.push(t);
                    }
                }
                Token::Rest(_) => {
                    flush(&mut cur, &mut label);
                    timed = false;
                    ctx = last_note.map(|(h, fx)| Token::Note { hz: Some(h), beats: None, fx });
                }
                Token::Pause(_) => {
                    if !timed {
                        flush(&mut cur, &mut label);
                    }
                }
                Token::Word(i) => {
                    if !timed && has_sound(&cur) {
                        flush(&mut cur, &mut label);
                    }
                    if let Some(w) = words.get(i as usize) {
                        if !label.is_empty() {
                            label.push('-');
                        }
                        label.push_str(w);
                    }
                }
                Token::Phon { .. } => {
                    if cur.is_empty() {
                        cur.extend(ctx);
                    }
                    cur.push(t);
                }
            }
        }
        flush(&mut cur, &mut label);
        Ok(out)
    }
}

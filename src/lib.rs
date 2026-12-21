//! Zack: an old-school formant speech synthesizer.
//!
//! ```
//! let zack = zack::Zack::new();
//! let samples = zack.say("hello world").unwrap();
//! assert!(!samples.is_empty());
//! ```

pub mod markup;
pub mod phonemes;
pub mod play;
pub mod reciter;
pub mod render;
pub mod wav;

pub use markup::Token;
pub use render::{voice_preset, Options, Voice, VOICES};

pub struct Zack {
    pub voice: Voice,
    pub opts: Options,
    reciter: reciter::Reciter,
}

impl Default for Zack {
    fn default() -> Self {
        Self::new()
    }
}

impl Zack {
    pub fn new() -> Self {
        Zack { voice: Voice::default(), opts: Options::default(), reciter: reciter::Reciter::new() }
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
        let tokens = self.tokens(input)?;
        Ok(render::synth(&render::plan(&tokens, &self.voice, &self.opts), &self.opts))
    }
}

//! Zack as a CLAP and VST3 instrument.
//!
//! Type lyrics into the plugin window; each MIDI note sings the next
//! syllable at that note's pitch, holding the vowel for as long as the key is
//! down. The lyrics start over whenever the host starts playing.

use nih_plug::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};

pub mod singer;
#[cfg(feature = "gui")]
mod editor;

use singer::{plan_lyrics, Controls, Singer, Syllable};

/// What the plugin window and the audio thread share, besides parameters.
pub struct Shared {
    /// The syllable the next note will sing.
    pub next: AtomicUsize,
    /// How many syllables there are.
    pub count: AtomicUsize,
    /// Set by the window's "Start over" button.
    pub restart: AtomicBool,
    /// Syllables that could not be read, for the window to show.
    pub problems: Mutex<Vec<String>>,
    /// The syllables themselves, as text, for the window to show.
    pub words: Mutex<Vec<String>>,
}

#[derive(Params)]
pub struct ZackParams {
    #[cfg(feature = "gui")]
    #[persist = "editor-state"]
    pub editor_state: Arc<nih_plug_egui::EguiState>,

    /// The lyrics, saved with the project.
    #[persist = "lyrics"]
    pub lyrics: Arc<RwLock<String>>,

    #[id = "mouth"]
    pub mouth: FloatParam,
    #[id = "throat"]
    pub throat: FloatParam,
    #[id = "speed"]
    pub speed: FloatParam,
    #[id = "bits"]
    pub bits: IntParam,
    #[id = "hold"]
    pub downsample: IntParam,
    #[id = "vib"]
    pub vibrato: FloatParam,
    #[id = "vibrate"]
    pub vibrato_rate: FloatParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "bend"]
    pub bend_range: IntParam,
    #[id = "volume"]
    pub volume: FloatParam,
}

impl Default for ZackParams {
    fn default() -> Self {
        let lin = |name: &str, def: f32, min: f32, max: f32| FloatParam::new(name, def, FloatRange::Linear { min, max });
        ZackParams {
            #[cfg(feature = "gui")]
            editor_state: nih_plug_egui::EguiState::from_size(560, 620),
            lyrics: Arc::new(RwLock::new(String::from("I am Zack, the sing-ing ma-chine"))),
            mouth: lin("Mouth", 1.0, 0.6, 1.6).with_step_size(0.01),
            throat: lin("Throat", 1.0, 0.6, 1.6).with_step_size(0.01),
            speed: lin("Consonant speed", 1.0, 0.5, 2.0).with_step_size(0.01).with_unit("×"),
            bits: IntParam::new("Bits", 4, IntRange::Linear { min: 1, max: 16 }).with_unit(" bit"),
            downsample: IntParam::new("Sample hold", 1, IntRange::Linear { min: 1, max: 16 }).with_unit("×"),
            vibrato: lin("Vibrato", 0.0, 0.0, 1.5).with_step_size(0.01).with_unit(" st"),
            vibrato_rate: lin("Vibrato speed", 5.5, 1.0, 12.0).with_step_size(0.1).with_unit(" Hz"),
            glide: lin("Glide", 0.0, 0.0, 500.0).with_step_size(1.0).with_unit(" ms"),
            bend_range: IntParam::new("Bend range", 2, IntRange::Linear { min: 0, max: 12 }).with_unit(" st"),
            volume: lin("Volume", 0.8, 0.0, 1.5).with_step_size(0.01),
        }
    }
}

pub struct ZackPlugin {
    params: Arc<ZackParams>,
    shared: Arc<Shared>,
    zack: zack::Zack,
    singer: Singer,
    syllables: Vec<Syllable>,
    /// The lyrics the syllables were made from.
    planned_from: Option<String>,
    rate: u32,
    was_playing: bool,
}

impl Default for ZackPlugin {
    fn default() -> Self {
        ZackPlugin {
            params: Arc::new(ZackParams::default()),
            shared: Arc::new(Shared {
                next: AtomicUsize::new(0),
                count: AtomicUsize::new(0),
                restart: AtomicBool::new(false),
                problems: Mutex::new(Vec::new()),
                words: Mutex::new(Vec::new()),
            }),
            zack: zack::Zack::new(),
            singer: Singer::new(44100.0),
            syllables: Vec::new(),
            planned_from: None,
            rate: 44100,
            was_playing: false,
        }
    }
}

impl ZackPlugin {
    /// Re-plan the syllables if the lyrics changed. Cheap when they did not.
    fn refresh_lyrics(&mut self) {
        let Ok(lyrics) = self.params.lyrics.try_read() else { return };
        if self.planned_from.as_deref() == Some(lyrics.as_str()) {
            return;
        }
        let (syls, problems) = plan_lyrics(&self.zack, &lyrics, self.rate);
        self.planned_from = Some(lyrics.clone());
        drop(lyrics);
        if let Ok(mut w) = self.shared.words.try_lock() {
            *w = syls.iter().map(|s| s.text.clone()).collect();
        }
        if let Ok(mut p) = self.shared.problems.try_lock() {
            *p = problems;
        }
        self.singer.next %= syls.len();
        self.shared.count.store(syls.len(), Ordering::Relaxed);
        self.syllables = syls;
    }

    fn controls(&self) -> Controls {
        let p = &self.params;
        Controls {
            mouth: p.mouth.value(),
            throat: p.throat.value(),
            speed: p.speed.value(),
            bits: p.bits.value() as u8,
            downsample: p.downsample.value() as u32,
            vibrato: p.vibrato.value(),
            vibrato_rate: p.vibrato_rate.value(),
            glide: p.glide.value(),
            volume: p.volume.value(),
            bend_range: p.bend_range.value() as f32,
        }
    }
}

impl Plugin for ZackPlugin {
    const NAME: &'static str = "Zack";
    const VENDOR: &'static str = "lostfile1";
    const URL: &'static str = "https://github.com/lostfile1/zack";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
        AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(1), ..AudioIOLayout::const_default() },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    #[cfg(feature = "gui")]
    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.shared.clone())
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _ctx: &mut impl InitContext<Self>) -> bool {
        self.rate = config.sample_rate.round() as u32;
        self.singer = Singer::new(config.sample_rate);
        self.planned_from = None;
        self.refresh_lyrics();
        true
    }

    fn reset(&mut self) {
        self.singer.silence();
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, ctx: &mut impl ProcessContext<Self>) -> ProcessStatus {
        self.refresh_lyrics();

        // start the lyrics over when the song starts playing, or on request
        let playing = ctx.transport().playing;
        if (playing && !self.was_playing) || self.shared.restart.swap(false, Ordering::Relaxed) {
            self.singer.next = 0;
        }
        if !playing && self.was_playing {
            self.singer.silence();
        }
        self.was_playing = playing;

        let c = self.controls();
        let mut event = ctx.next_event();
        for (i, mut frame) in buffer.iter_samples().enumerate() {
            while let Some(e) = event {
                if e.timing() > i as u32 {
                    break;
                }
                match e {
                    NoteEvent::NoteOn { note, velocity, .. } => self.singer.note_on(&self.syllables, note, velocity),
                    NoteEvent::NoteOff { note, .. } => self.singer.note_off(note),
                    NoteEvent::MidiPitchBend { value, .. } => self.singer.set_bend(value * 2.0 - 1.0),
                    NoteEvent::MidiCC { cc: 1, value, .. } => self.singer.set_wheel(value),
                    NoteEvent::MidiCC { cc: 120 | 123, .. } => self.singer.silence(),
                    _ => {}
                }
                event = ctx.next_event();
            }
            let x = self.singer.next(&self.syllables, &c);
            for s in frame.iter_mut() {
                *s = x;
            }
        }
        self.shared.next.store(self.singer.next, Ordering::Relaxed);
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for ZackPlugin {
    const CLAP_ID: &'static str = "com.github.lostfile1.zack";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Old-school speech synth that sings your lyrics, one syllable per note");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Mono, ClapFeature::Stereo];
}

impl Vst3Plugin for ZackPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"ZackSpeechSynth1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_clap!(ZackPlugin);
nih_export_vst3!(ZackPlugin);

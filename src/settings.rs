//! Sound settings as command-line style options, shared by the command line,
//! interactive mode, saved voices and the web page.
//!
//! Every option is a name and an optional value, as in `--pitch 80` or
//! `--reverse`. A saved voice is just a line of them.

use crate::markup::beats;
use crate::render::{voice_preset, VOICES};
use crate::Zack;

/// Options that take no value.
pub const FLAGS: &[&str] = &["monotone", "reverse"];

/// Every option this module understands, without the leading `--`.
pub const NAMES: &[&str] = &[
    "voice", "pitch", "speed", "mouth", "throat", "monotone", "rate", "bits", "bpm", "transpose", "vibrato",
    "vibrato-rate", "glide", "harmony", "downsample", "stutter", "gate", "reverse",
];

pub const CHORDS: &[(&str, &[f32])] = &[
    ("maj", &[0.0, 4.0, 7.0]),
    ("min", &[0.0, 3.0, 7.0]),
    ("dim", &[0.0, 3.0, 6.0]),
    ("sus4", &[0.0, 5.0, 7.0]),
    ("maj7", &[0.0, 4.0, 7.0, 11.0]),
    ("min7", &[0.0, 3.0, 7.0, 10.0]),
    ("fifth", &[0.0, 7.0]),
    ("octave", &[0.0, 12.0]),
];

/// Saved voices: name and the options it stands for.
#[derive(Clone, Debug, Default)]
pub struct Saved(pub Vec<(String, String)>);

impl Saved {
    /// Read a voices file: `name = --pitch 70 --throat 0.85`, `;` comments.
    pub fn parse(text: &str) -> Saved {
        Saved(
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with(';'))
                .filter_map(|l| l.split_once('='))
                .map(|(n, o)| (n.trim().to_ascii_lowercase(), o.trim().to_string()))
                .filter(|(n, _)| !n.is_empty())
                .collect(),
        )
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().rev().find(|(n, _)| n == name).map(|(_, o)| o.as_str())
    }

    /// Add or replace one, and return the whole file's new text.
    pub fn with(&self, name: &str, options: &str, old_text: &str) -> String {
        let mut out: Vec<String> = old_text
            .lines()
            .filter(|l| {
                let t = l.trim();
                t.starts_with(';') || t.split_once('=').map(|(n, _)| n.trim().to_ascii_lowercase() != name).unwrap_or(true)
            })
            .map(str::to_string)
            .collect();
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
        }
        if out.is_empty() {
            out.push("; Zack saved voices. Use one with: zack --voice NAME \"text\"".into());
        }
        out.push(format!("{name} = {options}"));
        out.join("\n") + "\n"
    }
}

/// Check a name is fit to save a voice under.
pub fn check_voice_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 32 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("'{name}': a voice name is letters, digits, - and _ only"));
    }
    if name == "random" || VOICES.iter().any(|(n, _)| *n == name) {
        return Err(format!("'{name}' is a built-in voice; pick another name"));
    }
    Ok(())
}

/// Split "--pitch 70 --reverse" into (name, value) pairs.
pub fn split_options(text: &str) -> Result<Vec<(String, Option<String>)>, String> {
    let mut out = Vec::new();
    let mut words = text.split_whitespace().peekable();
    while let Some(w) = words.next() {
        let name = w.strip_prefix("--").ok_or_else(|| format!("'{w}' is not an option (they start with --)"))?;
        let value = if FLAGS.contains(&name) { None } else { words.next().map(str::to_string) };
        out.push((name.to_string(), value));
    }
    Ok(out)
}

fn num(name: &str, v: &str, lo: f32, hi: f32) -> Result<f32, String> {
    let n: f32 = v.parse().map_err(|_| format!("--{name}: '{v}' is not a number"))?;
    if !(lo..=hi).contains(&n) {
        return Err(format!("--{name} {v} is out of range ({lo} to {hi})"));
    }
    Ok(n)
}

fn on_off(name: &str, v: Option<&str>) -> Result<bool, String> {
    match v.map(|s| s.to_ascii_lowercase()) {
        None => Ok(true),
        Some(s) if ["on", "yes", "1", "true"].contains(&s.as_str()) => Ok(true),
        Some(s) if ["off", "no", "0", "false"].contains(&s.as_str()) => Ok(false),
        Some(s) => Err(format!("--{name}: '{s}' should be on or off")),
    }
}

/// Small random number source, so the library needs no clock or crate.
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f32 {
        // splitmix64: nearby seeds (clock readings) still give unrelated numbers
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32, step: f32) -> f32 {
        ((lo + (hi - lo) * self.next()) / step).round() * step
    }
}

/// Apply one option to `z`. `saved` resolves saved voice names and `rng`
/// serves `--voice random`.
pub fn apply(z: &mut Zack, name: &str, value: Option<&str>, saved: &Saved, rng: &mut Rng) -> Result<(), String> {
    apply_depth(z, name, value, saved, rng, 0)
}

fn apply_depth(z: &mut Zack, name: &str, value: Option<&str>, saved: &Saved, rng: &mut Rng, depth: u32) -> Result<(), String> {
    let name = name.trim_start_matches('-');
    if FLAGS.contains(&name) {
        let on = on_off(name, value)?;
        match name {
            "monotone" => z.voice.monotone = on,
            _ => z.fx.reverse = on,
        }
        return Ok(());
    }
    if !NAMES.contains(&name) {
        return Err(format!("unknown option --{name}"));
    }
    let v = value.ok_or_else(|| format!("--{name} needs a value"))?;
    match name {
        "voice" => {
            let v = v.to_ascii_lowercase();
            if let Some(p) = voice_preset(&v) {
                z.voice = p;
            } else if v == "random" {
                z.voice = crate::Voice {
                    pitch: rng.range(60.0, 220.0, 1.0),
                    speed: rng.range(0.8, 1.25, 0.01),
                    mouth: rng.range(0.8, 1.35, 0.01),
                    throat: rng.range(0.8, 1.25, 0.01),
                    monotone: rng.next() < 0.15,
                };
            } else if let Some(opts) = saved.get(&v) {
                if depth > 4 {
                    return Err(format!("saved voice '{v}' refers to itself"));
                }
                z.voice = crate::Voice::default();
                for (n, val) in split_options(opts).map_err(|e| format!("saved voice '{v}': {e}"))? {
                    apply_depth(z, &n, val.as_deref(), saved, rng, depth + 1).map_err(|e| format!("saved voice '{v}': {e}"))?;
                }
            } else {
                return Err(format!("no voice called '{v}' (try --list-voices)"));
            }
        }
        "pitch" => z.voice.pitch = num(name, v, 20.0, 1000.0)?,
        "speed" => z.voice.speed = num(name, v, 0.1, 10.0)?,
        "mouth" => z.voice.mouth = num(name, v, 0.3, 3.0)?,
        "throat" => z.voice.throat = num(name, v, 0.3, 3.0)?,
        "rate" => z.opts.rate = num(name, v, 8000.0, 192000.0)? as u32,
        "bits" => z.opts.bits = num(name, v, 1.0, 16.0)? as u8,
        "bpm" => z.opts.bpm = num(name, v, 10.0, 1000.0)?,
        "transpose" => z.opts.transpose = num(name, v, -48.0, 48.0)?,
        "vibrato" => z.opts.vibrato = num(name, v, 0.0, 12.0)?,
        "vibrato-rate" => z.opts.vibrato_rate = num(name, v, 0.1, 40.0)?,
        "glide" => z.opts.glide = num(name, v, 0.0, 5000.0)?,
        "downsample" => z.fx.downsample = num(name, v, 1.0, 64.0)? as u32,
        "gate" => z.fx.gate = if v == "off" { None } else { Some(beats(v).ok_or_else(|| format!("--gate: '{v}' is not a length in beats (try 1/4)"))?) },
        "stutter" => {
            z.fx.stutter = if v == "off" {
                None
            } else {
                let (s, e) = v.split_once(':').unwrap_or((v, "1"));
                let len = |x: &str| beats(x).ok_or_else(|| format!("--stutter: '{v}' is not a length in beats (try 1/4 or 1/8:2)"));
                Some((len(s)?, len(e)?))
            }
        }
        "harmony" => {
            z.harmony = if v == "off" {
                Vec::new()
            } else if let Some((_, c)) = CHORDS.iter().find(|(n, _)| *n == v) {
                c.to_vec()
            } else {
                let h = v
                    .split(',')
                    .map(|p| match p.trim().parse::<f32>() {
                        Ok(n) if (-36.0..=36.0).contains(&n) => Ok(n),
                        _ => Err(format!("--harmony: '{p}' is not a semitone offset or chord name")),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if h.len() > 8 {
                    return Err("--harmony: 8 voices at most".into());
                }
                h
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn n(v: f32) -> String {
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Everything about `z` that differs from a fresh Zack, as options.
pub fn describe(z: &Zack) -> String {
    let d = Zack::new();
    let mut o: Vec<String> = Vec::new();
    let mut f = |name: &str, a: f32, b: f32| {
        if (a - b).abs() > 1e-4 {
            o.push(format!("--{name} {}", n(a)));
        }
    };
    f("pitch", z.voice.pitch, d.voice.pitch);
    f("speed", z.voice.speed, d.voice.speed);
    f("mouth", z.voice.mouth, d.voice.mouth);
    f("throat", z.voice.throat, d.voice.throat);
    f("rate", z.opts.rate as f32, d.opts.rate as f32);
    f("bits", z.opts.bits as f32, d.opts.bits as f32);
    f("bpm", z.opts.bpm, d.opts.bpm);
    f("transpose", z.opts.transpose, d.opts.transpose);
    f("vibrato", z.opts.vibrato, d.opts.vibrato);
    f("vibrato-rate", z.opts.vibrato_rate, d.opts.vibrato_rate);
    f("glide", z.opts.glide, d.opts.glide);
    f("downsample", z.fx.downsample.max(1) as f32, 1.0);
    if z.voice.monotone {
        o.push("--monotone".into());
    }
    if !z.harmony.is_empty() {
        o.push(format!("--harmony {}", z.harmony.iter().map(|&h| n(h)).collect::<Vec<_>>().join(",")));
    }
    if let Some((s, e)) = z.fx.stutter {
        o.push(format!("--stutter {}:{}", n(s), n(e)));
    }
    if let Some(g) = z.fx.gate {
        o.push(format!("--gate {}", n(g)));
    }
    if z.fx.reverse {
        o.push("--reverse".into());
    }
    o.join(" ")
}

/// Just the voice part of `describe`, for printing a random voice.
pub fn describe_voice(z: &Zack) -> String {
    let mut v = Zack::new();
    v.voice = z.voice.clone();
    describe(&v)
}

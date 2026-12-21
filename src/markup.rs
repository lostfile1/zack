//! Input markup: plain text, `[RAW PHONEMES]` and `<note>` tags.

use crate::phonemes::PHONEMES;
use crate::reciter::{parse_phs, Reciter};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PauseKind {
    Comma,
    Period,
    Question,
    Exclaim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Token {
    /// Start of a word. The number indexes the word list from `parse_words`
    /// (`u32::MAX` when the word came from raw phonemes).
    Word(u32),
    Phon { id: usize, stress: bool },
    Pause(PauseKind),
    /// `<c4>`, `<c4:2 vib>`, `<>`: set the pitch (None = back to speech) and,
    /// with `beats`, sing everything up to the next tag in exactly that time.
    Note { hz: Option<f32>, beats: Option<f32>, fx: NoteFx },
    /// `<r:1>`: silence for that many beats.
    Rest(f32),
}

/// Per-note expression, written as words after the note in a tag:
/// `<c4:1 vib slide vol=0.6 acc>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteFx {
    /// Vibrato depth in semitones. `Some(0.0)` turns it off for this note and
    /// `Some(DEFAULT)` means "the usual amount".
    pub vib: Option<f32>,
    /// Slide into this note over this many milliseconds; same conventions.
    pub slide: Option<f32>,
    /// Loudness, 1.0 = normal.
    pub vol: f32,
    /// Hit the start of the note harder.
    pub accent: bool,
}

impl NoteFx {
    /// Stands for "the usual amount" in `vib` and `slide`.
    pub const DEFAULT: f32 = -1.0;
}

impl Default for NoteFx {
    fn default() -> Self {
        NoteFx { vib: None, slide: None, vol: 1.0, accent: false }
    }
}

/// "c4", "f#3", "bb2" -> Hz (A4 = 440).
pub fn note_hz(s: &str) -> Option<f32> {
    let b = s.as_bytes();
    let mut semi = match b.first()?.to_ascii_lowercase() {
        b'c' => 0,
        b'd' => 2,
        b'e' => 4,
        b'f' => 5,
        b'g' => 7,
        b'a' => 9,
        b'b' => 11,
        _ => return None,
    };
    let mut i = 1;
    match b.get(1) {
        Some(b'#') => {
            semi += 1;
            i = 2;
        }
        Some(b'b') => {
            semi -= 1;
            i = 2;
        }
        _ => {}
    }
    let oct: i32 = s[i..].parse().ok()?;
    if !(-1..=9).contains(&oct) {
        return None;
    }
    let midi = 12 * (oct + 1) + semi;
    Some(440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0))
}

pub fn note_name(hz: f32) -> String {
    const N: [&str; 12] = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"];
    let midi = (69.0 + 12.0 * (hz / 440.0).log2()).round() as i32;
    format!("{}{}", N[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

/// "2", "0.5" or "1/4" -> beats.
pub fn beats(s: &str) -> Option<f32> {
    let v = match s.split_once('/') {
        Some((a, b)) => a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?,
        None => s.trim().parse::<f32>().ok()?,
    };
    (v.is_finite() && v > 0.0).then_some(v)
}

fn flag(word: &str, fx: &mut NoteFx) -> Option<()> {
    let (k, v) = match word.split_once('=') {
        Some((k, v)) => (k, Some(v.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.0)?)),
        None => (word, None),
    };
    match (k.to_ascii_lowercase().as_str(), v) {
        ("vib", Some(n)) if n <= 12.0 => fx.vib = Some(n),
        ("vib", None) => fx.vib = Some(NoteFx::DEFAULT),
        ("novib", None) => fx.vib = Some(0.0),
        ("slide", Some(n)) if n <= 5000.0 => fx.slide = Some(n),
        ("slide", None) => fx.slide = Some(NoteFx::DEFAULT),
        ("noslide", None) => fx.slide = Some(0.0),
        ("vol", Some(n)) if n <= 2.0 => fx.vol = n,
        ("acc" | "accent", None) => fx.accent = true,
        _ => return None,
    }
    Some(())
}

fn tag(body: &str) -> Result<Token, String> {
    let bad = || format!("bad tag <{body}>: use <c4>, <c#4:1>, <c4:1 vib slide vol=0.5 acc>, <r:1/2> or <>");
    let mut words = body.split_whitespace();
    let head = words.next().unwrap_or("");
    let (note, len) = match head.split_once(':') {
        Some((n, l)) => (n, Some(beats(l).ok_or_else(bad)?)),
        None => (head, None),
    };
    let mut fx = NoteFx::default();
    for w in words {
        flag(w, &mut fx).ok_or_else(|| format!("bad tag <{body}>: '{w}' is not one of vib, vib=0.5, novib, slide, slide=80, noslide, vol=0.7, acc"))?;
    }
    if note.eq_ignore_ascii_case("r") {
        if fx != NoteFx::default() {
            return Err(format!("bad tag <{body}>: a rest takes no expression words"));
        }
        return Ok(Token::Rest(len.ok_or_else(bad)?));
    }
    let hz = if note.is_empty() { None } else { Some(note_hz(note).ok_or_else(bad)?) };
    Ok(Token::Note { hz, beats: len, fx })
}

/// The expression words of a tag, as written: " vib slide=80 vol=0.5 acc".
pub fn fx_words(fx: &NoteFx) -> String {
    let mut s = String::new();
    let amount = |name: &str, off: &str, v: Option<f32>, s: &mut String| match v {
        None => {}
        Some(0.0) => s.push_str(&format!(" {off}")),
        Some(n) if n == NoteFx::DEFAULT => s.push_str(&format!(" {name}")),
        Some(n) => s.push_str(&format!(" {name}={n}")),
    };
    amount("vib", "novib", fx.vib, &mut s);
    amount("slide", "noslide", fx.slide, &mut s);
    if fx.vol != 1.0 {
        s.push_str(&format!(" vol={}", fx.vol));
    }
    if fx.accent {
        s.push_str(" acc");
    }
    s
}

fn raw(body: &str, out: &mut Vec<Token>) -> Result<(), String> {
    for t in body.split_whitespace() {
        match t {
            "," => out.push(Token::Pause(PauseKind::Comma)),
            "." => out.push(Token::Pause(PauseKind::Period)),
            "?" => out.push(Token::Pause(PauseKind::Question)),
            "!" => out.push(Token::Pause(PauseKind::Exclaim)),
            "|" => out.push(Token::Word(u32::MAX)),
            _ => out.extend(parse_phs(t)?.into_iter().map(|(id, stress)| Token::Phon { id, stress })),
        }
    }
    Ok(())
}

/// Parse a whole input string.
pub fn parse(input: &str, reciter: &Reciter) -> Result<Vec<Token>, String> {
    parse_words(input, reciter, &mut Vec::new())
}

/// Like `parse`, and also collects the spelled words that `Token::Word` points at.
pub fn parse_words(input: &str, reciter: &Reciter, words: &mut Vec<String>) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut rest = input;
    while !rest.is_empty() {
        let Some(p) = rest.find(['[', '<']) else {
            reciter.text(rest, &mut out, words);
            break;
        };
        reciter.text(&rest[..p], &mut out, words);
        let close = if rest.as_bytes()[p] == b'[' { ']' } else { '>' };
        let end = rest[p..].find(close).ok_or_else(|| format!("missing '{close}'"))? + p;
        let body = &rest[p + 1..end];
        if close == ']' {
            raw(body, &mut out)?;
        } else {
            out.push(tag(body)?);
        }
        rest = &rest[end + 1..];
    }
    Ok(out)
}

/// Print tokens back as markup that `parse` accepts.
pub fn to_markup(tokens: &[Token]) -> String {
    let mut s = String::new();
    let mut open = false;
    let mut fresh = false;
    for t in tokens {
        let item = match *t {
            Token::Note { hz, beats, fx } => {
                if open {
                    s.push(']');
                    open = false;
                }
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push('<');
                if let Some(h) = hz {
                    s.push_str(&note_name(h));
                }
                if let Some(b) = beats {
                    s.push_str(&format!(":{b}"));
                }
                if hz.is_some() {
                    s.push_str(&fx_words(&fx));
                }
                s.push('>');
                continue;
            }
            Token::Rest(b) => {
                if open {
                    s.push(']');
                    open = false;
                }
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(&format!("<r:{b}>"));
                continue;
            }
            Token::Word(_) => "|".to_string(),
            Token::Phon { id, stress } => format!("{}{}", PHONEMES[id].name, if stress { "1" } else { "" }),
            Token::Pause(PauseKind::Comma) => ",".into(),
            Token::Pause(PauseKind::Period) => ".".into(),
            Token::Pause(PauseKind::Question) => "?".into(),
            Token::Pause(PauseKind::Exclaim) => "!".into(),
        };
        if !open {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push('[');
            open = true;
            fresh = true;
        }
        if fresh && item == "|" {
            continue;
        }
        if !fresh {
            s.push(' ');
        }
        fresh = false;
        s.push_str(&item);
    }
    if open {
        s.push(']');
    }
    s
}

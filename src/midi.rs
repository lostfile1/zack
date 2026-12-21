//! Turn a Standard MIDI File melody plus lyrics into Zack markup.
//!
//! One syllable is sung per note. Only one track is used and it is treated
//! as a single voice: a new note cuts off the one before it.

use crate::markup::note_name;

pub struct Song {
    /// Markup ready for `Zack::say`.
    pub markup: String,
    /// Tempo from the file, if it has one (only the first tempo is used).
    pub bpm: Option<f32>,
    pub notes: usize,
    /// Which melodic track was used (1-based) and how many there are.
    pub track: usize,
    pub tracks: usize,
}

struct Rd<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.p.checked_add(n).filter(|&e| e <= self.d.len()).ok_or("MIDI file is cut short")?;
        let s = &self.d[self.p..end];
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn var(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for _ in 0..4 {
            let b = self.u8()?;
            v = (v << 7) | (b & 0x7f) as u64;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("bad MIDI variable-length number".into())
    }
}

#[derive(Default)]
struct Track {
    notes: Vec<(u64, u64, u8, u8)>, // start tick, end tick, key, velocity
    lyrics: Vec<(u64, String)>,
    tempo: Option<(u64, u32)>,
}

fn track(d: &[u8]) -> Result<Track, String> {
    let mut r = Rd { d, p: 0 };
    let mut t = Track::default();
    let mut now = 0u64;
    let mut status = 0u8;
    let mut active: Option<(u64, u8, u8)> = None;
    while r.p < d.len() {
        now += r.var()?;
        let mut b = r.u8()?;
        if b < 0x80 {
            // running status: this byte is already data
            r.p -= 1;
            b = status;
            if b < 0x80 {
                return Err("bad MIDI event".into());
            }
        } else if b < 0xf0 {
            status = b;
        }
        match b & 0xf0 {
            0x80 | 0x90 => {
                let key = r.u8()?;
                let vel = r.u8()?;
                let on = b & 0xf0 == 0x90 && vel > 0;
                if on || active.is_some_and(|(_, k, _)| k == key) {
                    if let Some((start, k, v)) = active.take() {
                        if now > start {
                            t.notes.push((start, now, k, v));
                        }
                    }
                }
                if on {
                    active = Some((now, key, vel));
                }
            }
            0xa0 | 0xb0 | 0xe0 => {
                r.take(2)?;
            }
            0xc0 | 0xd0 => {
                r.take(1)?;
            }
            _ => match b {
                0xff => {
                    let kind = r.u8()?;
                    let len = r.var()? as usize;
                    let data = r.take(len)?;
                    match kind {
                        0x05 => t.lyrics.push((now, String::from_utf8_lossy(data).into_owned())),
                        0x51 if len == 3 && t.tempo.is_none() => {
                            t.tempo = Some((now, u32::from_be_bytes([0, data[0], data[1], data[2]])))
                        }
                        _ => {}
                    }
                }
                0xf0 | 0xf7 => {
                    let len = r.var()? as usize;
                    r.take(len)?;
                }
                _ => return Err("unsupported MIDI event".into()),
            },
        }
    }
    if let Some((start, k, v)) = active {
        if now > start {
            t.notes.push((start, now, k, v));
        }
    }
    Ok(t)
}

/// Split lyrics into syllables at spaces and hyphens, keeping `[RAW PHONEMES]` whole.
pub fn syllables(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut raw = false;
    for c in text.chars() {
        match c {
            '[' => raw = true,
            ']' => raw = false,
            '<' | '>' => continue,
            _ => {}
        }
        if !raw && (c.is_whitespace() || c == '-') {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn num(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// `which` picks a melodic track (1-based, counting only tracks that have notes).
pub fn to_markup(data: &[u8], lyrics: &str, which: Option<usize>) -> Result<Song, String> {
    let mut r = Rd { d: data, p: 0 };
    if r.take(4)? != b"MThd" {
        return Err("not a MIDI file".into());
    }
    let hlen = r.u32()? as usize;
    let h = r.take(hlen)?;
    if h.len() < 6 {
        return Err("bad MIDI header".into());
    }
    let div = u16::from_be_bytes([h[4], h[5]]);
    if div & 0x8000 != 0 || div == 0 {
        return Err("MIDI files with SMPTE timing are not supported".into());
    }
    let mut tracks = Vec::new();
    while r.p + 8 <= data.len() {
        let id = r.take(4)?;
        let len = r.u32()? as usize;
        let body = r.take(len)?;
        if id == b"MTrk" {
            tracks.push(track(body)?);
        }
    }
    let tempo = tracks.iter().filter_map(|t| t.tempo).min_by_key(|t| t.0);
    let bpm = tempo.map(|(_, us)| 60_000_000.0 / us.max(1) as f32);
    let melodic: Vec<&Track> = tracks.iter().filter(|t| !t.notes.is_empty()).collect();
    if melodic.is_empty() {
        return Err("the MIDI file has no notes".into());
    }
    let pick = which.unwrap_or(1);
    let t = *melodic
        .get(pick.wrapping_sub(1))
        .ok_or_else(|| format!("--track {pick}: the file only has {} track(s) with notes", melodic.len()))?;

    let words = syllables(lyrics);
    // velocity becomes loudness, relative to the loudest note
    let loudest = t.notes.iter().map(|n| n.3).max().unwrap_or(127).max(1) as f64;
    let mut out = String::new();
    let mut cursor = 0u64;
    for (i, &(start, end, key, vel)) in t.notes.iter().enumerate() {
        if start > cursor {
            out.push_str(&format!("<r:{}> ", num((start - cursor) as f64 / div as f64)));
        }
        let syl = if !words.is_empty() {
            words.get(i).cloned()
        } else {
            t.lyrics.iter().find(|l| l.0 == start).map(|l| l.1.chars().filter(|c| c.is_alphabetic() || *c == '\'').collect::<String>())
        };
        let syl = syl.filter(|s| !s.is_empty()).unwrap_or_else(|| "la".into());
        let hz = 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0);
        let vol = (vel as f64 / loudest * 100.0).round() / 100.0;
        let vol = if vol < 1.0 { format!(" vol={}", num(vol.max(0.05))) } else { String::new() };
        out.push_str(&format!("<{}:{}{vol}>{} ", note_name(hz), num((end - start) as f64 / div as f64), syl));
        cursor = end;
    }
    Ok(Song { markup: out.trim_end().to_string(), bpm, notes: t.notes.len(), track: pick, tracks: melodic.len() })
}

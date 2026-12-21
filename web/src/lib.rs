//! The thin layer between the browser page and Zack.
//!
//! No bindgen: the page writes bytes into buffers this module owns, calls
//! `zack_run`, and reads the result back out of linear memory.
//!
//! Input buffer 0 holds `settings\ntext`, where settings look like
//! `voice=robot;pitch=110;bits=4`. Buffer 1 holds a MIDI file.

use std::cell::RefCell;
use zack::{voice_preset, Fx, Options, Voice, Zack};

#[derive(Default)]
struct State {
    input: Vec<u8>,
    midi: Vec<u8>,
    pcm: Vec<i16>,
    text: String,
    zack: Option<Zack>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Resize buffer `which` (0 = input text, 1 = MIDI file) and return where to write it.
#[no_mangle]
pub extern "C" fn zack_buf(which: u32, len: usize) -> *mut u8 {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let b = if which == 1 { &mut s.midi } else { &mut s.input };
        b.clear();
        b.resize(len, 0);
        b.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn zack_pcm() -> *const i16 {
    STATE.with(|s| s.borrow().pcm.as_ptr())
}

#[no_mangle]
pub extern "C" fn zack_pcm_len() -> usize {
    STATE.with(|s| s.borrow().pcm.len())
}

#[no_mangle]
pub extern "C" fn zack_text() -> *const u8 {
    STATE.with(|s| s.borrow().text.as_ptr())
}

#[no_mangle]
pub extern "C" fn zack_text_len() -> usize {
    STATE.with(|s| s.borrow().text.len())
}

fn configure(z: &mut Zack, settings: &str) -> Result<Option<usize>, String> {
    z.voice = Voice::default();
    z.opts = Options::default();
    z.fx = Fx::default();
    z.harmony.clear();
    let mut track = None;
    let pairs: Vec<(&str, &str)> = settings.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    // the preset goes first so the sliders can override it
    if let Some((_, name)) = pairs.iter().find(|(k, _)| *k == "voice") {
        z.voice = voice_preset(name).ok_or_else(|| format!("no voice called '{name}'"))?;
    }
    for (k, v) in pairs {
        let num = |lo: f32, hi: f32| v.parse::<f32>().map(|n| n.clamp(lo, hi)).map_err(|_| format!("{k}: '{v}' is not a number"));
        match k {
            "voice" => {}
            "pitch" => z.voice.pitch = num(20.0, 1000.0)?,
            "speed" => z.voice.speed = num(0.1, 10.0)?,
            "mouth" => z.voice.mouth = num(0.3, 3.0)?,
            "throat" => z.voice.throat = num(0.3, 3.0)?,
            "monotone" => z.voice.monotone = z.voice.monotone || v == "1",
            "rate" => z.opts.rate = num(8000.0, 96000.0)? as u32,
            "bits" => z.opts.bits = num(1.0, 16.0)? as u8,
            "bpm" => z.opts.bpm = num(10.0, 1000.0)?,
            "transpose" => z.opts.transpose = num(-48.0, 48.0)?,
            "vibrato" => z.opts.vibrato = num(0.0, 12.0)?,
            "vibrato_rate" => z.opts.vibrato_rate = num(0.1, 40.0)?,
            "glide" => z.opts.glide = num(0.0, 5000.0)?,
            "downsample" => z.fx.downsample = num(1.0, 64.0)? as u32,
            "reverse" => z.fx.reverse = v == "1",
            "gate" => z.fx.gate = Some(num(0.01, 64.0)?),
            "stutter" => {
                let (a, b) = v.split_once(':').unwrap_or((v, "1"));
                let p = |s: &str| s.parse::<f32>().map(|n| n.clamp(0.01, 64.0)).map_err(|_| format!("stutter: '{v}' is not a length"));
                z.fx.stutter = Some((p(a)?, p(b)?));
            }
            "harmony" => {
                for part in v.split(',').filter(|p| !p.is_empty()).take(8) {
                    z.harmony.push(part.parse::<f32>().map_err(|_| format!("harmony: '{part}' is not a number"))?.clamp(-36.0, 36.0));
                }
            }
            "track" => track = Some(num(1.0, 1000.0)? as usize),
            _ => return Err(format!("unknown setting '{k}'")),
        }
    }
    Ok(track)
}

fn run(s: &mut State, mode: u32) -> Result<(), String> {
    let input = String::from_utf8_lossy(&s.input).into_owned();
    let (settings, text) = input.split_once('\n').unwrap_or((&input, ""));
    let z = s.zack.get_or_insert_with(Zack::new);
    let track = configure(z, settings)?;
    s.pcm.clear();
    s.text.clear();
    match mode {
        // text -> sound
        0 => {
            if text.trim().is_empty() {
                return Err("Type something for Zack to say.".into());
            }
            s.pcm = z.say(text)?;
            if s.pcm.is_empty() {
                return Err("There was nothing in that to say.".into());
            }
        }
        // text -> phoneme markup
        1 => s.text = z.phonemes(text)?,
        // MIDI + lyrics -> markup; first line carries what was found
        2 => {
            let song = zack::midi::to_markup(&s.midi, text, track)?;
            s.text = format!(
                "bpm={};notes={};track={};tracks={}\n{}",
                song.bpm.map(|b| b.to_string()).unwrap_or_default(),
                song.notes,
                song.track,
                song.tracks,
                song.markup
            );
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(())
}

/// Returns 0 on success. On failure returns 1 and the text buffer holds the reason.
#[no_mangle]
pub extern "C" fn zack_run(mode: u32) -> i32 {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        match run(&mut s, mode) {
            Ok(()) => 0,
            Err(e) => {
                s.pcm.clear();
                s.text = e;
                1
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(which: u32, data: &[u8]) {
        let p = zack_buf(which, data.len());
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len()) };
    }
    fn text() -> String {
        let (p, n) = (zack_text(), zack_text_len());
        String::from_utf8(unsafe { std::slice::from_raw_parts(p, n) }.to_vec()).unwrap()
    }

    #[test]
    fn speak_phonemes_and_errors() {
        put(0, b"voice=robot;rate=44100;bits=4;bpm=120;harmony=0,7;stutter=0.25:1\n<c4:1>hel <e4:1>lo");
        assert_eq!(zack_run(0), 0);
        assert_eq!(zack_pcm_len(), 44100);

        put(0, b"\nhello world");
        assert_eq!(zack_run(1), 0);
        assert_eq!(text(), "[HH EH L OW1 | W ER1 L D]");

        put(0, b"pitch=abc\nhello");
        assert_eq!(zack_run(0), 1);
        assert!(text().contains("pitch"));
        assert_eq!(zack_pcm_len(), 0);

        put(0, b"\n   ");
        assert_eq!(zack_run(0), 1);
        put(0, b"\n<zz>");
        assert_eq!(zack_run(0), 1);
        assert!(text().contains("bad tag"));
    }

    #[test]
    fn midi_to_markup() {
        put(1, include_bytes!("../../examples/theme.mid"));
        put(0, b"\nI am Zack");
        assert_eq!(zack_run(2), 0);
        let t = text();
        let (head, score) = t.split_once('\n').unwrap();
        assert_eq!(head, "bpm=120;notes=17;track=1;tracks=1");
        assert!(score.starts_with("<c4:1>I <e4:1>am <g4:2>Zack <r:1> <a4:0.5>la"));
        put(1, b"junk");
        assert_eq!(zack_run(2), 1);
    }
}

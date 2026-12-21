//! The thin layer between the browser page and Zack.
//!
//! No bindgen: the page writes bytes into buffers this module owns, calls
//! `zack_run`, and reads the result back out of linear memory.
//!
//! Input buffer 0 holds `settings\ntext`, where settings look like
//! `voice=robot;pitch=110;bits=4`. Buffer 1 holds a MIDI file.

use std::cell::RefCell;
use zack::settings::{self, Rng, Saved};
use zack::{Fx, Options, Voice, Zack};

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
    let (saved, mut rng) = (Saved::default(), Rng(1));
    // the preset goes first so the sliders can override it
    let mut ordered = pairs.clone();
    ordered.sort_by_key(|(k, _)| *k != "voice");
    for (k, v) in ordered {
        if k == "track" {
            track = Some(v.parse::<usize>().map_err(|_| format!("track: '{v}' is not a number"))?.clamp(1, 1000));
            continue;
        }
        let name = k.replace('_', "-");
        let value = if settings::FLAGS.contains(&name.as_str()) {
            Some(if v == "1" { "on" } else { "off" })
        } else {
            Some(v)
        };
        settings::apply(z, &name, value, &saved, &mut rng)?;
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

        put(0, b"pitch=5000\nhello");
        assert_eq!(zack_run(0), 1);
        assert!(text().contains("out of range"));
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

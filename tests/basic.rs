use zack::markup::note_hz;
use zack::reciter::number_words;
use zack::Zack;

fn ph(z: &Zack, s: &str) -> String {
    z.phonemes(s).unwrap()
}

#[test]
fn dictionary() {
    let z = Zack::new();
    assert_eq!(ph(&z, "hello"), "[HH EH L OW1]");
    // hand-tuned entries beat the generated list: little words stay unstressed
    assert_eq!(ph(&z, "the and of"), "[DH AX | AE N D | AH V]");
    // words the spelling rules could never get right
    assert_eq!(ph(&z, "colonel"), "[K ER1 N AX L]");
    assert_eq!(ph(&z, "yacht"), "[Y AA1 T]");
    assert_eq!(ph(&z, "enough"), "[IH N AH1 F]");
    assert_eq!(ph(&z, "Don't"), "[D OW1 N T]");
    assert_eq!(ph(&z, "robots"), "[R OW1 B AA T S]");
    assert_eq!(ph(&z, "xqz"), "[EH1 K S K Y UW1 Z IY1]");
}

#[test]
fn spelling_rules() {
    use zack::phonemes::PHONEMES;
    let r = zack::reciter::Reciter::new();
    let rules = |w: &str| {
        r.by_rules(w).iter().map(|&(id, s)| format!("{}{}", PHONEMES[id].name, if s { "1" } else { "" })).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(rules("make"), "M EY1 K");
    assert_eq!(rules("table"), "T EY1 B AX L");
    assert_eq!(rules("night"), "N AY1 T");
    assert_eq!(rules("station"), "S T EY1 SH AX N");
    assert_eq!(rules("happy"), "HH AE1 P IY");
    assert_eq!(rules("names"), "N EY1 M Z");
    assert_eq!(rules("walked"), "W AO1 K T");
    // made-up words still get said
    let z = Zack::new();
    assert_eq!(ph(&z, "blorptastic"), "[B L AO1 R P T AE S T IH K]");
}

#[test]
fn numbers() {
    assert_eq!(number_words(1234).join(" "), "one thousand two hundred thirty four");
    assert_eq!(number_words(0), ["zero"]);
    assert_eq!(number_words(1_000_005).join(" "), "one million five");
    let z = Zack::new();
    assert_eq!(ph(&z, "3.5"), ph(&z, "three point five"));
}

#[test]
fn markup_round_trip() {
    let z = Zack::new();
    let src = "Hello, world! <c4:1>la <r:1/2> <e4>hey<> bye?";
    let sound = |t: Vec<zack::Token>| t.into_iter().filter(|t| !matches!(t, zack::Token::Word(_))).collect::<Vec<_>>();
    let a = sound(z.tokens(src).unwrap());
    let b = sound(z.tokens(&z.phonemes(src).unwrap()).unwrap());
    assert_eq!(a, b);
    assert!(z.tokens("[XX]").is_err());
    assert!(z.tokens("<h9>").is_err());
    assert!(z.tokens("[HH").is_err());
}

#[test]
fn notes() {
    assert!((note_hz("a4").unwrap() - 440.0).abs() < 0.01);
    assert!((note_hz("c4").unwrap() - 261.63).abs() < 0.01);
    assert!((note_hz("bb3").unwrap() - note_hz("a#3").unwrap()).abs() < 0.01);
}

#[test]
fn speech_makes_sound() {
    let z = Zack::new();
    let s = z.say("testing one two three").unwrap();
    assert!(s.len() > 10_000);
    assert!(s.iter().any(|&v| v.abs() > 8000));
}

#[test]
fn singing_is_sample_exact() {
    let mut z = Zack::new();
    for (rate, bpm, speed) in [(22050, 120.0, 1.0), (44100, 97.0, 1.3), (48000, 133.0, 0.7)] {
        z.opts.rate = rate;
        z.opts.bpm = bpm;
        z.voice.speed = speed;
        // 8 beats of mixed notes, rests and consonant-only syllables
        let s = z.say("<c4:1>zack <e4:1/2>is <g4:1/2>a <c5:2>machine <r:1> <g4:1>[S] <c4:2>days").unwrap();
        let want = (8.0 * 60.0 / bpm as f64 * rate as f64).round() as i64;
        assert!((s.len() as i64 - want).abs() <= 1, "{rate} Hz: {} vs {want}", s.len());
    }
}

#[test]
fn bit_depth_is_respected() {
    let mut z = Zack::new();
    z.opts.bits = 4;
    let s = z.say("hello").unwrap();
    let mut levels: Vec<i16> = s.clone();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() <= 15, "{} levels", levels.len());
}

// ---------------------------------------------------------------- music features

fn pitch_of(s: &[i16], rate: f32) -> f32 {
    // autocorrelation pitch estimate
    let x: Vec<f32> = s.iter().map(|&v| v as f32).collect();
    let (mut best, mut lag) = (0.0, 1);
    for l in (rate / 800.0) as usize..(rate / 60.0) as usize {
        let c: f32 = x.iter().zip(&x[l..]).map(|(a, b)| a * b).sum();
        if c > best {
            best = c;
            lag = l;
        }
    }
    rate / lag as f32
}

#[test]
fn sung_pitch_is_right() {
    let mut z = Zack::new();
    z.opts.bits = 16;
    z.opts.bpm = 60.0;
    let s = z.say("<a3:1>[AA]").unwrap();
    let p = pitch_of(&s[4000..12000], 22050.0);
    assert!((p - 220.0).abs() < 3.0, "{p}");
}

#[test]
fn vibrato_and_glide_keep_length() {
    let mut z = Zack::new();
    let src = "<c4:1>la <g4:1>la <r:1> <c4:1>la";
    let plain = z.say(src).unwrap();
    z.opts.vibrato = 0.5;
    z.opts.glide = 80.0;
    let wobbly = z.say(src).unwrap();
    assert_eq!(plain.len(), wobbly.len());
    assert_ne!(plain, wobbly);
}

#[test]
fn glide_starts_at_previous_note() {
    let mut z = Zack::new();
    z.opts.bpm = 60.0;
    z.opts.glide = 400.0;
    z.opts.vibrato = 1.0;
    let t = z.tokens("<a3:1>[AA] <a4:2>[AA]").unwrap();
    let frames = zack::render::plan(&t, &z.voice, &z.opts);
    let at = |sample: u32| {
        let mut pos = 0;
        frames.iter().find(|f| { pos += f.len; pos > sample }).unwrap().pitch
    };
    assert!((at(1000) - 220.0).abs() < 0.01, "no vibrato yet at the note start");
    assert!((at(22060) - 220.0).abs() < 8.0, "slide begins at the old pitch");
    assert!(at(26000) > 280.0 && at(26000) < 330.0, "halfway up");
    // settled on the new note, wobbling within a semitone either side
    let late: Vec<f32> = (40000..60000).step_by(500).map(at).collect();
    let (lo, hi) = late.iter().fold((f32::MAX, 0f32), |(l, h), &p| (l.min(p), h.max(p)));
    assert!(lo > 440.0 / 1.06 && lo < 425.0 && hi < 440.0 * 1.06 && hi > 455.0, "{lo} {hi}");
}

#[test]
fn harmony_stacks_voices() {
    let mut z = Zack::new();
    let one = z.say("<c4:2>la").unwrap();
    z.harmony = vec![0.0, 4.0, 7.0];
    let three = z.say("<c4:2>la").unwrap();
    assert_eq!(one.len(), three.len());
    assert_ne!(one, three);
    assert!(three.iter().all(|v| v.abs() <= 32000));
}

#[test]
fn effects_keep_length() {
    let mut z = Zack::new();
    let src = "<c4:1>zack <e4:1>is <g4:2>here";
    let dry = z.say(src).unwrap();
    z.fx.reverse = true;
    let rev = z.say(src).unwrap();
    assert_eq!(rev, dry.iter().rev().copied().collect::<Vec<_>>());
    z.fx = zack::Fx { stutter: Some((0.25, 1.0)), ..Default::default() };
    let st = z.say(src).unwrap();
    assert_eq!(st.len(), dry.len());
    let q = (0.25 * 60.0 / 120.0 * 22050.0f64).round() as usize;
    assert_eq!(st[..q], dry[..q]);
    assert_eq!(st[q..2 * q], dry[..q]);
    z.fx = zack::Fx { gate: Some(0.5), ..Default::default() };
    let g = z.say(src).unwrap();
    assert!(g[q * 2 + 10..q * 4 - 10].iter().all(|&v| v == 0));
    z.fx = zack::Fx { downsample: 4, ..Default::default() };
    let d = z.say(src).unwrap();
    assert!(d.chunks(4).all(|c| c.iter().all(|&v| v == c[0])));
}

#[test]
fn one_bit_output() {
    let mut z = Zack::new();
    z.opts.bits = 1;
    let mut s = z.say("hello").unwrap();
    s.sort_unstable();
    s.dedup();
    assert!(s.len() <= 3);
}

#[test]
fn slices_per_word_and_syllable() {
    let z = Zack::new();
    let c = z.slices("Hello, big world. 42").unwrap();
    let names: Vec<&str> = c.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["hello", "big", "world", "forty", "two"]);
    assert!(c.iter().all(|c| c.1.len() > 1000));
    // sung syllables keep their exact length
    let c = z.slices("<c4:1>hel <d4:2>lo there <r:1> <e4:1>[S AA]").unwrap();
    let names: Vec<&str> = c.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["hel", "lo-there", "saa"]);
    assert_eq!(c[0].1.len(), 11025);
    assert_eq!(c[1].1.len(), 22050);
}

fn midi_file(events: &[(u32, &[u8])], div: u16) -> Vec<u8> {
    let mut trk = Vec::new();
    for (delta, ev) in events {
        // deltas here are always < 128 * 128
        if *delta >= 128 {
            trk.push(0x80 | (delta >> 7) as u8);
        }
        trk.push((delta & 0x7f) as u8);
        trk.extend_from_slice(ev);
    }
    trk.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    let mut f = b"MThd\0\0\0\x06\0\0\0\x01".to_vec();
    f.extend_from_slice(&div.to_be_bytes());
    f.extend_from_slice(b"MTrk");
    f.extend_from_slice(&(trk.len() as u32).to_be_bytes());
    f.extend(trk);
    f
}

#[test]
fn midi_melody() {
    // 100 bpm; C4 quarter, (running status) E4 half after a quarter rest, G4 eighth
    let f = midi_file(
        &[
            (0, &[0xff, 0x51, 3, 0x09, 0x27, 0xc0]),
            (0, &[0x90, 60, 100]),
            (96, &[0x80, 60, 0]),
            (96, &[0x90, 64, 100]),
            (192, &[64, 0]),
            (0, &[67, 90]),
            (48, &[0x80, 67, 0]),
        ],
        96,
    );
    let song = zack::midi::to_markup(&f, "hel-lo [W ER1 L D]", None).unwrap();
    assert_eq!(song.markup, "<c4:1>hel <r:1> <e4:2>lo <g4:0.5 vol=0.9>[W ER1 L D]");
    assert!((song.bpm.unwrap() - 100.0).abs() < 0.01);
    // no lyrics: every note gets "la"
    let song = zack::midi::to_markup(&f, "", None).unwrap();
    assert_eq!(song.markup, "<c4:1>la <r:1> <e4:2>la <g4:0.5 vol=0.9>la");
    // and it renders to exactly 4.5 beats
    let mut z = Zack::new();
    z.opts.bpm = 100.0;
    let s = z.say(&song.markup).unwrap();
    assert_eq!(s.len(), (4.5 * 0.6 * 22050.0f64).round() as usize);
    assert!(zack::midi::to_markup(b"nope", "", None).is_err());
    assert!(zack::midi::to_markup(&f, "", Some(2)).is_err());
}

// ---------------------------------------------------------------- per-note expression

#[test]
fn expression_words_parse_and_print() {
    let z = Zack::new();
    let src = "<c4:1 vib slide=120 vol=0.5 acc>la <d4:1 novib noslide>la <e4 vib=0.8>la <>talk";
    let p = z.phonemes(src).unwrap();
    assert!(p.starts_with("<c4:1 vib slide=120 vol=0.5 acc> [L AA1] <d4:1 novib noslide>"), "{p}");
    assert!(p.contains("<e4 vib=0.8>"), "{p}");
    let strip = |t: Vec<zack::Token>| t.into_iter().filter(|t| !matches!(t, zack::Token::Word(_))).collect::<Vec<_>>();
    assert_eq!(strip(z.tokens(src).unwrap()), strip(z.tokens(&p).unwrap()));
    for bad in ["<c4 wobble>", "<c4 vol=9>", "<r:1 vib>", "<c4 vib=-1>", "<c4 slide=x>"] {
        assert!(z.tokens(bad).is_err(), "{bad}");
    }
}

#[test]
fn expression_shapes_the_sound() {
    let mut z = Zack::new();
    z.opts.bpm = 60.0;
    let frames = |z: &Zack, src: &str| zack::render::plan(&z.tokens(src).unwrap(), &z.voice, &z.opts);
    let at = |f: &[zack::render::Frame], sample: u32| {
        let mut pos = 0;
        f.iter().find(|fr| { pos += fr.len; pos > sample }).unwrap().clone()
    };
    // plain: steady pitch and gain
    let f = frames(&z, "<a3:2>[AA]");
    assert!((at(&f, 30000).pitch - 220.0).abs() < 0.01);
    // vib on one note only
    let f = frames(&z, "<a3:2 vib>[AA] <a3:2>[AA]");
    let wob: Vec<f32> = (15000..40000).step_by(300).map(|s| at(&f, s).pitch).collect();
    assert!(wob.iter().any(|p| *p > 224.0) && wob.iter().any(|p| *p < 216.0));
    assert!((at(&f, 44100 + 30000).pitch - 220.0).abs() < 0.01, "the next note is steady");
    // novib beats the global setting
    z.opts.vibrato = 1.0;
    let f = frames(&z, "<a3:2 novib>[AA]");
    assert!((at(&f, 30000).pitch - 220.0).abs() < 0.01);
    z.opts.vibrato = 0.0;
    // slide on one note only
    let f = frames(&z, "<a3:1>[AA] <a4:1 slide=400>[AA] <a3:1>[AA]");
    assert!(at(&f, 22060 + 2000).pitch < 300.0, "slides up into the second note");
    assert!((at(&f, 44100 + 500).pitch - 220.0).abs() < 0.01, "jumps into the third");
    // vol and accent
    let f = frames(&z, "<a3:1 vol=0.5>[AA] <a3:1 acc>[AA]");
    assert!((at(&f, 10000).gain - 0.5).abs() < 1e-6);
    assert!(at(&f, 22050 + 200).gain > 1.4);
    assert!((at(&f, 22050 + 15000).gain - 1.0).abs() < 0.01);
    // and a quieter note really is quieter
    z.opts.bits = 16;
    let s = z.say("<a3:1>[AA] <a3:1 vol=0.25>[AA]").unwrap();
    let peak = |s: &[i16]| s.iter().map(|v| v.unsigned_abs()).max().unwrap() as f32;
    let ratio = peak(&s[25000..40000]) / peak(&s[3000..18000]);
    assert!((ratio - 0.25).abs() < 0.05, "{ratio}");
}

#[test]
fn hold_frame_is_in_the_vowel() {
    let z = Zack::new();
    let t = z.tokens("<c4>day").unwrap();
    let (f, hold) = zack::render::plan_hold(&t, &z.voice, &z.opts);
    let h = hold.unwrap();
    assert!(f[h].voiced && f[h].a[0] > 0.9, "{:?}", f[h]);
    assert!(h > 3 && h + 3 < f.len());
    assert!(zack::render::plan_hold(&z.tokens("[S]").unwrap(), &z.voice, &z.opts).1.is_none());
}

// ---------------------------------------------------------------- settings and saved voices

#[test]
fn settings_apply_and_describe() {
    use zack::settings::{apply, describe, split_options, Rng, Saved};
    let mut z = Zack::new();
    let (saved, mut rng) = (Saved::default(), Rng(7));
    assert_eq!(describe(&z), "");
    for (n, v) in split_options("--voice robot --pitch 80 --bits 8 --harmony maj --stutter 1/4 --reverse").unwrap() {
        apply(&mut z, &n, v.as_deref(), &saved, &mut rng).unwrap();
    }
    assert_eq!(describe(&z), "--pitch 80 --speed 0.95 --bits 8 --monotone --harmony 0,4,7 --stutter 0.25:1 --reverse");
    // a description applied to a fresh Zack gives the same description
    let mut w = Zack::new();
    for (n, v) in split_options(&describe(&z)).unwrap() {
        apply(&mut w, &n, v.as_deref(), &saved, &mut rng).unwrap();
    }
    assert_eq!(describe(&w), describe(&z));
    apply(&mut z, "reverse", Some("off"), &saved, &mut rng).unwrap();
    apply(&mut z, "harmony", Some("off"), &saved, &mut rng).unwrap();
    assert!(!describe(&z).contains("reverse") && !describe(&z).contains("harmony"));
    for (n, v) in [("pitch", Some("abc")), ("pitch", Some("5000")), ("wobble", Some("1")), ("voice", Some("nobody")), ("pitch", None)] {
        assert!(apply(&mut z, n, v, &saved, &mut rng).is_err(), "{n}");
    }
}

#[test]
fn saved_and_random_voices() {
    use zack::settings::{apply, check_voice_name, describe, Rng, Saved};
    let text = "; my voices\ndeep = --pitch 70 --throat 0.85\nloop = --voice loop\n";
    let saved = Saved::parse(text);
    let mut rng = Rng(42);
    let mut z = Zack::new();
    z.voice.mouth = 1.3; // a saved voice starts from the default voice
    apply(&mut z, "voice", Some("deep"), &saved, &mut rng).unwrap();
    assert_eq!(describe(&z), "--pitch 70 --throat 0.85");
    assert!(apply(&mut z, "voice", Some("loop"), &saved, &mut rng).unwrap_err().contains("itself"));
    // saving replaces an entry and keeps everything else
    let new = saved.with("deep", "--pitch 60", text);
    assert_eq!(new, "; my voices\nloop = --voice loop\ndeep = --pitch 60\n");
    assert_eq!(Saved::default().with("x", "--bits 2", ""), "; Zack saved voices. Use one with: zack --voice NAME \"text\"\nx = --bits 2\n");
    assert!(check_voice_name("robot").is_err() && check_voice_name("random").is_err() && check_voice_name("a b").is_err());
    assert!(check_voice_name("my-voice_2").is_ok());
    // random voices differ, stay in range, and can be told apart
    let mut seen = std::collections::HashSet::new();
    for _ in 0..20 {
        apply(&mut z, "voice", Some("random"), &saved, &mut rng).unwrap();
        assert!((60.0..=220.0).contains(&z.voice.pitch) && (0.8..=1.25).contains(&z.voice.speed));
        assert!((0.8..=1.35).contains(&z.voice.mouth) && (0.8..=1.25).contains(&z.voice.throat));
        seen.insert(zack::settings::describe_voice(&z));
    }
    assert!(seen.len() > 15);
}

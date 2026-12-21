use zack::markup::note_hz;
use zack::reciter::number_words;
use zack::Zack;

fn ph(z: &Zack, s: &str) -> String {
    z.phonemes(s).unwrap()
}

#[test]
fn dictionary_and_rules() {
    let z = Zack::new();
    assert_eq!(ph(&z, "hello"), "[HH EH L OW1]");
    assert_eq!(ph(&z, "make"), "[M EY1 K]");
    assert_eq!(ph(&z, "table"), "[T EY1 B AX L]");
    assert_eq!(ph(&z, "night"), "[N AY1 T]");
    assert_eq!(ph(&z, "station"), "[S T EY1 SH AX N]");
    assert_eq!(ph(&z, "happy"), "[HH AE1 P IY]");
    assert_eq!(ph(&z, "names"), "[N EY1 M Z]");
    assert_eq!(ph(&z, "walked"), "[W AO1 K T]");
    assert_eq!(ph(&z, "robots"), "[R OW1 B AA T S]");
    assert_eq!(ph(&z, "tv"), "[T IY1 V IY1]");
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
    let sound = |t: Vec<zack::Token>| t.into_iter().filter(|t| *t != zack::Token::Word).collect::<Vec<_>>();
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
        let s = z.say("<c4:1>zack <e4:1/2>is <g4:1/2>a <c5:2>machine <r:1> <g4:1>[S] <c4:2>strengths").unwrap();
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

use std::io::{Read, Write};
use std::process::exit;
use zack::phonemes::PHONEMES;
use zack::{voice_preset, Zack, VOICES};

const HELP: &str = "\
zack - old-school speech synthesizer

USAGE
  zack [options] \"text to say\"
  zack [options] -f lyrics.txt
  echo hello | zack -o - | aplay

OUTPUT
  -o FILE          WAV file to write (default out.wav, '-' for stdout)
  --rate HZ        sample rate (default 22050)
  --bits N         resolution, 2-16 (default 4: the authentic crunch)

VOICE
  --voice NAME     preset: zack, robot, elf, giant, granny, alien
  --pitch HZ       speaking pitch (default 110)
  --speed X        1.0 normal, 2.0 double speed
  --mouth X        mouth shape, scales formant 2 (default 1.0)
  --throat X       throat size, scales formant 1 (default 1.0)
  --monotone       no intonation

MUSIC
  --bpm N          tempo for <note:beats> tags (default 120)
  --transpose N    shift sung notes by N semitones

OTHER
  -f FILE          read input from a file
  --dict FILE      extra pronunciations, one 'word=PH PH PH' per line
  --phonemes       print the phoneme translation instead of making sound
  --list-phonemes  show every phoneme
  --list-voices    show the voice presets

MARKUP
  hello world            plain text
  [HH EH L OW1]          exact phonemes (1 = stressed)
  <c4> la la <>          speak on a note, <> goes back to normal
  <c4:1>hel <e4:2>lo     sing: the syllable lasts exactly that many beats
  <r:1/2>                rest
";

fn die(msg: &str) -> ! {
    eprintln!("zack: {msg}");
    exit(1)
}

fn main() {
    let mut z = Zack::new();
    let mut out: Option<String> = None;
    let mut play = false;
    let mut text: Vec<String> = Vec::new();
    let mut file: Option<String> = None;
    let mut show = false;
    // explicit flags are applied after the preset, whatever the order
    let mut over: Vec<(String, f32)> = Vec::new();
    let mut monotone = false;

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = |name: &str| args.next().unwrap_or_else(|| die(&format!("{name} needs a value")));
        let num = |name: &str, s: String| s.parse::<f32>().unwrap_or_else(|_| die(&format!("{name}: '{s}' is not a number")));
        match a.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return;
            }
            "-V" | "--version" => {
                println!("zack {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--list-voices" => {
                for (n, d) in VOICES {
                    println!("{n:8} {d}");
                }
                return;
            }
            "--list-phonemes" => {
                for p in PHONEMES {
                    println!("{:4} {}", p.name, p.example);
                }
                return;
            }
            "-o" => out = Some(val("-o")),
            "-p" | "--play" => play = true,
            "-f" => file = Some(val("-f")),
            "--phonemes" => show = true,
            "--monotone" => monotone = true,
            "--voice" => {
                let n = val("--voice");
                z.voice = voice_preset(&n).unwrap_or_else(|| die(&format!("no voice called '{n}' (try --list-voices)")));
            }
            "--dict" => {
                let p = val("--dict");
                let t = std::fs::read_to_string(&p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
                z.add_dict(&t).unwrap_or_else(|e| die(&format!("{p}: {e}")));
            }
            "--pitch" | "--speed" | "--mouth" | "--throat" | "--bpm" | "--transpose" | "--rate" | "--bits" => {
                let v = num(&a, val(&a));
                over.push((a, v));
            }
            "--" => text.extend(args.by_ref()),
            s if s.starts_with('-') && s.len() > 1 => die(&format!("unknown option {s} (try --help)")),
            _ => text.push(a),
        }
    }
    for (k, v) in over {
        match k.as_str() {
            "--pitch" if (20.0..=1000.0).contains(&v) => z.voice.pitch = v,
            "--speed" if (0.1..=10.0).contains(&v) => z.voice.speed = v,
            "--mouth" if (0.3..=3.0).contains(&v) => z.voice.mouth = v,
            "--throat" if (0.3..=3.0).contains(&v) => z.voice.throat = v,
            "--bpm" if (10.0..=1000.0).contains(&v) => z.opts.bpm = v,
            "--transpose" if (-48.0..=48.0).contains(&v) => z.opts.transpose = v,
            "--rate" if (8000.0..=192000.0).contains(&v) => z.opts.rate = v as u32,
            "--bits" if (2.0..=16.0).contains(&v) => z.opts.bits = v as u8,
            _ => die(&format!("{k} {v} is out of range")),
        }
    }
    if monotone {
        z.voice.monotone = true;
    }

    let mut input = text.join(" ");
    if let Some(p) = file {
        let t = std::fs::read_to_string(&p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
        // in files, lines starting with ';' are comments
        for line in t.lines().filter(|l| !l.trim_start().starts_with(';')) {
            input.push(' ');
            input.push_str(line);
        }
    } else if input.is_empty() {
        std::io::stdin().read_to_string(&mut input).unwrap_or_else(|e| die(&format!("stdin: {e}")));
    }
    if input.trim().is_empty() {
        die("nothing to say (try --help)");
    }

    if show {
        println!("{}", z.phonemes(&input).unwrap_or_else(|e| die(&e)));
        return;
    }

    let samples = z.say(&input).unwrap_or_else(|e| die(&e));
    if let Some(out) = &out {
        let res = if out == "-" {
            zack::wav::write(std::io::stdout().lock(), z.opts.rate, &samples)
        } else {
            std::fs::File::create(out).and_then(|f| zack::wav::write(std::io::BufWriter::new(f), z.opts.rate, &samples))
        };
        if let Err(e) = res {
            die(&format!("{out}: {e}"));
        }
        if out != "-" {
            let _ = writeln!(std::io::stderr(), "wrote {out} ({:.2}s)", samples.len() as f32 / z.opts.rate as f32);
        }
    }
    if out.is_none() || play {
        zack::play::play(z.opts.rate, &samples).unwrap_or_else(|e| die(&e));
    }
}

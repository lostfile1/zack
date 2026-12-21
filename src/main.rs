use std::io::{Read, Write};
use std::process::exit;
use zack::markup::beats;
use zack::phonemes::PHONEMES;
use zack::{voice_preset, Zack, VOICES};

const HELP: &str = "\
zack - old-school speech synthesizer

USAGE
  zack [options] \"text to say\"          speak it out loud
  zack [options] -o hello.wav \"text\"    write a WAV file instead
  zack [options] -f lyrics.txt
  zack --midi tune.mid \"ly-rics here\"   sing a MIDI melody

OUTPUT
  (no -o)          play through the speakers
  -o FILE          write a WAV file ('-' for stdout)
  -p, --play       with -o: write the file and play it too
  --split DIR      write one WAV per word (or sung syllable) into DIR
  --rate HZ        sample rate (default 22050)
  --bits N         resolution, 1-16 (default 4: the authentic crunch)

VOICE
  --voice NAME     preset: zack, robot, elf, giant, granny, alien
  --pitch HZ       speaking pitch (default 110)
  --speed X        1.0 normal, 2.0 double speed
  --mouth X        mouth shape, scales formant 2 (default 1.0)
  --throat X       throat size, scales formant 1 (default 1.0)
  --monotone       no intonation

MUSIC
  --bpm N          tempo for <note:beats> tags (default 120, or the MIDI tempo)
  --transpose N    shift sung notes by N semitones
  --vibrato X      wobble held notes by X semitones (try 0.4)
  --vibrato-rate N vibrato speed in Hz (default 5.5)
  --glide MS       slide into each sung note over MS milliseconds
  --harmony LIST   stack voices: semitones like 0,4,7 or a name:
                   maj min dim sus4 maj7 min7 fifth octave
  --midi FILE      take the melody from a MIDI file, one syllable per note
  --track N        which MIDI track to sing (default 1 = first with notes)

EFFECTS (length never changes, so loops stay in time)
  --downsample N   hold every Nth sample for aliased grit
  --stutter S[:E]  in every E beats (default 1), loop the first S beats
  --gate S         mute every other S beats
  --reverse        play backwards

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

fn harmony(s: &str) -> Vec<f32> {
    let named: &[f32] = match s {
        "maj" => &[0.0, 4.0, 7.0],
        "min" => &[0.0, 3.0, 7.0],
        "dim" => &[0.0, 3.0, 6.0],
        "sus4" => &[0.0, 5.0, 7.0],
        "maj7" => &[0.0, 4.0, 7.0, 11.0],
        "min7" => &[0.0, 3.0, 7.0, 10.0],
        "fifth" => &[0.0, 7.0],
        "octave" => &[0.0, 12.0],
        _ => &[],
    };
    if !named.is_empty() {
        return named.to_vec();
    }
    let v: Vec<f32> = s
        .split(',')
        .map(|p| match p.trim().parse::<f32>() {
            Ok(n) if (-36.0..=36.0).contains(&n) => n,
            _ => die(&format!("--harmony: '{p}' is not a semitone offset or chord name")),
        })
        .collect();
    if v.len() > 8 {
        die("--harmony: 8 voices at most");
    }
    v
}

fn file_name(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(40)
        .collect();
    if s.is_empty() {
        "clip".into()
    } else {
        s
    }
}

fn main() {
    let mut z = Zack::new();
    let mut out: Option<String> = None;
    let mut play = false;
    let mut split: Option<String> = None;
    let mut midi: Option<String> = None;
    let mut track: Option<usize> = None;
    let mut bpm_set = false;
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
        let len = |name: &str, s: &str| beats(s).unwrap_or_else(|| die(&format!("{name}: '{s}' is not a length in beats (try 1/4)")));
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
            "--split" => split = Some(val("--split")),
            "--midi" => midi = Some(val("--midi")),
            "-f" => file = Some(val("-f")),
            "--phonemes" => show = true,
            "--monotone" => monotone = true,
            "--reverse" => z.fx.reverse = true,
            "--harmony" => z.harmony = harmony(&val("--harmony")),
            "--gate" => z.fx.gate = Some(len("--gate", &val("--gate"))),
            "--stutter" => {
                let v = val("--stutter");
                let (s, e) = v.split_once(':').unwrap_or((&v, "1"));
                z.fx.stutter = Some((len("--stutter", s), len("--stutter", e)));
            }
            "--voice" => {
                let n = val("--voice");
                z.voice = voice_preset(&n).unwrap_or_else(|| die(&format!("no voice called '{n}' (try --list-voices)")));
            }
            "--dict" => {
                let p = val("--dict");
                let t = std::fs::read_to_string(&p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
                z.add_dict(&t).unwrap_or_else(|e| die(&format!("{p}: {e}")));
            }
            "--pitch" | "--speed" | "--mouth" | "--throat" | "--bpm" | "--transpose" | "--rate" | "--bits" | "--vibrato"
            | "--vibrato-rate" | "--glide" | "--downsample" | "--track" => {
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
            "--bpm" if (10.0..=1000.0).contains(&v) => {
                z.opts.bpm = v;
                bpm_set = true;
            }
            "--transpose" if (-48.0..=48.0).contains(&v) => z.opts.transpose = v,
            "--rate" if (8000.0..=192000.0).contains(&v) => z.opts.rate = v as u32,
            "--bits" if (1.0..=16.0).contains(&v) => z.opts.bits = v as u8,
            "--vibrato" if (0.0..=12.0).contains(&v) => z.opts.vibrato = v,
            "--vibrato-rate" if (0.1..=40.0).contains(&v) => z.opts.vibrato_rate = v,
            "--glide" if (0.0..=5000.0).contains(&v) => z.opts.glide = v,
            "--downsample" if (1.0..=64.0).contains(&v) => z.fx.downsample = v as u32,
            "--track" if (1.0..=1000.0).contains(&v) => track = Some(v as usize),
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
    } else if input.is_empty() && midi.is_none() {
        std::io::stdin().read_to_string(&mut input).unwrap_or_else(|e| die(&format!("stdin: {e}")));
    }

    if let Some(p) = &midi {
        let data = std::fs::read(p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
        let song = zack::midi::to_markup(&data, &input, track).unwrap_or_else(|e| die(&format!("{p}: {e}")));
        if !bpm_set {
            if let Some(b) = song.bpm {
                z.opts.bpm = b.clamp(10.0, 1000.0);
            }
        }
        eprintln!("{p}: {} notes from track {} of {}, {:.1} bpm", song.notes, song.track, song.tracks, z.opts.bpm);
        if show {
            // the editable score, before phoneme translation
            println!("{}", song.markup);
            return;
        }
        input = song.markup;
    }
    if input.trim().is_empty() {
        die("nothing to say (try --help)");
    }

    if show {
        println!("{}", z.phonemes(&input).unwrap_or_else(|e| die(&e)));
        return;
    }

    let save = |path: &str, samples: &[i16]| {
        let res = if path == "-" {
            zack::wav::write(std::io::stdout().lock(), z.opts.rate, samples)
        } else {
            std::fs::File::create(path).and_then(|f| zack::wav::write(std::io::BufWriter::new(f), z.opts.rate, samples))
        };
        if let Err(e) = res {
            die(&format!("{path}: {e}"));
        }
    };

    if let Some(dir) = &split {
        let clips = z.slices(&input).unwrap_or_else(|e| die(&e));
        if clips.is_empty() {
            die("nothing to split");
        }
        std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&format!("{dir}: {e}")));
        let width = clips.len().to_string().len().max(2);
        for (i, (label, samples)) in clips.iter().enumerate() {
            let path = std::path::Path::new(dir).join(format!("{:0width$}-{}.wav", i + 1, file_name(label)));
            save(&path.to_string_lossy(), samples);
        }
        eprintln!("wrote {} clips to {dir}", clips.len());
        if out.is_none() && !play {
            return;
        }
    }

    let samples = z.say(&input).unwrap_or_else(|e| die(&e));
    if let Some(out) = &out {
        save(out, &samples);
        if out != "-" {
            let _ = writeln!(std::io::stderr(), "wrote {out} ({:.2}s)", samples.len() as f32 / z.opts.rate as f32);
        }
    }
    if (out.is_none() && split.is_none()) || play {
        zack::play::play(z.opts.rate, &samples).unwrap_or_else(|e| die(&e));
    }
}

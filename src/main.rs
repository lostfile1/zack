use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::exit;
use zack::phonemes::PHONEMES;
use zack::settings::{self, Rng, Saved};
use zack::{Zack, VOICES};

const HELP: &str = "\
zack - old-school speech synthesizer

USAGE
  zack                                  interactive mode: type, hear, tweak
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
  --voice NAME     zack, robot, elf, giant, granny, alien, random,
                   or one you saved
  --pitch HZ       speaking pitch (default 110)
  --speed X        1.0 normal, 2.0 double speed
  --mouth X        mouth shape, scales formant 2 (default 1.0)
  --throat X       throat size, scales formant 1 (default 1.0)
  --monotone       no intonation
  --save-voice N   save every sound option on this command as voice N
  --list-voices    show built-in and saved voices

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
  -i, --interactive  interactive mode even with other input
  -f FILE          read input from a file
  --dict FILE      extra pronunciations, one 'word=PH PH PH' per line
  --phonemes       print the phoneme translation instead of making sound
  --list-phonemes  show every phoneme

MARKUP
  hello world            plain text
  [HH EH L OW1]          exact phonemes (1 = stressed)
  <c4> la la <>          speak on a note, <> goes back to normal
  <c4:1>hel <e4:2>lo     sing: the syllable lasts exactly that many beats
  <r:1/2>                rest
  <c4:2 vib slide>       per-note expression, any of:
                         vib, vib=0.8, novib, slide, slide=120, noslide,
                         vol=0.5 (0 to 2), acc (accent)

Saved voices live in ~/.config/zack/voices.txt (%APPDATA%\\zack\\voices.txt
on Windows), or the file named by ZACK_VOICES.
";

const REPL_HELP: &str = "\
Type any text (markup works too) and press Enter to hear it.

  /pitch 80            change a setting: any option from zack --help,
  /voice robot         without the dashes
  /monotone off        on/off for the switches
  /harmony off         off clears stutter, gate and harmony
  /show                the current settings, as options
  /reset               back to the defaults
  /again               play the last one again
  /save FILE.wav       write the last one to a file
  /phonemes TEXT       show how Zack will say something
  /save-voice NAME     keep the current settings as a voice
  /voices              list the voices
  /quit                leave (Ctrl+D works too)
";

fn die(msg: &str) -> ! {
    eprintln!("zack: {msg}");
    exit(1)
}

fn voices_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ZACK_VOICES") {
        return Some(PathBuf::from(p));
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("zack").join("voices.txt"))
}

fn load_saved() -> Saved {
    voices_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Saved::parse(&t)).unwrap_or_default()
}

fn save_voice(name: &str, z: &Zack) -> Result<String, String> {
    settings::check_voice_name(name)?;
    let path = voices_path().ok_or("cannot tell where to keep saved voices; set ZACK_VOICES to a file path")?;
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let opts = settings::describe(z);
    let text = Saved::parse(&old).with(name, &opts, &old);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("saved voice '{name}' in {}: {}", path.display(), if opts.is_empty() { "(all defaults)" } else { &opts }))
}

fn list_voices(saved: &Saved) {
    for (n, d) in VOICES {
        println!("{n:10} {d}");
    }
    println!("{:10} a new voice every time", "random");
    for (n, o) in &saved.0 {
        println!("{n:10} {o}");
    }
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

fn write_wav(path: &str, rate: u32, samples: &[i16]) -> Result<(), String> {
    let res = if path == "-" {
        zack::wav::write(std::io::stdout().lock(), rate, samples)
    } else {
        std::fs::File::create(path).and_then(|f| zack::wav::write(std::io::BufWriter::new(f), rate, samples))
    };
    res.map_err(|e| format!("{path}: {e}"))
}

fn clock_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1
}

fn repl(z: &mut Zack, saved: &mut Saved, rng: &mut Rng) {
    println!("Zack interactive mode. Type something and press Enter to hear it.");
    println!("Change the voice with commands like /pitch 80 or /voice robot. /help lists them.");
    let mut last: Option<Vec<i16>> = None;
    let stdin = std::io::stdin();
    let mut line = String::new();
    loop {
        print!("zack> ");
        let _ = std::io::stdout().flush();
        line.clear();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => {
                println!();
                return;
            }
            Ok(_) => {}
        }
        let input = line.trim();
        if input.is_empty() {
            continue;
        }
        let Some(cmd) = input.strip_prefix('/') else {
            match z.say(input) {
                Ok(s) if s.is_empty() => eprintln!("  nothing to say in that"),
                Ok(s) => {
                    if let Err(e) = zack::play::play(z.opts.rate, &s) {
                        eprintln!("  {e}");
                    }
                    last = Some(s);
                }
                Err(e) => eprintln!("  {e}"),
            }
            continue;
        };
        let (name, rest) = cmd.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((cmd, ""));
        let rest_opt = (!rest.is_empty()).then_some(rest);
        match name.to_ascii_lowercase().as_str() {
            "help" | "h" | "?" => print!("{REPL_HELP}"),
            "quit" | "exit" | "q" => return,
            "again" | "a" => match &last {
                Some(s) => {
                    if let Err(e) = zack::play::play(z.opts.rate, s) {
                        eprintln!("  {e}");
                    }
                }
                None => eprintln!("  nothing to play yet"),
            },
            "save" => match (&last, rest_opt) {
                (None, _) => eprintln!("  nothing to save yet: say something first"),
                (_, None) => eprintln!("  /save needs a file name, like /save hello.wav"),
                (Some(s), Some(path)) => match write_wav(path, z.opts.rate, s) {
                    Ok(()) => println!("  wrote {path}"),
                    Err(e) => eprintln!("  {e}"),
                },
            },
            "show" => {
                let d = settings::describe(z);
                println!("  {}", if d.is_empty() { "(all defaults)" } else { &d });
            }
            "reset" => {
                z.voice = Default::default();
                z.opts = Default::default();
                z.fx = Default::default();
                z.harmony.clear();
                println!("  back to the defaults");
            }
            "phonemes" | "ph" => match rest_opt.map(|t| z.phonemes(t)) {
                Some(Ok(p)) => println!("  {p}"),
                Some(Err(e)) => eprintln!("  {e}"),
                None => eprintln!("  /phonemes needs some text"),
            },
            "save-voice" => match rest_opt.map(|n| save_voice(&n.to_ascii_lowercase(), z)) {
                Some(Ok(msg)) => {
                    println!("  {msg}");
                    *saved = load_saved();
                }
                Some(Err(e)) => eprintln!("  {e}"),
                None => eprintln!("  /save-voice needs a name"),
            },
            "voices" => list_voices(saved),
            n => match settings::apply(z, n, rest_opt, saved, rng) {
                Ok(()) if n == "voice" && rest.eq_ignore_ascii_case("random") => {
                    println!("  random voice: {}", settings::describe_voice(z));
                }
                Ok(()) => {}
                Err(e) => eprintln!("  {e}"),
            },
        }
    }
}

fn main() {
    let mut z = Zack::new();
    let mut saved = load_saved();
    let mut rng = Rng(clock_seed());
    let mut out: Option<String> = None;
    let mut play = false;
    let mut split: Option<String> = None;
    let mut midi: Option<String> = None;
    let mut track: Option<usize> = None;
    let mut text: Vec<String> = Vec::new();
    let mut file: Option<String> = None;
    let mut show = false;
    let mut interactive = false;
    let mut save_as: Option<String> = None;
    let mut sound: Vec<(String, Option<String>)> = Vec::new();

    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = |name: &str| args.next().unwrap_or_else(|| die(&format!("{name} needs a value")));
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
                list_voices(&saved);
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
            "-i" | "--interactive" => interactive = true,
            "--split" => split = Some(val("--split")),
            "--midi" => midi = Some(val("--midi")),
            "--track" => {
                let v = val("--track");
                track = Some(v.parse().ok().filter(|n| (1..=1000).contains(n)).unwrap_or_else(|| die(&format!("--track: '{v}' is not a track number"))));
            }
            "--save-voice" => save_as = Some(val("--save-voice").to_ascii_lowercase()),
            "-f" => file = Some(val("-f")),
            "--phonemes" => show = true,
            "--dict" => {
                let p = val("--dict");
                let t = std::fs::read_to_string(&p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
                z.add_dict(&t).unwrap_or_else(|e| die(&format!("{p}: {e}")));
            }
            "--" => text.extend(args.by_ref()),
            s if s.starts_with("--") && settings::NAMES.contains(&&s[2..]) => {
                let name = &s[2..];
                let v = if settings::FLAGS.contains(&name) { None } else { Some(val(s)) };
                sound.push((name.to_string(), v));
            }
            s if s.starts_with('-') && s.len() > 1 => die(&format!("unknown option {s} (try --help)")),
            _ => text.push(a),
        }
    }

    // a preset applies first, so explicit settings override it whatever the order
    sound.sort_by_key(|(n, _)| n != "voice");
    let bpm_set = sound.iter().any(|(n, _)| n == "bpm");
    for (n, v) in &sound {
        settings::apply(&mut z, n, v.as_deref(), &saved, &mut rng).unwrap_or_else(|e| die(&e));
        if n == "voice" && v.as_deref().is_some_and(|v| v.eq_ignore_ascii_case("random")) {
            eprintln!("random voice: {}", settings::describe_voice(&z));
        }
    }
    if let Some(name) = &save_as {
        eprintln!("{}", save_voice(name, &z).unwrap_or_else(|e| die(&e)));
        saved = load_saved();
    }

    let no_input = text.is_empty() && file.is_none() && midi.is_none();
    if interactive || (no_input && save_as.is_none() && std::io::stdin().is_terminal()) {
        if !text.is_empty() {
            match z.say(&text.join(" ")) {
                Ok(s) => {
                    let _ = zack::play::play(z.opts.rate, &s);
                }
                Err(e) => eprintln!("zack: {e}"),
            }
        }
        repl(&mut z, &mut saved, &mut rng);
        return;
    }
    if no_input && save_as.is_some() {
        return;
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

    if let Some(dir) = &split {
        let clips = z.slices(&input).unwrap_or_else(|e| die(&e));
        if clips.is_empty() {
            die("nothing to split");
        }
        std::fs::create_dir_all(dir).unwrap_or_else(|e| die(&format!("{dir}: {e}")));
        let width = clips.len().to_string().len().max(2);
        for (i, (label, samples)) in clips.iter().enumerate() {
            let path = std::path::Path::new(dir).join(format!("{:0width$}-{}.wav", i + 1, file_name(label)));
            write_wav(&path.to_string_lossy(), z.opts.rate, samples).unwrap_or_else(|e| die(&e));
        }
        eprintln!("wrote {} clips to {dir}", clips.len());
        if out.is_none() && !play {
            return;
        }
    }

    let samples = z.say(&input).unwrap_or_else(|e| die(&e));
    if let Some(out) = &out {
        write_wav(out, z.opts.rate, &samples).unwrap_or_else(|e| die(&e));
        if out != "-" {
            let _ = writeln!(std::io::stderr(), "wrote {out} ({:.2}s)", samples.len() as f32 / z.opts.rate as f32);
        }
    }
    if (out.is_none() && split.is_none()) || play {
        zack::play::play(z.opts.rate, &samples).unwrap_or_else(|e| die(&e));
    }
}

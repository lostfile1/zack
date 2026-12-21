# Zack

An old-school speech synthesizer for modern hardware.

Zack makes the buzzy, crunchy robot voice of early-80s home computer
text-to-speech, in the spirit of SAM (Software Automatic Mouth). It is for
people who want that sound today: in a terminal, in a game, or in a track.

- Ready-made downloads for Windows, macOS and Linux, or build it yourself
- A plugin for your DAW (CLAP and VST3): play it from a keyboard and it
  sings your lyrics, one syllable per note
- Also runs in a web browser, as one self-contained page
- Speaks out loud straight from the terminal, or writes ordinary WAV files
- Interactive mode: type a line, hear it, change the voice, type the next
- Voice controls: pitch, speed, mouth, throat, plus presets, random voices
  and your own saved voices
- Singing mode with note names and beat lengths, **sample-exact** so it loops
  cleanly in a DAW
- Per-note expression: vibrato, slides, volume and accents on single notes
- Music tools: sing a MIDI file, vibrato and pitch slides, stacked harmonies,
  one-WAV-per-word export for samplers, and stutter / gate / reverse /
  downsample effects
- Adjustable crunch: 4-bit by default, anything from 1 to 16 bits
- Pronunciation is plain text files you can edit

Zack is a clean-room project in the same *style* as SAM. It contains no SAM
code or data: the synth engine, phoneme tables and pronunciation rules were
written from scratch. It does not sound identical, and it is not meant to be
a drop-in replacement.

## Hear it

The [`demos`](demos) folder has recordings made with the commands in
[`demos/make.sh`](demos/make.sh):

| File | What it is |
| --- | --- |
| [`speech-default.wav`](demos/speech-default.wav) | the default voice |
| [`speech-robot.wav`](demos/speech-robot.wav) | `--voice robot` |
| [`speech-giant.wav`](demos/speech-giant.wav) | `--voice giant` |
| [`speech-elf.wav`](demos/speech-elf.wav) | `--voice elf` |
| [`speech-clean-16bit.wav`](demos/speech-clean-16bit.wav) | `--bits 16`, no crunch |
| [`song.wav`](demos/song.wav) | the example song from note tags |
| [`song-midi-vibrato-glide.wav`](demos/song-midi-vibrato-glide.wav) | the same tune from MIDI, with vibrato and slides |
| [`song-midi-harmony.wav`](demos/song-midi-harmony.wav) | the tune in major chords |
| [`song-expression.wav`](demos/song-expression.wav) | per-note vibrato, slides, volume and accents |
| [`fx-stutter-downsample.wav`](demos/fx-stutter-downsample.wav) | `--stutter 1/4 --downsample 3` |
| [`fx-gate-fifths.wav`](demos/fx-gate-fifths.wav) | `--gate 1/4 --harmony fifth` |
| [`fx-reverse-1bit.wav`](demos/fx-reverse-1bit.wav) | `--reverse --bits 1` |

## Download

Get Zack from the [releases page](https://github.com/lostfile1/zack/releases):

| File | What it is |
| --- | --- |
| `zack-windows-x86_64.zip` | command line, Windows |
| `zack-macos-universal.tar.gz` | command line, macOS (Intel and Apple Silicon) |
| `zack-linux-x86_64.tar.gz` | command line, Linux (any distro) |
| `zack-plugin-*.zip` | the DAW plugin for each system; see [plugin/README.md](plugin/README.md) |
| `zack-web.html` | the web version: open it in any browser, works offline |

Unzip the command line and run `zack` from a terminal. The builds aren't
signed: on macOS, if the system blocks it, run `xattr -dr
com.apple.quarantine zack` once; on Windows, choose More info, then Run
anyway.

## Build

```sh
cargo build --release
./target/release/zack "hello world"      # says it out loud
```

## Speak

```sh
zack "I am Zack. Do you want to play a game?"      # out loud
zack --voice robot "system online"
zack --pitch 70 --speed 0.8 --throat 0.85 "I am very large"
echo "piped text works too" | zack
zack -o greeting.wav "welcome back"                # write a file instead
zack -o greeting.wav -p "welcome back"             # write it and play it
zack -o - "raw wav on stdout" | aplay
```

With no `-o`, Zack plays through your speakers. It does this with a player
your system already has, so there is nothing extra to build: `afplay` on
macOS, PowerShell on Windows, and on Linux the first of `pw-play`, `paplay`,
`aplay`, `play` (sox), `ffplay` or `mpv` that works. To use something else,
set `ZACK_PLAYER`, for example `ZACK_PLAYER="mpv --no-video" zack "hi"`.

| Option | What it does | Default |
| --- | --- | --- |
| `--voice NAME` | preset: `zack` `robot` `elf` `giant` `granny` `alien` | `zack` |
| `--pitch HZ` | speaking pitch | 110 |
| `--speed X` | 2.0 is twice as fast | 1.0 |
| `--mouth X` | mouth shape (scales formant 2) | 1.0 |
| `--throat X` | throat size (scales formant 1) | 1.0 |
| `--monotone` | no intonation | off |
| `--rate HZ` | sample rate | 22050 |
| `--bits N` | resolution, 1 to 16 | 4 |

For a cleaner voice use `--bits 8` or higher. For maximum grit try
`--bits 2`, or `--bits 1` for a pure square-wave rasp.

## Interactive mode

Run `zack` with nothing after it and you get a prompt. Type a line and press
Enter to hear it; change settings as you go with commands:

```
zack> hello there
zack> /pitch 80
zack> /voice robot
zack> <c4:1 vib>la <e4:1>la <g4:2 slide>laaa
zack> /show
  --pitch 92 --speed 0.95 --monotone
zack> /save last-line.wav
zack> /save-voice grumpy
zack> /quit
```

Any option from `zack --help` works as a command without the dashes:
`/bits 2`, `/harmony maj`, `/monotone off`, `/stutter off`. The others are
`/again`, `/save FILE`, `/show`, `/reset`, `/phonemes TEXT`,
`/save-voice NAME`, `/voices` and `/help`. `zack -i` starts interactive mode
even when you also pass text or options.

## Saved and random voices

```sh
zack --voice random "who am I this time"          # prints the voice it made up
zack --save-voice grumpy --pitch 75 --throat 0.8 --speed 0.9
zack --voice grumpy "get off my lawn"
zack --list-voices
```

`--save-voice NAME` keeps every sound option on that command line (voice,
crunch, music and effects) under that name. To keep a random voice you like,
copy the options it printed into a `--save-voice` command, or use
`/save-voice` in interactive mode. Saved voices live in a plain text file,
one per line, which you can edit:

```
; ~/.config/zack/voices.txt  (Windows: %APPDATA%\zack\voices.txt)
grumpy = --pitch 75 --speed 0.9 --throat 0.8
```

Set `ZACK_VOICES` to use a different file.

## Fix a pronunciation

Zack knows how to say about 20,000 common English words. Anything else is
sounded out from its spelling, which is hit and miss. Three ways to fix a
word it gets wrong:

1. See what Zack thinks: `zack --phonemes "lazy engine"` prints
   `[L EY1 Z IY | EH1 N JH AX N]`.
2. Type phonemes directly in square brackets, anywhere in the text:
   `zack "welcome to [T EH1 R AX V OY D]"`. A `1` marks the stressed vowel.
3. Keep a word list and load it with `--dict`
   (see [`examples/words.txt`](examples/words.txt)).

`zack --list-phonemes` shows all of them:

```
IY bEEt   IH bIt    EH bEt    AE bAt    AA fAther  AH bUt   AO bOUGHt
UH bOOk   UW bOOt   ER bIRd   AX sofA   EY bAIt    AY bIte  OY bOY
AW nOW    OW bOAt   W Wet     Y Yes     R Red      L Let    M Man
N Not     NG siNG   S Sit     SH SHip   F Fat      TH THin  HH Hat
Z Zoo     ZH viSion V Van     DH THen   P Pat      T Top    K Kit
B Bat     D Dog     G Got     CH CHip   JH Jam
```

## Sing

Put a note in angle brackets and Zack holds that pitch:

```sh
zack "<c3> all on one note <g3> now up a fifth <> and back to talking"
```

Add a length in beats and Zack sings in time. Everything up to the next tag
is squeezed or stretched (by holding the vowel) to last exactly that long:

```sh
zack --bpm 120 "<c4:1>I <e4:1>am <g4:2>Zack <r:1> <c5:4>yeah"
zack -f examples/song.txt --bpm 120 -o theme.wav
```

| Tag | Meaning |
| --- | --- |
| `<c4>` | speak on C4 from here on |
| `<f#3:1>` | sing the next syllable on F#3 for 1 beat |
| `<bb2:1/2>` | flats and fractions work |
| `<r:2>` | rest for 2 beats |
| `<>` | back to normal speech |

### Per-note expression

Words after the note change just that note:

```sh
zack "<c4:1>I <e4:1 acc>am <g4:2 vib slide>Zack <c5:2 vol=0.5 novib>yeah"
```

| Word | What it does |
| --- | --- |
| `vib` | vibrato on this note (0.5 semitones, or your `--vibrato` if set) |
| `vib=0.8` | vibrato this deep, in semitones |
| `novib` | no vibrato, even if `--vibrato` is on |
| `slide` | slide into this note from the one before (80 ms, or your `--glide`) |
| `slide=150` | slide over this many milliseconds |
| `noslide` | jump straight to the note, even if `--glide` is on |
| `vol=0.6` | loudness, from 0 to 2; 1 is normal |
| `acc` | accent: hit the start harder |

Quiet notes get crunchier at low `--bits`, as on the old hardware.

Tips for music:

- **One tag per syllable.** Split words yourself: `<c4:1>hel <d4:1>lo`. If a
  split piece is mispronounced, use phonemes: `<c4:1>[HH EH] <d4:1>[L OW]`.
- **Timing is exact.** A line of notes adding up to 8 beats is exactly 8
  beats of audio at any tempo or sample rate, so renders drop straight onto
  the grid. Timing drift from one note is corrected on the next.
- `--transpose N` shifts every sung note by N semitones.
- `--rate 44100` or `48000` matches most projects. The crunch comes from
  `--bits`, not the sample rate.
- Render at `--bits 16` if you would rather add your own bitcrusher later.
- A single phoneme makes a usable oscillator: `zack --bpm 60 "<a2:4>[AA]"`.
- In song files, lines starting with `;` are comments.

## Make music with it

Everything here keeps sung audio exactly on the beat grid, and all of it
can be combined.

### Sing a MIDI file

Give Zack a melody as a MIDI file and the lyrics as text. Each note gets one
syllable; split words with hyphens.

```sh
zack --midi examples/theme.mid "I am Zack the sing-ing ma-chine" -o theme.wav
zack --midi tune.mid                 # no lyrics: uses the file's own, or "la"
zack --midi tune.mid --phonemes      # print the score as editable Zack markup
```

- The tempo comes from the file unless you pass `--bpm`.
- One track is sung, as a single voice. `--track 2` picks another.
- Square brackets still work for exact phonemes: `"hel-lo [W ER1 L D]"`.
- Notes left over after the lyrics run out are sung as "la".
- Softer notes in the file come out quieter: velocity becomes `vol=`.

### Vibrato and slides

```sh
zack --vibrato 0.4 "<c4:4>yeah"                    # wobble, in semitones
zack --vibrato 0.6 --vibrato-rate 7 "<c4:4>yeah"   # faster wobble
zack --glide 80 "<c4:1>la <g4:1>la <c5:2>la"       # slide between notes, in ms
```

Vibrato fades in shortly after each note starts, so short notes stay clean.

### Harmony

Stack copies of the line at other pitches:

```sh
zack --harmony maj "<c4:2>hel <g4:2>lo"     # major chord
zack --harmony 0,7,12 "<c3:4>power"         # root, fifth, octave
zack --harmony -12,0 "it works on speech too"
```

Names: `maj` `min` `dim` `sus4` `maj7` `min7` `fifth` `octave`. Or list
semitone offsets yourself, up to 8 voices.

### Slices for a sampler

`--split` writes every word, or every sung syllable, as its own WAV:

```sh
zack --split kit "yes no go stop one two three four"
# kit/01-yes.wav  kit/02-no.wav  kit/03-go.wav ...
zack --split hook --bpm 140 "<c4:1>ze <e4:1>ro <g4:2>day"
# each clip is exactly its note length at 140 bpm
```

Add `--monotone` if you want spoken words flat for re-pitching later.

### Glitch effects

| Option | What it does |
| --- | --- |
| `--stutter 1/4` | in every beat, loop the first quarter-beat |
| `--stutter 1/8:2` | in every 2 beats, loop the first eighth |
| `--gate 1/4` | mute every other quarter-beat |
| `--downsample 4` | hold every 4th sample: aliased, lo-fi grit |
| `--reverse` | play backwards |
| `--bits 1` | one-bit square wave |

```sh
zack --bpm 160 --stutter 1/4 --downsample 3 "<c4:1>break <c4:1>it <g4:2>down"
```

Effects run in the order downsample, stutter, gate, reverse, and never
change the length.

## Plugin

The plugin puts Zack in your DAW as an instrument. Type lyrics into its
window, then play or sequence notes: each note sings the next syllable at
that pitch and holds the vowel while the key is down. Pitch bend, mod wheel
vibrato and glide all work, and the lyrics start over when the song plays.
Install steps and controls are in [plugin/README.md](plugin/README.md).

## Web version

Zack also runs in the browser: a page where you type, press Speak, and play
with the voice, crunch, notes, harmony and effects. It can load a MIDI
melody and save WAV files, and nothing is sent anywhere; the synthesizer
runs on the page itself as WebAssembly.

```sh
rustup target add wasm32-unknown-unknown    # once
sh web/build.sh                             # makes web/dist/index.html
```

`web/dist/index.html` is a single file with everything inside it. Open it
from disk or put it on any web host. Every push to `main` also builds it
and puts it on the `gh-pages` branch, ready for GitHub Pages to serve.

## Use it as a library

```rust,no_run
let mut zack = zack::Zack::new();
zack.voice = zack::voice_preset("robot").unwrap();
zack.opts.rate = 44100;
let samples: Vec<i16> = zack.say("<c4:1>hel <e4:1>lo").unwrap();
zack.speak("or just say it out loud").unwrap();

zack.opts.vibrato = 0.4;
zack.harmony = vec![0.0, 4.0, 7.0];
zack.fx.stutter = Some((0.25, 1.0));
for (word, clip) in zack.slices("one two three").unwrap() {
    println!("{word}: {} samples", clip.len());
}
```

## How it works

1. **Reciter** (`src/reciter.rs`): text becomes phonemes. It looks each word
   up in the hand-tuned list ([`data/dict.txt`](data/dict.txt)), then in
   20,000 common words (`data/common.txt`), then tries stripping an ending,
   and finally sounds it out with letter-to-sound rules
   ([`data/rules.txt`](data/rules.txt)).
2. **Planner** (`src/render.rs`): each phoneme is one or more formant
   targets ([`src/phonemes.rs`](src/phonemes.rs)). Targets are laid out in
   10 ms frames, glided into each other, and given a pitch contour.
3. **Synth** (`src/render.rs`): three oscillators (two sines and a square)
   sit on the formant frequencies and have their phase reset at every
   glottal pulse, which is where the buzz comes from. Hiss is 1-bit
   shift-register noise through a resonator. The result is crushed to the
   chosen bit depth.

All three stages are small and meant to be hacked on. The data files are
compiled into the binary, so rebuild after editing them.

## License

MIT. The common-word pronunciations in `data/common.txt` come from the CMU
Pronouncing Dictionary, used under its BSD-style license
([`data/CMUDICT-LICENSE`](data/CMUDICT-LICENSE)); `tools/build_dict.py`
regenerates that file.

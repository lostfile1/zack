# Zack plugin

Zack as an instrument for your DAW, in CLAP and VST3 formats. Type lyrics
into the plugin window, then play notes: each note sings the next syllable
at that pitch, and holds its vowel for as long as the key is down.

## Install

Download the zip for your system from the
[releases page](https://github.com/lostfile1/zack/releases) and copy
`Zack.clap` and/or `Zack.vst3` to your plugin folder:

| System | CLAP | VST3 |
| --- | --- | --- |
| Windows | `C:\Program Files\Common Files\CLAP` | `C:\Program Files\Common Files\VST3` |
| macOS | `~/Library/Audio/Plug-Ins/CLAP` | `~/Library/Audio/Plug-Ins/VST3` |
| Linux | `~/.clap` | `~/.vst3` |

Then rescan plugins in your DAW. Use CLAP where your DAW supports it
(Bitwig, Reaper, FL Studio, Studio One and others) and VST3 elsewhere, such
as Ableton Live. There is no Audio Unit version, so Logic and GarageBand
can't load it.

The builds aren't signed. On macOS, if the DAW refuses to load Zack, run
this once in Terminal and rescan:

```sh
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/CLAP/Zack.clap ~/Library/Audio/Plug-Ins/VST3/Zack.vst3
```

## Use

- **Lyrics:** one syllable per note. Words are split at spaces and hyphens,
  so write `ro-bot voi-ces` for four notes. Square brackets give exact
  sounds, `[HH EH1 L OW]`, and a 1 marks the stressed vowel. Run
  `zack --phonemes "your words"` to see how Zack spells something.
- **Timing:** a note sings its whole syllable even if it's short. Hold a key
  and the vowel goes on; let go and the syllable finishes.
- **Where it's up to:** the window highlights the syllable the next note
  will sing. The lyrics start over each time the song plays from a stop,
  and the Start over button does the same by hand. After the last syllable
  they loop.
- **Saved with your project:** the lyrics and every knob.

| Control | What it does |
| --- | --- |
| Mouth, Throat | voice shape, like the command line's `--mouth` and `--throat` |
| Consonant speed | how quickly the start and end of a syllable go by |
| Bits | 4 is the classic crunch, 1 a square-wave rasp, 16 clean |
| Sample hold | lo-fi grit, like `--downsample` |
| Vibrato, Vibrato speed | wobble on held notes; the mod wheel adds up to a semitone more |
| Glide | when a note starts while the last one is still sounding, slide between them |
| Bend range | how far the pitch-bend wheel goes, in semitones |
| Volume | output level; note velocity also sets loudness |

Zack is one voice: a new note takes over from the last. For chords, use
several instances.

## Build it yourself

```sh
cd plugin
cargo xtask bundle zack_plugin --release           # Windows, Linux
cargo xtask bundle-universal zack_plugin --release # macOS
# the plugins land in plugin/target/bundled/
```

On Linux you need the X11 and OpenGL development packages first:
`libgl-dev libx11-xcb-dev libxcb1-dev libxcb-dri2-0-dev libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev`.

## License

The plugin's own code is MIT, like the rest of Zack. It is built with
[NIH-plug](https://github.com/robbert-vdh/nih-plug) (ISC). The VST3 version
also includes the VST3 bindings, which are licensed under GPLv3, so the
`Zack.vst3` file as distributed falls under GPLv3. The CLAP version doesn't
include them and stays under MIT.

#!/bin/sh
# Regenerates every demo in this folder. Run from the repo root after
# `cargo build --release`.
set -e
Z=./target/release/zack
D=demos

# ---- speech
$Z -o $D/speech-default.wav "Hello. I am Zack. Testing, one, two, three. The quick brown fox jumps over the lazy dog."
$Z -o $D/speech-robot.wav --voice robot "Warning. System online. There are 42 robots in the house."
$Z -o $D/speech-giant.wav --voice giant "I am very large. Do you want to play a game?"
$Z -o $D/speech-elf.wav --voice elf "I am very small, and I talk fast!"
$Z -o $D/speech-clean-16bit.wav --bits 16 --rate 44100 "This is the same voice without the four bit crunch."

# ---- music
$Z -o $D/song.wav -f examples/song.txt --bpm 120 --rate 44100
$Z -o $D/song-midi-vibrato-glide.wav --midi examples/theme.mid --rate 44100 --vibrato 0.4 --glide 60 \
    "I am Zack the sing-ing ma-chine I speak loud and I stay in the key"
$Z -o $D/song-midi-harmony.wav --midi examples/theme.mid --rate 44100 --harmony maj
$Z -o $D/fx-stutter-downsample.wav --rate 44100 --bpm 160 --stutter 1/4 --downsample 3 \
    "<c4:1>break <c4:1>it <g4:2>down <c4:1>break <c4:1>it <e4:2>up"
$Z -o $D/fx-gate-fifths.wav --rate 44100 --bpm 140 --gate 1/4 --harmony fifth "<c3:4>zack <g3:4>attack"
$Z -o $D/fx-reverse-1bit.wav --rate 44100 --reverse --bits 1 "this is backwards and one bit"
$Z -o $D/song-expression.wav --rate 44100 --bpm 100 \
    "<c4:1>I <e4:1 acc>am <g4:2 vib slide>Zack <r:1> <a4:1/2 vol=0.6>the <a4:1/2 vol=0.6>sing <g4:1 acc>ing <e4:1 slide>ma <c4:3 vib=0.7 slide=200>[SH IY1 N]"

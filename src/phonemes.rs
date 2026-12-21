//! The phoneme inventory.
//!
//! Every phoneme is one or more `Seg`s: a steady target the renderer aims at
//! for `dur` frames (one frame is 10 ms at speed 1.0). Formant values are
//! ordinary textbook averages for an adult male voice; tweak them freely.

/// One steady-state target.
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    /// Formant frequencies F1..F3 in Hz.
    pub f: [f32; 3],
    /// Formant amplitudes, 0..1.
    pub a: [f32; 3],
    /// Does the glottis buzz during this segment?
    pub voiced: bool,
    /// Noise source: [centre Hz, bandwidth Hz, level]. Level 0 = no noise.
    pub noise: [f32; 3],
    /// Length in frames.
    pub dur: u8,
    /// How many frames of this segment may be used to glide to a neighbour.
    pub blend: u8,
}

pub struct Phoneme {
    pub name: &'static str,
    pub vowel: bool,
    pub example: &'static str,
    pub segs: &'static [Seg],
}

const NONE: [f32; 3] = [0.0; 3];

const fn v(f: [f32; 3], a: [f32; 3], dur: u8, blend: u8) -> Seg {
    Seg { f, a, voiced: true, noise: NONE, dur, blend }
}
const fn n(f: [f32; 3], noise: [f32; 3], dur: u8, blend: u8) -> Seg {
    Seg { f, a: NONE, voiced: false, noise, dur, blend }
}
const fn vn(f: [f32; 3], a: [f32; 3], noise: [f32; 3], dur: u8, blend: u8) -> Seg {
    Seg { f, a, voiced: true, noise, dur, blend }
}
const fn sil(f: [f32; 3], dur: u8) -> Seg {
    Seg { f, a: NONE, voiced: false, noise: NONE, dur, blend: 1 }
}

// Where the formants point while the mouth is closed for a consonant.
const LAB: [f32; 3] = [200.0, 800.0, 2100.0];
const ALV: [f32; 3] = [200.0, 1700.0, 2700.0];
const PAL: [f32; 3] = [200.0, 1900.0, 2500.0];
const VEL: [f32; 3] = [200.0, 2000.0, 2400.0];
const NEU: [f32; 3] = [500.0, 1500.0, 2500.0];

// Noise colours.
const N_S: [f32; 3] = [6500.0, 2500.0, 0.22];
const N_SH: [f32; 3] = [3200.0, 1600.0, 0.24];
const N_F: [f32; 3] = [4500.0, 6000.0, 0.13];
const N_TH: [f32; 3] = [5500.0, 6000.0, 0.11];
const N_HH: [f32; 3] = [1500.0, 2500.0, 0.13];
const B_P: [f32; 3] = [1000.0, 2500.0, 0.22];
const B_T: [f32; 3] = [4500.0, 3500.0, 0.26];
const B_K: [f32; 3] = [2200.0, 1500.0, 0.26];

const BAR: [f32; 3] = [0.22, 0.0, 0.0]; // voice bar of b/d/g

/// Silence used for punctuation.
pub const PAUSE: Seg = Seg { f: NEU, a: NONE, voiced: false, noise: NONE, dur: 1, blend: 2 };

macro_rules! ph {
    ($name:expr, $vowel:expr, $ex:expr, [$($seg:expr),+ $(,)?]) => {
        Phoneme { name: $name, vowel: $vowel, example: $ex, segs: &[$($seg),+] }
    };
}

pub static PHONEMES: &[Phoneme] = &[
    // ---- vowels
    ph!("IY", true, "bEEt", [v([270.0, 2290.0, 3010.0], [1.0, 0.35, 0.20], 11, 3)]),
    ph!("IH", true, "bIt", [v([390.0, 1990.0, 2550.0], [1.0, 0.45, 0.20], 8, 3)]),
    ph!("EH", true, "bEt", [v([530.0, 1840.0, 2480.0], [1.0, 0.50, 0.20], 9, 3)]),
    ph!("AE", true, "bAt", [v([660.0, 1720.0, 2410.0], [1.0, 0.55, 0.20], 11, 3)]),
    ph!("AA", true, "fAther", [v([730.0, 1090.0, 2440.0], [1.0, 0.60, 0.15], 12, 3)]),
    ph!("AH", true, "bUt", [v([640.0, 1190.0, 2390.0], [1.0, 0.55, 0.15], 8, 3)]),
    ph!("AO", true, "bOUGHt", [v([570.0, 840.0, 2410.0], [1.0, 0.60, 0.10], 12, 3)]),
    ph!("UH", true, "bOOk", [v([440.0, 1020.0, 2240.0], [1.0, 0.50, 0.10], 8, 3)]),
    ph!("UW", true, "bOOt", [v([300.0, 870.0, 2240.0], [1.0, 0.40, 0.10], 11, 3)]),
    ph!("ER", true, "bIRd", [v([490.0, 1350.0, 1690.0], [1.0, 0.50, 0.25], 11, 3)]),
    ph!("AX", true, "sofA", [v([500.0, 1500.0, 2500.0], [0.8, 0.40, 0.15], 6, 3)]),
    // ---- diphthongs (two targets, wide glide)
    ph!("EY", true, "bAIt", [
        v([480.0, 1900.0, 2500.0], [1.0, 0.50, 0.20], 8, 4),
        v([330.0, 2100.0, 2700.0], [0.9, 0.40, 0.20], 7, 4),
    ]),
    ph!("AY", true, "bIte", [
        v([730.0, 1200.0, 2500.0], [1.0, 0.60, 0.15], 8, 4),
        v([350.0, 2000.0, 2600.0], [0.9, 0.40, 0.20], 7, 4),
    ]),
    ph!("OY", true, "bOY", [
        v([550.0, 850.0, 2400.0], [1.0, 0.60, 0.10], 8, 4),
        v([350.0, 2000.0, 2600.0], [0.9, 0.40, 0.20], 7, 4),
    ]),
    ph!("AW", true, "nOW", [
        v([730.0, 1200.0, 2450.0], [1.0, 0.60, 0.15], 8, 4),
        v([400.0, 900.0, 2300.0], [0.9, 0.45, 0.10], 7, 4),
    ]),
    ph!("OW", true, "bOAt", [
        v([520.0, 950.0, 2400.0], [1.0, 0.55, 0.10], 8, 4),
        v([350.0, 850.0, 2250.0], [0.9, 0.40, 0.10], 7, 4),
    ]),
    // ---- glides, liquids, nasals
    ph!("W", false, "Wet", [v([300.0, 650.0, 2200.0], [0.7, 0.30, 0.05], 6, 3)]),
    ph!("Y", false, "Yes", [v([270.0, 2200.0, 3000.0], [0.7, 0.30, 0.15], 6, 3)]),
    ph!("R", false, "Red", [v([330.0, 1100.0, 1500.0], [0.7, 0.40, 0.20], 7, 3)]),
    ph!("L", false, "Let", [v([360.0, 1100.0, 2700.0], [0.7, 0.30, 0.10], 7, 3)]),
    ph!("M", false, "Man", [v([250.0, 1100.0, 2300.0], [0.55, 0.10, 0.05], 7, 1)]),
    ph!("N", false, "Not", [v([250.0, 1500.0, 2600.0], [0.55, 0.12, 0.05], 7, 1)]),
    ph!("NG", false, "siNG", [v([250.0, 2000.0, 2700.0], [0.55, 0.10, 0.05], 7, 1)]),
    // ---- unvoiced fricatives
    ph!("S", false, "Sit", [n(ALV, N_S, 10, 1)]),
    ph!("SH", false, "SHip", [n(PAL, N_SH, 10, 1)]),
    ph!("F", false, "Fat", [n(LAB, N_F, 8, 1)]),
    ph!("TH", false, "THin", [n([200.0, 1500.0, 2600.0], N_TH, 8, 1)]),
    ph!("HH", false, "Hat", [n(NEU, N_HH, 5, 1)]),
    // ---- voiced fricatives
    ph!("Z", false, "Zoo", [vn([250.0, 1700.0, 2700.0], [0.40, 0.10, 0.0], [6500.0, 2500.0, 0.16], 7, 1)]),
    ph!("ZH", false, "viSion", [vn([250.0, 1900.0, 2500.0], [0.40, 0.10, 0.0], [3200.0, 1600.0, 0.16], 7, 1)]),
    ph!("V", false, "Van", [vn([250.0, 900.0, 2100.0], [0.45, 0.10, 0.0], [4500.0, 6000.0, 0.05], 6, 1)]),
    ph!("DH", false, "THen", [vn([250.0, 1500.0, 2600.0], [0.45, 0.10, 0.0], [5500.0, 6000.0, 0.04], 5, 1)]),
    // ---- stops: closure, burst, (aspiration)
    ph!("P", false, "Pat", [sil(LAB, 6), n(LAB, B_P, 1, 0), n(LAB, [1500.0, 2500.0, 0.10], 2, 0)]),
    ph!("T", false, "Top", [sil(ALV, 6), n(ALV, B_T, 1, 0), n(ALV, [4000.0, 3500.0, 0.11], 3, 0)]),
    ph!("K", false, "Kit", [sil(VEL, 6), n(VEL, B_K, 2, 0), n(VEL, [2200.0, 2500.0, 0.10], 2, 0)]),
    ph!("B", false, "Bat", [v(LAB, BAR, 5, 1), n(LAB, [1000.0, 2500.0, 0.10], 1, 0)]),
    ph!("D", false, "Dog", [v(ALV, BAR, 5, 1), n(ALV, [4500.0, 3500.0, 0.12], 1, 0)]),
    ph!("G", false, "Got", [v(VEL, BAR, 5, 1), n(VEL, [2200.0, 1500.0, 0.14], 1, 0)]),
    // ---- affricates
    ph!("CH", false, "CHip", [sil(PAL, 5), n(PAL, N_SH, 6, 0)]),
    ph!("JH", false, "Jam", [v(PAL, BAR, 4, 1), vn(PAL, [0.35, 0.10, 0.0], [3200.0, 1600.0, 0.18], 5, 0)]),
];

/// Look a phoneme up by name (upper case, no stress digit).
pub fn find(name: &str) -> Option<usize> {
    PHONEMES.iter().position(|p| p.name == name)
}

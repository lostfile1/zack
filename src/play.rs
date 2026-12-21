//! Live playback through whatever audio player the system already has.
//!
//! Zack stays dependency-free by handing a temporary WAV to a stock player:
//! `afplay` on macOS, PowerShell's SoundPlayer on Windows, and on Linux the
//! first of pw-play, paplay, aplay, play (sox), ffplay or mpv that works.
//! Set `ZACK_PLAYER` to force your own command; the file path is appended.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

fn candidates(file: &Path) -> Vec<(String, Vec<String>)> {
    let f = file.to_string_lossy().to_string();
    let c = |prog: &str, args: &[&str]| {
        let mut a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        a.push(f.clone());
        (prog.to_string(), a)
    };
    if let Ok(custom) = std::env::var("ZACK_PLAYER") {
        let mut parts = custom.split_whitespace();
        if let Some(prog) = parts.next() {
            let args: Vec<&str> = parts.collect();
            return vec![c(prog, &args)];
        }
    }
    if cfg!(target_os = "macos") {
        vec![c("afplay", &[])]
    } else if cfg!(target_os = "windows") {
        let script = format!("(New-Object Media.SoundPlayer '{}').PlaySync()", f.replace('\'', "''"));
        vec![("powershell".into(), vec!["-NoProfile".into(), "-Command".into(), script])]
    } else {
        vec![
            c("pw-play", &[]),
            c("paplay", &[]),
            c("aplay", &["-q"]),
            c("play", &["-q"]),
            c("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
            c("mpv", &["--no-video", "--really-quiet"]),
        ]
    }
}

/// Play samples out loud and wait until they finish.
pub fn play(rate: u32, samples: &[i16]) -> Result<(), String> {
    let file = std::env::temp_dir().join(format!("zack-{}.wav", std::process::id()));
    std::fs::File::create(&file)
        .and_then(|f| crate::wav::write(std::io::BufWriter::new(f), rate, samples))
        .map_err(|e| format!("{}: {e}", file.display()))?;

    let mut tried = Vec::new();
    let mut result = Err(String::new());
    for (prog, args) in candidates(&file) {
        match Command::new(&prog).args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
            Ok(s) if s.success() => {
                result = Ok(());
                break;
            }
            Ok(_) => tried.push(format!("{prog} (failed)")),
            Err(e) if e.kind() == ErrorKind::NotFound => tried.push(format!("{prog} (not installed)")),
            Err(e) => tried.push(format!("{prog} ({e})")),
        }
    }
    let _ = std::fs::remove_file(&file);
    result.map_err(|_| {
        format!(
            "no working audio player. Tried: {}. Install one, set ZACK_PLAYER, or write a file with -o",
            tried.join(", ")
        )
    })
}

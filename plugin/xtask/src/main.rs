//! Builds and bundles the plugin: `cargo xtask bundle zack_plugin --release`,
//! or `cargo xtask bundle-universal zack_plugin --release` on a Mac.
//!
//! nih_plug_xtask normally works from the top-most folder that has a
//! Cargo.toml, which in this repo is Zack itself. The plugin is its own
//! workspace, so this runs the same steps from the plugin folder instead.

use std::path::{Path, PathBuf};

fn main() -> nih_plug_xtask::Result<()> {
    let plugin_dir = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask lives inside the plugin folder");
    std::env::set_current_dir(plugin_dir)?;
    let target_dir = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| plugin_dir.join("target"));

    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: cargo xtask bundle zack_plugin [--release]\n       cargo xtask bundle-universal zack_plugin [--release]   (macOS)");
        std::process::exit(2);
    }
    let command = args.remove(0);
    // the package name is optional: there is only one
    args.retain(|a| a != "zack_plugin" && a != "-p");
    let packages = vec![String::from("zack_plugin")];
    match command.as_str() {
        "bundle" => {
            nih_plug_xtask::build(&packages, &args)?;
            nih_plug_xtask::bundle(&target_dir, &packages[0], &args, false)
        }
        "bundle-universal" => {
            for target in ["x86_64-apple-darwin", "aarch64-apple-darwin"] {
                let mut a = args.clone();
                a.push(format!("--target={target}"));
                nih_plug_xtask::build(&packages, &a)?;
            }
            nih_plug_xtask::bundle(&target_dir, &packages[0], &args, true)
        }
        other => {
            eprintln!("unknown command '{other}': use bundle or bundle-universal");
            std::process::exit(2);
        }
    }
}

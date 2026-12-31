use std::process::ExitCode;
use std::{env, fs, path::PathBuf, process::Command};

mod dxc;
mod lint;
mod slang;

mod build;
mod translations;

use build::{
    build_all, discover_crates, exe_filename, stage_crates, stage_plugin_host, target_dir,
};
use translations::generate_japanese_i18n;

fn workspace_root() -> Result<PathBuf, String> {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(PathBuf::from)
        .ok_or_else(|| "workspace root解決失敗".to_owned())
}

struct Options {
    release: bool,
    offline: bool,
    task: String,
    target: Option<String>,
}

fn parse_options(args: impl IntoIterator<Item = String>) -> Options {
    let mut options = Options {
        release: false,
        offline: false,
        task: "run".to_owned(),
        target: None,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--release" => options.release = true,
            "--offline" => options.offline = true,
            "build" | "run" | "lint" => options.task = arg,
            "--target" => options.target = args.next(),
            _ => {}
        }
    }
    options
}

fn run() -> Result<ExitCode, String> {
    let Options {
        release,
        offline,
        task,
        target,
    } = parse_options(env::args().skip(1));
    let profile = if release { "release" } else { "debug" };
    let target = target.as_deref();

    let root = workspace_root()?;

    if task == "lint" {
        return Ok(ExitCode::from(u8::from(!lint::run(&root))));
    }

    generate_japanese_i18n(&root)?;

    slang::ensure_installed(&root, offline)?;
    dxc::ensure_installed(&root, offline)?;
    let objects = discover_crates(&root, "plugins/object");
    let effects = discover_crates(&root, "plugins/effect");
    let decoders = discover_crates(&root, "plugins/decoder");
    build_all(
        &root,
        profile,
        target,
        offline,
        &[
            ("objects", objects.as_slice()),
            ("effects", effects.as_slice()),
            ("decoders", decoders.as_slice()),
        ],
        &["zexium-shell", "zexium-mcp"],
    )?;

    stage_plugin_host(&root, profile, target, offline)?;
    stage_crates(&root, profile, target, "objects", &objects)?;
    stage_crates(&root, profile, target, "effects", &effects)?;
    stage_crates(&root, profile, target, "decoders", &decoders)?;
    fs::create_dir_all(target_dir(&root, profile, target).join("easings"))
        .map_err(|err| format!("easings配置先ディレクトリ作成失敗: {err}"))?;

    if task != "run" {
        return Ok(ExitCode::SUCCESS);
    }

    let bin_path = target_dir(&root, profile, target).join(exe_filename("Zexium"));
    let status = Command::new(&bin_path)
        .current_dir(&root)
        .status()
        .map_err(|err| format!("[xtask] バイナリ起動失敗 ({}): {err}", bin_path.display()))?;
    Ok(status.code().map_or(ExitCode::FAILURE, |code| {
        u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
    }))
}

fn main() -> ExitCode {
    run().unwrap_or_else(|err| {
        eprintln!("{err}");
        ExitCode::FAILURE
    })
}

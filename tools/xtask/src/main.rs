use std::{env, fs, path::PathBuf, process::Command};

mod dxc;
mod lint;
mod slang;

mod build;
mod translations;

use build::{
    build_all, discover_crates, exe_filename, stage_crates, stage_plugin_host, stage_scripts,
    target_dir,
};
use translations::generate_japanese_i18n;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root解決失敗")
        .to_path_buf()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut release = false;
    let mut offline = false;
    let mut task = "run".to_string();
    let mut target: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--release" => release = true,
            "--offline" => offline = true,
            "build" | "run" | "lint" => task = args[i].clone(),
            "--target" => {
                i += 1;
                target = args.get(i).cloned();
            }
            "--lua-feature" => {
                eprintln!("[xtask] --lua-featureは廃止されました（mluaはLuaJIT固定）");
                std::process::exit(2);
            }
            _ => {}
        }
        i += 1;
    }
    let profile = if release { "release" } else { "debug" };
    let target = target.as_deref();

    let root = workspace_root();

    if task == "lint" {
        std::process::exit(if lint::run(&root) { 0 } else { 1 });
    }

    generate_japanese_i18n(&root);

    slang::ensure_installed(&root, offline);
    dxc::ensure_installed(&root, offline);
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
    );

    stage_plugin_host(&root, profile, target, offline);
    stage_crates(&root, profile, target, "objects", &objects);
    stage_crates(&root, profile, target, "effects", &effects);
    stage_crates(&root, profile, target, "decoders", &decoders);
    fs::create_dir_all(target_dir(&root, profile, target).join("easings"))
        .expect("easings配置先ディレクトリ作成失敗");
    stage_scripts(&root, profile, target);

    if task != "run" {
        return;
    }

    let bin_path = target_dir(&root, profile, target).join(exe_filename("Zexium"));
    let status = Command::new(&bin_path)
        .current_dir(&root)
        .status()
        .unwrap_or_else(|e| panic!("[xtask] バイナリ起動失敗 ({}): {e}", bin_path.display()));
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}

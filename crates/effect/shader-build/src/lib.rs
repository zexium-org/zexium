//! ABI v2: プラグインは Slang ソースをそのまま公開する。
//! ビルド時に prelude とフラグメントを連結して OUT_DIR へ置くだけで、
//! slangc による事前変換は行わない（コンパイルはホストが ngpu で行う）。

use std::path::{Path, PathBuf};

pub fn compile_effect_fragment(label: &str, fragment_relpath: &str) {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIRが未設定");
    let prelude_path = Path::new(&manifest_dir).join("../../api/slang/effect_prelude.slang");
    let fragment_path = Path::new(&manifest_dir).join(fragment_relpath);
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIRが未設定");
    let dest_path = PathBuf::from(&out_dir).join(format!("{label}.slang"));

    let prelude = std::fs::read_to_string(&prelude_path)
        .unwrap_or_else(|err| panic!("prelude読み込み失敗 {}: {err}", prelude_path.display()));
    let fragment = std::fs::read_to_string(&fragment_path)
        .unwrap_or_else(|err| panic!("fragment読み込み失敗 {}: {err}", fragment_path.display()));
    std::fs::write(&dest_path, format!("{prelude}\n{fragment}"))
        .unwrap_or_else(|err| panic!("Slang書き出し失敗 {}: {err}", dest_path.display()));

    println!("cargo:rerun-if-changed={}", prelude_path.display());
    println!("cargo:rerun-if-changed={}", fragment_path.display());
}

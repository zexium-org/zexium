//! ABI v2: プラグインは Slang ソースをそのまま公開する。
//! ビルド時にソースを OUT_DIR へ複写するだけで、slangc による
//! 事前変換は行わない（コンパイルはホストが ngpu で行う）。

use std::path::{Path, PathBuf};

pub fn compile_object_shader(label: &str, source_relpath: &str) {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIRが未設定");
    let source_path = Path::new(&manifest_dir).join(source_relpath);
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIRが未設定");
    let dest_path = PathBuf::from(&out_dir).join(format!("{label}.slang"));

    std::fs::copy(&source_path, &dest_path)
        .unwrap_or_else(|err| panic!("Slang複写失敗 {}: {err}", source_path.display()));

    println!("cargo:rerun-if-changed={}", source_path.display());
}

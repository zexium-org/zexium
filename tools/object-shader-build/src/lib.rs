//! ABI v2: プラグインは Slang ソースをそのまま公開する。
//! ビルド時にソースを連結して OUT_DIR へ置くだけで、slangc による
//! 事前変換は行わない（コンパイルはホストが ngpu で行う）。

use std::path::{Path, PathBuf};

pub fn compile_object_shader(label: &str, source_relpaths: &[&str]) {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIRが未設定");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIRが未設定");
    let dest_path = PathBuf::from(&out_dir).join(format!("{label}.slang"));

    let sources: Vec<String> = source_relpaths
        .iter()
        .map(|relpath| {
            let path = Path::new(&manifest_dir).join(relpath);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("Slang読み込み失敗 {}: {err}", path.display()))
        })
        .collect();
    std::fs::write(&dest_path, sources.join("\n"))
        .unwrap_or_else(|err| panic!("Slang書き出し失敗 {}: {err}", dest_path.display()));
}

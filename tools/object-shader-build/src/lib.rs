//! ABI v2: プラグインは Slang ソースをそのまま公開する。
//! ビルド時にソースを連結して `OUT_DIR` へ置くだけで、slangc による
//! 事前変換は行わない（コンパイルはホストが ngpu で行う）。

use std::path::{Path, PathBuf};

/// 失敗はビルドのエラーとして報告する。
pub fn compile_object_shader(label: &str, source_relpaths: &[&str]) {
    if let Err(error) = generate(label, source_relpaths) {
        println!("cargo::error={error}");
    }
}

fn generate(label: &str, source_relpaths: &[&str]) -> Result<(), String> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|err| format!("CARGO_MANIFEST_DIRが未設定: {err}"))?;
    let out_dir = std::env::var("OUT_DIR").map_err(|err| format!("OUT_DIRが未設定: {err}"))?;
    let dest_path = PathBuf::from(&out_dir).join(format!("{label}.slang"));

    let sources = source_relpaths
        .iter()
        .map(|relpath| {
            let path = Path::new(&manifest_dir).join(relpath);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::read_to_string(&path)
                .map_err(|err| format!("Slang読み込み失敗 {}: {err}", path.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    std::fs::write(&dest_path, sources.join("\n"))
        .map_err(|err| format!("Slang書き出し失敗 {}: {err}", dest_path.display()))?;
    Ok(())
}

//! ABI v2: プラグインは Slang ソースをそのまま公開する。
//! ビルド時に prelude とフラグメントを連結して `OUT_DIR` へ置くだけで、
//! slangc による事前変換は行わない（コンパイルはホストが ngpu で行う）。

use std::path::{Path, PathBuf};

/// 失敗はビルドのエラーとして報告する。
pub fn compile_effect_fragment(label: &str, fragment_relpath: &str) {
    if let Err(error) = generate(label, fragment_relpath) {
        println!("cargo::error={error}");
    }
}

fn generate(label: &str, fragment_relpath: &str) -> Result<(), String> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|err| format!("CARGO_MANIFEST_DIRが未設定: {err}"))?;
    let prelude_path =
        Path::new(&manifest_dir).join("../../../crates/api/effect/slang/effect_prelude.slang");
    let shapes_path =
        Path::new(&manifest_dir).join("../../../crates/api/effect/slang/shape_distance.slang");
    let fragment_path = Path::new(&manifest_dir).join(fragment_relpath);
    let out_dir = std::env::var("OUT_DIR").map_err(|err| format!("OUT_DIRが未設定: {err}"))?;
    let dest_path = PathBuf::from(&out_dir).join(format!("{label}.slang"));

    let prelude = std::fs::read_to_string(&prelude_path)
        .map_err(|err| format!("prelude読み込み失敗 {}: {err}", prelude_path.display()))?;
    let shapes = std::fs::read_to_string(&shapes_path)
        .map_err(|err| format!("shape読み込み失敗 {}: {err}", shapes_path.display()))?;
    let fragment = std::fs::read_to_string(&fragment_path)
        .map_err(|err| format!("fragment読み込み失敗 {}: {err}", fragment_path.display()))?;
    // 大きいノイズ実装は、呼び出すエフェクトだけに連結する。
    let noise = ["fractal_noise.slang", "field_noise.slang"]
        .into_iter()
        .map(|name| {
            let path = Path::new(&manifest_dir)
                .join("../../../crates/api/effect/slang")
                .join(name);
            println!("cargo:rerun-if-changed={}", path.display());
            std::fs::read_to_string(&path)
                .map_err(|err| format!("ノイズ読み込み失敗 {}: {err}", path.display()))
        })
        .collect::<Result<String, _>>()?;
    let noise = if fragment.contains("field_noise(") {
        noise
    } else {
        String::new()
    };
    std::fs::write(
        &dest_path,
        format!("{prelude}\n{shapes}\n{noise}\n{fragment}"),
    )
    .map_err(|err| format!("Slang書き出し失敗 {}: {err}", dest_path.display()))?;

    println!("cargo:rerun-if-changed={}", prelude_path.display());
    println!("cargo:rerun-if-changed={}", shapes_path.display());
    println!("cargo:rerun-if-changed={}", fragment_path.display());
    Ok(())
}

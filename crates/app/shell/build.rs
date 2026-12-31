use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=../../assets/icon-shadowed.svg");
    println!("cargo:rerun-if-changed=../../assets/icon.svg");
    copy_data_themes()
}

fn copy_data_themes() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::var("OUT_DIR")?;
    let profile_dir = PathBuf::from(&out_dir)
        .ancestors()
        .nth(3)
        .ok_or("target/{profile}解決失敗")?
        .to_path_buf();
    let dest = profile_dir.join("themes");
    let src = PathBuf::from("../../assets/themes");
    if !src.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(&dest)?;
    for entry in fs::read_dir(&src).into_iter().flatten().flatten() {
        let path = entry.path();
        let ext_ok = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("json" | "toml")
        );
        if ext_ok && let Some(name) = path.file_name() {
            let _ = fs::copy(&path, dest.join(name));
        }
    }
    println!("cargo:rerun-if-changed=../../assets/themes");
    Ok(())
}

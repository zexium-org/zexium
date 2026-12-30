fn main() {
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=src/bridge.rs");

    let mut build = cxx_build::bridge("src/bridge.rs");
    build
        .files(["cpp/decoder.cc", "cpp/encoder.cc"])
        .std("c++23")
        .include(".");
    for lib in ["libavformat", "libavcodec", "libavutil", "libswscale"] {
        let library = pkg_config::Config::new()
            .probe(lib)
            .unwrap_or_else(|err| panic!("{lib} が pkg-config で見つかりません: {err}"));
        for path in &library.include_paths {
            build.include(path);
        }
    }
    build.compile("zexium-ffmpeg-cpp");

    // `CVPixelBufferGetIOSurface` のリンク先。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-lib=framework=CoreVideo");
    }
}

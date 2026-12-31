zexium_effect_api::fragment_effect! {
    id: "slang_file",
    name: "SlangFile",
    category: "Filtering",
    shader: "slang_file",
    params: [
        ("value0", "値0", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value1", "値1", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value2", "値2", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("value3", "値3", Float, -100_000.0, 100_000.0, 0.01, 0.0),
        ("shader_file", "ファイル", FilePath, 0.0, 0.0, 0.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;

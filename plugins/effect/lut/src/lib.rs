zexium_effect_api::host_effect! {
    id: "lut",
    name: "Lut",
    category: "Color",
    params: [
        ("file", "LUTファイル", FilePath, 0.0, 0.0, 0.0, 0.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;

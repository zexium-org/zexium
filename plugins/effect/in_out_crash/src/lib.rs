zexium_effect_api::fragment_effect! {
    id: "in_out_crash",
    name: "InOutCrash",
    category: "Animation",
    shader: "in_out_crash",
    params: [
        ("size", "破片の大きさ", Float, 1.0, 100_000.0, 0.1, 50.0),
        ("fly_speed", "飛ぶ速さ", Float, 0.0, 1000.0, 0.1, 100.0),
        ("fall_speed", "落ちる速さ", Float, 0.0, 1000.0, 0.1, 100.0),
        ("delay", "遅延", Float, 0.0, 1000.0, 0.1, 100.0),
        ("impact", "衝撃", Float, 0.0, 1000.0, 0.1, 100.0),
        ("random_rotate", "回転のばらつき", Float, 0.0, 1000.0, 0.1, 100.0),
        ("random_vector", "方向のばらつき", Float, 0.0, 1000.0, 0.1, 100.0),
        ("x", "X", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("y", "Y", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("z", "Z", Float, -100_000.0, 100_000.0, 0.1, 0.0),
        ("playback_rate", "再生速度", Float, 0.0, 1000.0, 0.1, 100.0),
        ("is_in", "登場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("is_out", "退場", Bool, 0.0, 1.0, 1.0, 1.0),
        ("seconds", "効果時間（秒）", Float, 0.0, 100.0, 0.01, 3.0),
    ],
}

rust_i18n::i18n!("../../../i18n");
extern crate rust_i18n;

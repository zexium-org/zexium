//! プラグインの Slang へ前置きと入口を付ける。

pub(in crate::pipeline) const EFFECT_PRELUDE: &str =
    include_str!("../../../../../api/effect/slang/effect_prelude.slang");

/// 行コメントを除く。引数の差し込み位置と束縛の有無は文字列で判定するため、
/// 説明文中の識別子を数えない。
fn strip_line_comments(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `map_tex` を束縛するシェーダーか。
pub(super) fn declares_map(source: &str) -> bool {
    strip_line_comments(source).contains("map_tex")
}

/// プラグインSlang（prelude込み／フラグメントのみ）をngpu形式へ変換する。
pub(in crate::pipeline) fn wrap_effect_slang(source: &str) -> String {
    let mut src = if source.contains("VertexOutput") {
        source.to_owned()
    } else {
        format!("{EFFECT_PRELUDE}\n{source}")
    };
    src = strip_line_comments(&src);
    let has_map = src.contains("map_tex");
    let has_uniforms = src.contains("struct Uniforms");
    src = src
        .replace("[shader(\"vertex\")]", "[ngpu_vertex]")
        .replace("[shader(\"fragment\")]", "[ngpu_fragment]")
        .replace("[shader(\"compute\")]", "[ngpu_compute]");
    // グローバル宣言（binding付き）を除去し、引数へ移す。
    src = src
        .lines()
        .filter(|line| !line.contains("[[vk::binding"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut params = String::from("Interpolated<float4> input_tex, Filter input_sampler, ");
    if has_map {
        params.push_str("Interpolated<float4> map_tex, Filter map_sampler, ");
    }
    if has_uniforms {
        params.push_str("BufRO<Uniforms> uniforms, uint index, ");
    }
    if let Some(pos) = src.find("fs_main(VertexOutput")
        && let Some((arg, _)) = src
            .get(pos..)
            .and_then(|rest| rest.strip_prefix("fs_main("))
            .and_then(|rest| rest.split_once(')'))
    {
        let sig_end = pos
            .saturating_add("fs_main(".len())
            .saturating_add(arg.len());
        let signature = format!("fs_main({params}{arg})");
        src.replace_range(pos..=sig_end, &signature);
        if has_uniforms {
            bind_uniforms(&mut src, pos);
        }
    }
    if !src.contains("import ngpu_std") {
        src = format!("import ngpu_std;\n{src}");
    }
    src
}

/// `from` 以降の最初の関数本体の先頭で、`u` を読み込む。
fn bind_uniforms(src: &mut String, from: usize) {
    if let Some(brace) = src.get(from..).and_then(|rest| rest.find('{')) {
        let at = from.saturating_add(brace).saturating_add(1);
        src.insert_str(at, "\n    Uniforms u = uniforms[index];");
    }
}

/// compute Slangをngpu形式へ変換する（import補完と属性置換のみ）。
pub(in crate::pipeline) fn wrap_compute_slang(source: &str) -> String {
    let mut src = source
        .replace("[shader(\"compute\")]", "[ngpu_compute]")
        .lines()
        .filter(|line| !line.contains("[[vk::binding"))
        .collect::<Vec<_>>()
        .join("\n");
    if !src.contains("import ngpu_std") {
        src = format!("import ngpu_std;\n{src}");
    }
    src
}

/// `オブジェクトSlang（vs_main/fs_main`、`u` uniform）をngpu形式へ変換する。
pub(in crate::pipeline) fn wrap_object_slang(source: &str) -> String {
    let mut src = source
        .replace("[shader(\"vertex\")]", "[ngpu_vertex]")
        .replace("[shader(\"fragment\")]", "[ngpu_fragment]")
        .lines()
        .filter(|line| !line.contains("[[vk::binding"))
        .collect::<Vec<_>>()
        .join("\n");
    src = src.replace(
        "vs_main(uint in_vertex_index : SV_VertexID)",
        "vs_main(BufRO<Uniforms> uniforms, uint index, VertexId vertex_id)",
    );
    src = src.replace("in_vertex_index", "vertex_id.value");
    if let Some(pos) = src.find("vs_main(") {
        bind_uniforms(&mut src, pos);
    }
    if !src.contains("import ngpu_std") {
        src = format!("import ngpu_std;\n{src}");
    }
    src
}

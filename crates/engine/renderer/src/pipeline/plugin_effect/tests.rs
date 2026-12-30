use super::*;

#[test]
fn wrap_effect_slang_moves_globals_to_params() {
    let src = format!(
        "{EFFECT_PRELUDE}\nstruct Uniforms {{ float4 p[1]; }};\n[[vk::binding(2, 0)]] ConstantBuffer<Uniforms> u;\n[shader(\"fragment\")]\nfloat4 fs_main(VertexOutput in) : SV_Target {{ return input_tex.Sample(input_sampler, in.uv) * u.p[0].x; }}"
    );
    let wrapped = wrap_effect_slang(&src);
    assert!(wrapped.contains("import ngpu_std;"));
    assert!(wrapped.contains("[ngpu_fragment]"));
    assert!(wrapped.contains("Interpolated<float4> input_tex"));
    assert!(wrapped.contains("Uniforms u = uniforms[index];"));
    assert!(!wrapped.contains("vk::binding"));
}

#[test]
fn wrap_object_slang_moves_uniform() {
    let src = "struct Uniforms { float4x4 mvp; };\n[[vk::binding(0, 0)]] ConstantBuffer<Uniforms> u;\n[shader(\"vertex\")]\nVertexOutput vs_main(uint in_vertex_index : SV_VertexID) { VertexOutput o; o.position = mul(u.mvp, float4(0,0,0,1)); return o; }";
    let wrapped = wrap_object_slang(src);
    assert!(wrapped.contains("BufRO<Uniforms> uniforms, uint index, VertexId vertex_id"));
    assert!(wrapped.contains("Uniforms u = uniforms[index];"));
}

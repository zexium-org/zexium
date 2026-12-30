//! ngpu bindlessバインディング記述（段5 sliceB）。
//!
//! ngpuはbindlessのためBindGroupLayoutは無い。従来レイアウトは
//! スロット番号とカテゴリの記述として保持し、`set_bindings` の
//! 引数順（シェーダ宣言名のマージ順）と対応付ける。
//! wgpu版レイアウト生成は削除した。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NgpuBindingKind {
    SampledTexture,
    Sampler,
    UniformBuffer,
    StorageBuffer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NgpuBinding {
    pub(super) slot: u32,
    pub(super) name: &'static str,
    pub(super) kind: NgpuBindingKind,
}

const fn binding(slot: u32, name: &'static str, kind: NgpuBindingKind) -> NgpuBinding {
    NgpuBinding { slot, name, kind }
}

/// 標準オブジェクト（shape）: uniforms のみ。indexはpush word。
pub(super) const NGPU_STANDARD_BINDINGS: &[NgpuBinding] =
    &[binding(0, "uniforms", NgpuBindingKind::UniformBuffer)];

/// メディア／テキスト: `media_texture`, `media_sampler`, uniforms。
/// ngpu は段をまたぐ引数をフラグメント、頂点の順に並べる。
pub(super) const NGPU_MEDIA_BINDINGS: &[NgpuBinding] = &[
    binding(0, "media_texture", NgpuBindingKind::SampledTexture),
    binding(1, "media_sampler", NgpuBindingKind::Sampler),
    binding(2, "uniforms", NgpuBindingKind::UniformBuffer),
];

/// 動画（NV12平面）: `plane_y`, `plane_uv`, `media_sampler`, uniforms。
pub(super) const NGPU_VIDEO_BINDINGS: &[NgpuBinding] = &[
    binding(0, "plane_y", NgpuBindingKind::SampledTexture),
    binding(1, "plane_uv", NgpuBindingKind::SampledTexture),
    binding(2, "media_sampler", NgpuBindingKind::Sampler),
    binding(3, "uniforms", NgpuBindingKind::UniformBuffer),
];

/// 合成: src_tex, src_sampler。
/// 旧wgpu版にあった深度テクスチャ入力は、ngpuのRenderTargetが
/// 深度をテクスチャとして公開しないため削除した（合成時の
/// frag_depth書き込みは行わない）。
pub(super) const NGPU_COMPOSITE_BINDINGS: &[NgpuBinding] = &[
    binding(0, "src_tex", NgpuBindingKind::SampledTexture),
    binding(1, "src_sampler", NgpuBindingKind::Sampler),
];

/// クリップ合成: content_tex, mold_tex, clip_sampler。
/// uniformはpush word（mode/hue/tolerance/blend_edge）。
pub(super) const NGPU_CLIP_COMPOSITE_BINDINGS: &[NgpuBinding] = &[
    binding(0, "content_tex", NgpuBindingKind::SampledTexture),
    binding(1, "mold_tex", NgpuBindingKind::SampledTexture),
    binding(2, "clip_sampler", NgpuBindingKind::Sampler),
];

/// 平均値リダクション（compute）: src_tex, acc。
pub(super) const NGPU_REDUCE_MEAN_BINDINGS: &[NgpuBinding] = &[
    binding(0, "src_tex", NgpuBindingKind::SampledTexture),
    binding(1, "acc", NgpuBindingKind::StorageBuffer),
];

/// テクスチャ読み戻し（compute）: src, dst。
pub(super) const NGPU_READBACK_BINDINGS: &[NgpuBinding] = &[
    binding(0, "src", NgpuBindingKind::SampledTexture),
    binding(1, "dst", NgpuBindingKind::StorageBuffer),
];

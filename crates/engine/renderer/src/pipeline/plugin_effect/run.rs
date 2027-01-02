//! プラグインのパイプライン生成と実行。

use super::super::{
    Buffer, BufferUse, Color, ColorAttachment, CommandEncoder, ComputePipeline, LoadOp, PushWords,
    RenderEngine, RenderPassDesc, RenderPipeline, ResourceAccess, ResourceUse, StoreOp, Target,
    Texture, TextureUse, Value, create_render_target, create_scattered_buffer, effects, encoder,
};
use super::PixelRect;
use super::{
    CACHE_HANDLE, CUSTOM_STATE, CustomState, EFFECT_PRELUDE, EffectContext,
    custom_exec_computeshader, custom_exec_pixelshader, custom_get_resource_data,
    custom_get_resource_size, custom_release_resource, custom_set_resource_data, declares_map,
    user_shader, wrap_compute_slang, wrap_effect_slang,
};
use ngpu::api::encoder::{ComputePassDesc, DrawRange, ScissorRect, WorkgroupCount};
use ngpu::api::pipeline::{
    AnySignature, Blend, ColorTargetState, ColorWrites, ComputePipelineDesc, DepthStencilState,
    DepthWrite, PrimitiveTopology, RenderPipelineDesc, SampleCount, VertexBufferLayout,
};
use ngpu::api::resource::{
    CompareFunction, DepthFormat, FrameBindlessId, RenderFormat, TextureDataLayout, TextureRegion,
};
use ngpu::api::shader::{ComputeStage, FragmentStage, ShaderDesc, VertexStage};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use zexium_effect_api::EffectRenderContext;
use zexium_shared_abi::ComputeDispatch;

impl<'d> RenderEngine<'d> {
    fn plugin_pipeline(&mut self, key: &str, source: &str) -> Option<RenderPipeline<'d>> {
        if let Some(p) = self.plugin_pipelines.get(key) {
            return Some(p.clone());
        }
        let wrapped = wrap_effect_slang(source);
        let desc = ShaderDesc {
            label: Some(key),
            source: &wrapped,
            gpu_types: &[],
        };
        let (vertex, fragment) = match (
            self.device.create_shader_as::<VertexStage>(&desc),
            self.device.create_shader_as::<FragmentStage>(&desc),
        ) {
            (Ok(vertex), Ok(fragment)) => (vertex, fragment),
            (Err(err), _) | (_, Err(err)) => {
                eprintln!("[Zexium] プラグインSlang生成失敗 {key}: {err}");
                return None;
            }
        };
        let pipeline = self
            .device
            .create_render_pipeline::<AnySignature, 1>(
                None,
                &RenderPipelineDesc {
                    label: Some(key),
                    vertex: &vertex,
                    fragment: &fragment,
                    vertex_layout: VertexBufferLayout::empty(),
                    topology: PrimitiveTopology::TriangleList,
                    targets: [ColorTargetState {
                        format: RenderFormat::Rgba16Float,
                        // 出力は乗算済みアルファ。空の面へ書くため合成しない。
                        blend: Blend::Replace,
                        write_mask: ColorWrites::ALL,
                    }],
                    depth_stencil: Some(DepthStencilState {
                        format: DepthFormat::Depth32Float,
                        depth_write: DepthWrite::Disabled,
                        depth_compare: CompareFunction::LessEqual,
                    }),
                    sample_count: SampleCount::X1,
                },
            )
            .map_err(|err| eprintln!("[Zexium] プラグインパイプライン生成失敗 {key}: {err}"))
            .ok()?;
        self.plugin_pipelines
            .insert(key.to_owned(), pipeline.clone());
        Some(pipeline)
    }

    fn uniform_buffer_for(&self, bytes: &[u8]) -> Option<Buffer<'d>> {
        let stride = bytes.len().max(16).next_multiple_of(16);
        let buffer = create_scattered_buffer(
            &self.device,
            "Plugin Effect Uniform",
            u64::try_from(stride).ok()?,
            u32::try_from(stride).ok()?,
        )
        .ok()?;
        let mut padded = bytes.to_vec();
        padded.resize(stride, 0);
        self.queue.write_buffer_sync(&buffer, 0, &padded).ok()?;
        Some(buffer)
    }

    /// Slangフラグメントを src→dst へ実行する。
    pub(in crate::pipeline) fn run_slang_fragment(
        &mut self,
        key: &str,
        source: &str,
        src: &Texture<'d>,
        aux: Option<&Texture<'d>>,
        uniform_bytes: &[u8],
        // 書き込み先と処理する矩形。矩形の外は `src` の画素を残す。`None` は全体。
        (dst, region): (&Texture<'d>, Option<PixelRect>),
    ) -> bool {
        let Some(pipeline) = self.plugin_pipeline(key, source) else {
            return false;
        };
        let Some(uniforms) = self.uniform_buffer_for(uniform_bytes) else {
            return false;
        };
        let whole = PixelRect {
            x: 0,
            y: 0,
            width: dst.width(),
            height: dst.height(),
        };
        let region = region.unwrap_or(whole);
        if region != whole {
            self.copy_texture(src, dst, whole.width, whole.height);
        }
        if region.width == 0 || region.height == 0 {
            return true;
        }
        let Ok(target) = create_render_target(&self.device, dst.width(), dst.height())
            .inspect_err(|error| eprintln!("[Zexium] {error}"))
        else {
            return false;
        };
        let Some(scissor) = target.prove_scissor(ScissorRect::new(
            region.x,
            region.y,
            region.width,
            region.height,
        )) else {
            return false;
        };
        let mut encoder = encoder(&self.device, "Plugin Effect Encoder");
        {
            let mut pass = encoder
                .begin_render_pass(&RenderPassDesc {
                    label: Some("Plugin Effect Pass"),
                    colors: &[ColorAttachment {
                        target: &target,
                        index: 0,
                        load: LoadOp::Clear(Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        }),
                        store: StoreOp::Store,
                    }],
                    depth_clear: Some(1.0),
                    proof: None,
                })
                .set_pipeline(&pipeline);
            pass.set_scissor_rect(scissor);
            let aux_tex = aux.unwrap_or(&self.dummy_map_texture);
            let has_map = declares_map(source);
            let has_uniforms = source.contains("struct Uniforms");
            let mut ids = Vec::new();
            if let (Some(input), Some(sampler)) = (
                src.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id().map(FrameBindlessId::erase_kind),
            ) {
                ids.push(input);
                ids.push(sampler);
                if has_map && let Some(map) = aux_tex.bindless_id(ResourceAccess::Read, 0) {
                    ids.push(map);
                    ids.push(sampler);
                }
                if has_uniforms && let Some(u) = uniforms.bindless_id(ResourceAccess::Read) {
                    ids.push(u);
                }
                pass.declare_uses(&[
                    ResourceUse::texture(src, TextureUse::FRAGMENT_SAMPLED_READ),
                    ResourceUse::texture(aux_tex, TextureUse::FRAGMENT_SAMPLED_READ),
                    ResourceUse::buffer(&uniforms, BufferUse::FRAGMENT_UNIFORM_READ),
                ]);
                pass.set_bindings(&ids, PushWords::new([0]));
                pass.draw(DrawRange::count(3), DrawRange::ONE);
            }
        }
        if !Self::copy_plugin_output(&mut encoder, &target, dst, region, whole) {
            return false;
        }
        self.submit(encoder);
        true
    }

    /// 描いた結果を書き込み先へ写す。矩形指定時はその範囲だけ写す。
    fn copy_plugin_output(
        encoder: &mut CommandEncoder<'d>,
        target: &Target<'d>,
        dst: &Texture<'d>,
        region: PixelRect,
        whole: PixelRect,
    ) -> bool {
        if region == whole {
            encoder.copy_render_target_to_texture(target, dst);
            return true;
        }
        let Ok(drawn) = target.texture(0) else {
            return false;
        };
        let layout = TextureDataLayout {
            mip_level: 0,
            x: region.x,
            y: region.y,
            width: region.width,
            height: region.height,
        };
        let (Ok(src_region), Ok(dst_region)) = (
            TextureRegion::new(&drawn, layout),
            TextureRegion::new(dst, layout),
        ) else {
            return false;
        };
        encoder.copy_texture_to_texture(&src_region, &dst_region);
        true
    }

    fn compute_pipeline(&mut self, key: &str, source: &str) -> Option<ComputePipeline<'d>> {
        if let Some(p) = self.plugin_compute_pipelines.get(key) {
            return Some(p.clone());
        }
        let wrapped = wrap_compute_slang(source);
        let shader = self
            .device
            .create_shader_as::<ComputeStage>(&ShaderDesc {
                label: Some(key),
                source: &wrapped,
                gpu_types: &[],
            })
            .ok()?;
        let pipeline = self
            .device
            .create_compute_pipeline::<AnySignature, _>(
                (),
                None,
                &ComputePipelineDesc {
                    label: Some(key),
                    shader: &shader,
                },
            )
            .ok()?;
        self.plugin_compute_pipelines
            .insert(key.to_owned(), pipeline.clone());
        Some(pipeline)
    }

    /// compute Slangを src→dst へ実行する。
    pub(in crate::pipeline) fn run_slang_compute(
        &mut self,
        key: &str,
        source: &str,
        src: &Texture<'d>,
        dst: &Texture<'d>,
        uniform_bytes: &[u8],
        dispatch: Option<ComputeDispatch>,
    ) -> bool {
        let Some(pipeline) = self.compute_pipeline(key, source) else {
            return false;
        };
        let Some(uniforms) = self.uniform_buffer_for(uniform_bytes) else {
            return false;
        };
        let mut encoder = encoder(&self.device, "Plugin Compute Encoder");
        {
            let mut pass = encoder
                .begin_compute_pass(&ComputePassDesc {
                    label: Some("Plugin Compute Pass"),
                })
                .set_pipeline(&pipeline);
            if let (Some(target), Some(input), Some(sampler)) = (
                dst.bindless_id(ResourceAccess::ReadWrite, 0),
                src.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id().map(FrameBindlessId::erase_kind),
            ) {
                let mut ids = vec![target, input, sampler];
                ids.extend(uniforms.bindless_id(ResourceAccess::Read));
                pass.declare_uses(&[
                    ResourceUse::texture(dst, TextureUse::COMPUTE_STORAGE_WRITE),
                    ResourceUse::texture(src, TextureUse::COMPUTE_SAMPLED_READ),
                    ResourceUse::buffer(&uniforms, BufferUse::COMPUTE_UNIFORM_READ),
                ]);
                pass.set_bindings(&ids, PushWords::new([0]));
                let (gx, gy, gz) = dispatch.map_or_else(
                    || {
                        (
                            self.render_width.div_ceil(8),
                            self.render_height.div_ceil(8),
                            1,
                        )
                    },
                    |d| (d.group_count_x, d.group_count_y, d.group_count_z),
                );
                let groups = |count: u32| {
                    WorkgroupCount::from_u32(count.clamp(1, WorkgroupCount::MAX))
                        .unwrap_or(WorkgroupCount::ONE)
                };
                pass.dispatch_workgroups(groups(gx), groups(gy), groups(gz));
            }
        }
        self.submit(encoder);
        true
    }

    /// プラグインエフェクト1件を実行する。
    pub(in crate::pipeline) fn run_plugin_effect(
        &mut self,
        effect_id: &str,
        params: &HashMap<String, Value>,
        context: &EffectContext,
        src: &Texture<'d>,
        dst: &Texture<'d>,
    ) -> bool {
        let Some(source) = effects::loader::by_id(effect_id) else {
            return false;
        };
        // 配置か外接矩形だけを変えるエフェクトは、画素を変えない。
        if source.is_geometry_only() {
            self.copy_texture(src, dst, self.render_width, self.render_height);
            return true;
        }
        let schema = source.param_schema();
        let values: Vec<f32> = schema
            .iter()
            .map(|row| {
                params
                    .get(&row.key)
                    .and_then(Value::as_number)
                    .unwrap_or(row.default_float)
            })
            .collect();
        if let Some(custom) = source.custom_render() {
            return self.run_custom_render(effect_id, custom, &values, context, src, dst);
        }
        let uniform_size = source.uniform_size().max(16) as usize;
        let mut uniform_bytes = vec![0u8; uniform_size];
        source.pack_uniform(&values, &mut uniform_bytes);
        context.append_to(&mut uniform_bytes);
        if let Some(compute) = source.compute_slang() {
            let dispatch = source.compute_dispatch(&values, self.render_width, self.render_height);
            return self.run_slang_compute(
                &format!("effect-compute:{effect_id}"),
                compute,
                src,
                dst,
                &uniform_bytes,
                dispatch,
            );
        }
        let slang = String::from_utf8_lossy(source.slang_bytes()).into_owned();
        if slang.trim().is_empty() {
            return false;
        }
        // 利用者のシェーダーは、内容ごとにパイプラインを分ける。
        let (key, slang) = user_shader(params).map_or_else(
            || (format!("effect:{effect_id}"), slang),
            |code| {
                let mut hasher = std::hash::DefaultHasher::new();
                code.hash(&mut hasher);
                let key = format!("user:{:x}", hasher.finish());
                (key, format!("{EFFECT_PRELUDE}\n{code}"))
            },
        );
        // 画像ファイルを指定するエフェクトは、その画像を `map_tex` で受け取る。
        let map = source
            .requires_texture_param_index()
            .and_then(|index| schema.get(index as usize))
            .and_then(|row| match params.get(&row.key) {
                Some(Value::FilePath(path)) if !path.is_empty() => self.image_texture(path),
                _ => None,
            });
        // 出力の範囲を宣言したエフェクトは、その矩形だけを処理する。
        let region = source
            .bounds(&zexium_ecs::systems::numeric_params(params), context.drawn)
            .map(|roi| PixelRect::covering(roi, dst.width(), dst.height()));
        self.run_slang_fragment(
            &key,
            &slang,
            src,
            map.as_ref(),
            &uniform_bytes,
            (dst, region),
        )
    }

    /// 画像ファイルのテクスチャ。読めないファイルは `None`。
    fn image_texture(&self, path: &str) -> Option<Texture<'d>> {
        let frame = self.media.frame_at(std::path::Path::new(path), 0, 0);
        frame.ok().flatten()
    }

    fn run_custom_render(
        &mut self,
        effect_id: &str,
        custom: unsafe extern "C" fn(*const EffectRenderContext, *const f32, u32) -> u32,
        values: &[f32],
        context: &EffectContext,
        src: &Texture<'d>,
        dst: &Texture<'d>,
    ) -> bool {
        let state = CustomState {
            engine: std::ptr::from_mut::<Self>(self),
            src: src.clone(),
            dst: dst.clone(),
            resources: HashMap::new(),
            context: *context,
        };
        let Ok(count) = u32::try_from(values.len()) else {
            return false;
        };
        // Safety: 状態はこの同期呼び出しの間だけ格納し、終了時に取り除く。
        let state: Box<CustomState<'static>> = unsafe { std::mem::transmute(Box::new(state)) };
        CUSTOM_STATE.with(|cell| *cell.borrow_mut() = Some(state));
        let ctx = EffectRenderContext {
            frame: context.values(),
            cache: &raw const CACHE_HANDLE,
            cache_identifier: std::ptr::null(),
            exec_pixelshader: custom_exec_pixelshader,
            exec_computeshader: custom_exec_computeshader,
            get_resource_size: custom_get_resource_size,
            get_resource_data: custom_get_resource_data,
            set_resource_data: custom_set_resource_data,
            release_resource: custom_release_resource,
        };
        let result = unsafe { custom(&raw const ctx, values.as_ptr(), count) };
        CUSTOM_STATE.with(|cell| *cell.borrow_mut() = None);
        if result != 0 {
            eprintln!("[Zexium] custom_render失敗 {effect_id}: code={result}");
        }
        result == 0
    }
}

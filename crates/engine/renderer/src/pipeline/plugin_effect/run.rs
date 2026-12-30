//! プラグインのパイプライン生成と実行。

use super::super::{
    Access, Buffer, Color, ColorAttachment, LoadOp, RenderEngine, RenderPassDesc, RenderPipeline,
    ResourceAccess, ResourceUse, StoreOp, Texture, Value, create_render_target, effects,
};
use super::{
    CACHE_HANDLE, CUSTOM_STATE, CustomState, EFFECT_PRELUDE, EffectContext,
    custom_exec_computeshader, custom_exec_pixelshader, custom_get_resource_data,
    custom_get_resource_size, custom_release_resource, custom_set_resource_data, declares_map,
    user_shader, wrap_compute_slang, wrap_effect_slang,
};
use ngpu::api::{
    BufferDesc, BufferFlags, BufferKind, ColorTargetState, ColorWrites, CompareFunction,
    ComputePipeline, ComputePipelineDesc, DepthFormat, DepthStencilState, PrimitiveTopology,
    RenderPipelineDesc, SampleCount, ShaderDesc, TextureFormat, VertexBufferLayout,
};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use zexium_effect_api::EffectRenderContext;
use zexium_shared_abi::ComputeDispatch;

impl RenderEngine {
    fn plugin_pipeline(&mut self, key: &str, source: &str) -> Option<RenderPipeline> {
        if let Some(p) = self.plugin_pipelines.get(key) {
            return Some(p.clone());
        }
        let wrapped = wrap_effect_slang(source);
        let shader = match self.device.create_shader(&ShaderDesc {
            label: Some(key),
            source: &wrapped,
            gpu_types: &[],
        }) {
            Ok(shader) => shader,
            Err(err) => {
                eprintln!("[Zexium] プラグインSlang生成失敗 {key}: {err}");
                return None;
            }
        };
        let pipeline = self
            .device
            .create_render_pipeline(&RenderPipelineDesc {
                vertex: &shader,
                fragment: &shader,
                vertex_layout: VertexBufferLayout::empty(),
                topology: PrimitiveTopology::TriangleList,
                targets: &[ColorTargetState {
                    format: TextureFormat::Rgba16Float,
                    // 出力は乗算済みアルファ。空の面へ書くため合成しない。
                    blend: None,
                    write_mask: ColorWrites::ALL,
                }],
                depth_stencil: Some(DepthStencilState {
                    format: DepthFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: CompareFunction::LessEqual,
                }),
                sample_count: SampleCount::X1,
            })
            .map_err(|err| eprintln!("[Zexium] プラグインパイプライン生成失敗 {key}: {err}"))
            .ok()?;
        self.plugin_pipelines
            .insert(key.to_owned(), pipeline.clone());
        Some(pipeline)
    }

    fn uniform_buffer_for(&self, bytes: &[u8]) -> Option<Buffer> {
        let stride = (bytes.len().max(16)).div_ceil(16) * 16;
        let buffer = self
            .device
            .create_buffer(&BufferDesc {
                label: Some("Plugin Effect Uniform"),
                size: stride as u64,
                kind: BufferKind::Scattered,
                element_stride: Some(stride as u32),
                flags: BufferFlags::COPY_DST,
            })
            .ok()?;
        let mut padded = vec![0u8; stride];
        padded[..bytes.len()].copy_from_slice(bytes);
        self.queue.write_buffer(&buffer, 0, &padded).ok()?;
        Some(buffer)
    }

    /// Slangフラグメントを src→dst へ実行する。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::pipeline) fn run_slang_fragment(
        &mut self,
        key: &str,
        source: &str,
        src: &Texture,
        aux: Option<&Texture>,
        dst: &Texture,
        size: (u32, u32),
        uniform_bytes: &[u8],
    ) -> bool {
        let Some(pipeline) = self.plugin_pipeline(key, source) else {
            return false;
        };
        let Some(uniforms) = self.uniform_buffer_for(uniform_bytes) else {
            return false;
        };
        let target = create_render_target(&self.device, size.0, size.1);
        let mut encoder = self
            .device
            .create_command_encoder(Some("Plugin Effect Encoder"));
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDesc {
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
            });
            let aux_tex = aux.unwrap_or(&self.dummy_map_texture);
            pass.declare_uses(&[
                ResourceUse::texture(src, Access::READ | Access::SAMPLED),
                ResourceUse::texture(aux_tex, Access::READ | Access::SAMPLED),
                ResourceUse::buffer(&uniforms, Access::READ | Access::UNIFORM),
            ]);
            pass.set_pipeline(&pipeline);
            let has_map = declares_map(source);
            let has_uniforms = source.contains("struct Uniforms");
            let mut ids = Vec::new();
            if let (Some(input), Some(sampler)) = (
                src.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id(),
            ) {
                ids.push(input);
                ids.push(sampler);
                if has_map {
                    if let Some(map) = aux_tex.bindless_id(ResourceAccess::Read, 0) {
                        ids.push(map);
                        ids.push(sampler);
                    }
                }
                if has_uniforms {
                    if let Some(u) = uniforms.bindless_id(ResourceAccess::Read) {
                        ids.push(u);
                    }
                }
                pass.set_bindings(&ids, &[0]);
                pass.draw(0..3, 0..1);
            }
        }
        encoder.copy_render_target_to_texture(&target, dst);
        self.submit(encoder);
        true
    }

    fn compute_pipeline(&mut self, key: &str, source: &str) -> Option<ComputePipeline> {
        if let Some(p) = self.plugin_compute_pipelines.get(key) {
            return Some(p.clone());
        }
        let wrapped = wrap_compute_slang(source);
        let shader = self
            .device
            .create_shader(&ShaderDesc {
                label: Some(key),
                source: &wrapped,
                gpu_types: &[],
            })
            .ok()?;
        let pipeline = self
            .device
            .create_compute_pipeline(&ComputePipelineDesc {
                label: Some(key),
                shader: &shader,
            })
            .ok()?;
        self.plugin_compute_pipelines
            .insert(key.to_owned(), pipeline.clone());
        Some(pipeline)
    }

    /// compute Slangを src→dst へ実行する。uniform_bytes が空なら
    /// uniforms/index 引数なし規約（Lua compute）として扱う。
    pub(in crate::pipeline) fn run_slang_compute(
        &mut self,
        key: &str,
        source: &str,
        src: &Texture,
        dst: &Texture,
        uniform_bytes: &[u8],
        dispatch: Option<ComputeDispatch>,
    ) -> bool {
        let Some(pipeline) = self.compute_pipeline(key, source) else {
            return false;
        };
        let uniforms = if uniform_bytes.is_empty() {
            None
        } else {
            self.uniform_buffer_for(uniform_bytes)
        };
        let mut encoder = self
            .device
            .create_command_encoder(Some("Plugin Compute Encoder"));
        {
            let mut pass = encoder.begin_compute_pass(Some("Plugin Compute Pass"));
            let mut uses = vec![
                ResourceUse::texture(dst, Access::WRITE | Access::STORAGE),
                ResourceUse::texture(src, Access::READ | Access::SAMPLED),
            ];
            if let Some(u) = &uniforms {
                uses.push(ResourceUse::buffer(u, Access::READ | Access::UNIFORM));
            }
            pass.declare_uses(&uses);
            pass.set_pipeline(&pipeline);
            if let (Some(target), Some(input), Some(sampler)) = (
                dst.bindless_id(ResourceAccess::ReadWrite, 0),
                src.bindless_id(ResourceAccess::Read, 0),
                self.sampler.bindless_id(),
            ) {
                let mut ids = vec![target, input, sampler];
                if let Some(u) = &uniforms {
                    if let Some(id) = u.bindless_id(ResourceAccess::Read) {
                        ids.push(id);
                    }
                }
                pass.set_bindings(&ids, &[0]);
                let (gx, gy, gz) = dispatch.map_or(
                    (
                        self.render_width.div_ceil(8),
                        self.render_height.div_ceil(8),
                        1,
                    ),
                    |d| (d.group_count_x, d.group_count_y, d.group_count_z),
                );
                pass.dispatch_workgroups(gx.max(1), gy.max(1), gz.max(1));
            }
        }
        self.submit(encoder);
        true
    }

    /// プラグイン／Luaエフェクト1件を実行する。
    pub(in crate::pipeline) fn run_plugin_effect(
        &mut self,
        effect_id: &str,
        params: &HashMap<String, Value>,
        context: &EffectContext,
        src: &Texture,
        dst: &Texture,
    ) -> bool {
        // Lua compute（register_compute）として登録されたID。
        if let Some(def) = self
            .lua_computes
            .iter()
            .find(|d| d.id == effect_id)
            .cloned()
        {
            return self.run_slang_compute(
                &format!("lua-compute:{effect_id}"),
                &def.slang,
                src,
                dst,
                &[],
                None,
            );
        }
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
            .map(|row| match params.get(&row.key) {
                Some(Value::Number(n)) => *n as f32,
                Some(Value::Bool(b)) => {
                    if *b {
                        1.0
                    } else {
                        0.0
                    }
                }
                Some(Value::Enum(i)) => *i as f32,
                _ => row.default_float,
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
        let (key, slang) = match user_shader(params) {
            Some(code) => {
                let mut hasher = std::hash::DefaultHasher::new();
                code.hash(&mut hasher);
                let key = format!("user:{:x}", hasher.finish());
                (key, format!("{EFFECT_PRELUDE}\n{code}"))
            }
            None => (format!("effect:{effect_id}"), slang),
        };
        // 画像ファイルを指定するエフェクトは、その画像を `map_tex` で受け取る。
        let map = source
            .requires_texture_param_index()
            .and_then(|index| schema.get(index as usize))
            .and_then(|row| match params.get(&row.key) {
                Some(Value::FilePath(path)) if !path.is_empty() => self.image_texture(path),
                _ => None,
            });
        self.run_slang_fragment(
            &key,
            &slang,
            src,
            map.as_ref(),
            dst,
            (self.render_width, self.render_height),
            &uniform_bytes,
        )
    }

    /// 画像ファイルのテクスチャ。読めないファイルは `None`。
    fn image_texture(&self, path: &str) -> Option<Texture> {
        let frame = zexium_media_runtime::cache::global().frame_at(
            std::path::Path::new(path),
            0,
            0,
            &self.device,
            &self.queue,
        );
        match frame {
            Ok(zexium_media_api::MediaFrame::Rgba(texture)) => Some(texture),
            _ => None,
        }
    }

    fn run_custom_render(
        &mut self,
        effect_id: &str,
        custom: unsafe extern "C" fn(*const EffectRenderContext, *const f32, u32) -> u32,
        values: &[f32],
        context: &EffectContext,
        src: &Texture,
        dst: &Texture,
    ) -> bool {
        let state = CustomState {
            engine: self as *mut RenderEngine,
            src: src.clone(),
            dst: dst.clone(),
            resources: HashMap::new(),
            context: *context,
        };
        CUSTOM_STATE.with(|cell| *cell.borrow_mut() = Some(Box::new(state)));
        let ctx = EffectRenderContext {
            frame: context.values(),
            cache: &CACHE_HANDLE,
            cache_identifier: std::ptr::null(),
            exec_pixelshader: custom_exec_pixelshader,
            exec_computeshader: custom_exec_computeshader,
            get_resource_size: custom_get_resource_size,
            get_resource_data: custom_get_resource_data,
            set_resource_data: custom_set_resource_data,
            release_resource: custom_release_resource,
        };
        let result = unsafe { custom(&ctx, values.as_ptr(), values.len() as u32) };
        CUSTOM_STATE.with(|cell| *cell.borrow_mut() = None);
        if result != 0 {
            eprintln!("[Zexium] custom_render失敗 {effect_id}: code={result}");
        }
        result == 0
    }
}

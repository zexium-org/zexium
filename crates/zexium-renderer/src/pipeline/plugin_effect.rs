//! ABI v2 プラグインエフェクト実行（Slang公開）。
//!
//! プラグイン／Luaエフェクトが公開するSlangフラグメント
//! （prelude＋`fs_main(VertexOutput)`、`u` uniform、`input_tex`、
//! 任意で `map_tex`）をngpu bindless形式へ変換してコンパイルし、
//! フルスクリーンパスで実行する。compute_slang／Lua computeは
//! `cs_main(DirectSpatial<float4> target, Interpolated<float4> input_tex,
//! Filter input_sampler, BufRO<Uniforms> uniforms, uint index, ThreadId id)`
//! （Lua computeはuniforms/index無し）規約で実行する。
//! custom_renderは `EffectRenderContext` 経由で同じ実行系へ接続する。

use super::*;
use ngpu::api::{
    BufferDesc, BufferFlags, BufferKind, ColorTargetState, ColorWrites, CompareFunction,
    ComputePipeline, ComputePipelineDesc, DepthFormat, DepthStencilState, PrimitiveTopology,
    RenderPipelineDesc, SampleCount, ShaderDesc, TextureFormat, VertexBufferLayout,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use zexium_ecs::systems::ClipSpan;
use zexium_effect_api::{CacheHandle, CacheImageRef, EffectRenderContext};
use zexium_shared_abi::Roi;
use zexium_shared_abi::{ComputeDispatch, ResourceKind, ResourceRef, StrRef};

pub(super) const EFFECT_PRELUDE: &str =
    include_str!("../../../effect/api/slang/effect_prelude.slang");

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
fn declares_map(source: &str) -> bool {
    strip_line_comments(source).contains("map_tex")
}

/// プラグインSlang（prelude込み／フラグメントのみ）をngpu形式へ変換する。
pub(super) fn wrap_effect_slang(source: &str) -> String {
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
    if let Some(pos) = src.find("fs_main(VertexOutput") {
        let after = &src[pos..];
        if let Some(close) = after.find(')') {
            let sig_end = pos + close;
            let arg = src[pos + "fs_main(".len()..sig_end].to_owned();
            src.replace_range(pos..=sig_end, &format!("fs_main({params}{arg})"));
            if has_uniforms {
                if let Some(brace) = src[pos..].find('{') {
                    let at = pos + brace + 1;
                    src.insert_str(at, "\n    Uniforms u = uniforms[index];");
                }
            }
        }
    }
    if !src.contains("import ngpu_std") {
        src = format!("import ngpu_std;\n{src}");
    }
    src
}

/// compute Slangをngpu形式へ変換する（import補完と属性置換のみ）。
pub(super) fn wrap_compute_slang(source: &str) -> String {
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

/// オブジェクトSlang（vs_main/fs_main、`u` uniform）をngpu形式へ変換する。
pub(super) fn wrap_object_slang(source: &str) -> String {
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
        if let Some(brace) = src[pos..].find('{') {
            let at = pos + brace + 1;
            src.insert_str(at, "\n    Uniforms u = uniforms[index];");
        }
    }
    if !src.contains("import ngpu_std") {
        src = format!("import ngpu_std;\n{src}");
    }
    src
}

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
    pub(super) fn run_slang_fragment(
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
    pub(super) fn run_slang_compute(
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
    pub(super) fn run_plugin_effect(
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

/// 描いた画像の使い道。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Usage {
    #[default]
    Exporting = 0,
    Playing = 1,
    Paused = 2,
}

/// 利用者が書いたシェーダー。`shader_source` の文字列か `shader_file` の内容。
fn user_shader(params: &HashMap<String, Value>) -> Option<String> {
    match (params.get("shader_source"), params.get("shader_file")) {
        (Some(Value::Text(code)), _) if !code.trim().is_empty() => Some(code.clone()),
        (_, Some(Value::FilePath(path))) if !path.is_empty() => std::fs::read_to_string(path).ok(),
        _ => None,
    }
}

/// エフェクトへ uniform の末尾で渡す実行文脈（prelude の `EffectFrame`）。
#[derive(Clone, Copy, Debug)]
pub(super) struct EffectContext {
    pub(super) span: ClipSpan,
    pub(super) fps: u32,
    pub(super) bounds: Roi,
    /// ランダム系の乱数列をオブジェクトごとに分ける種。
    pub(super) seed: u16,
    pub(super) usage: Usage,
}

impl EffectContext {
    fn values(&self) -> [f32; 8] {
        [
            self.span.local_frame as f32,
            self.span.duration as f32,
            self.fps as f32,
            f32::from(self.seed),
            self.bounds.x,
            self.bounds.y,
            self.bounds.w,
            self.bounds.h,
        ]
    }

    fn append_to(&self, uniform: &mut Vec<u8>) {
        uniform.resize(uniform.len().next_multiple_of(16), 0);
        uniform.extend_from_slice(bytemuck::cast_slice(&self.values()));
        let usage = [f32::from(self.usage as u8), 0.0, 0.0, 0.0];
        uniform.extend_from_slice(bytemuck::cast_slice(&usage));
    }
}

/// `mvp` が単位矩形を写す先の、画素座標の外接矩形。
/// 射影できない場合は画面全体とする。
pub(super) fn screen_bounds(mvp: &[f32; 16], width: f32, height: f32) -> Roi {
    let full = Roi {
        x: 0.0,
        y: 0.0,
        w: width,
        h: height,
    };
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        let clip = |row: usize| mvp[row] * x + mvp[4 + row] * y + mvp[12 + row];
        let w = clip(3);
        if w <= f32::EPSILON {
            return full;
        }
        let pixel = [
            (clip(0) / w + 1.0) * 0.5 * width,
            (1.0 - clip(1) / w) * 0.5 * height,
        ];
        for axis in 0..2 {
            min[axis] = min[axis].min(pixel[axis]);
            max[axis] = max[axis].max(pixel[axis]);
        }
    }
    Roi {
        x: min[0],
        y: min[1],
        w: max[0] - min[0],
        h: max[1] - min[1],
    }
}

struct CustomState {
    engine: *mut RenderEngine,
    src: Texture,
    dst: Texture,
    resources: HashMap<String, Texture>,
    context: EffectContext,
}

/// パスのシェーダーを識別するキー。呼び出し順ではなく内容で決める。
fn source_key(prefix: &str, source: &str) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(source, &mut hasher);
    format!("{prefix}:{:x}", std::hash::Hasher::finish(&hasher))
}

thread_local! {
    static CUSTOM_STATE: RefCell<Option<Box<CustomState>>> = const { RefCell::new(None) };
}

fn with_custom<R>(f: impl FnOnce(&mut CustomState, &mut RenderEngine) -> R) -> Option<R> {
    CUSTOM_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        let engine = unsafe { &mut *state.engine };
        Some(f(state, engine))
    })
}

fn resource_key(resource: ResourceRef) -> String {
    let name = unsafe { resource.name.try_as_str() }.unwrap_or("");
    format!("{:?}:{name}", resource.kind)
}

/// リソースの画素寸法。名前の末尾 `/N` は縦横を 1/2^N にした一時バッファを表す。
fn resource_size(engine: &RenderEngine, resource: ResourceRef) -> (u32, u32) {
    // Safety: 名前はプラグインの静的領域を指し、呼び出し中有効。
    let name = unsafe { resource.name.try_as_str() }.unwrap_or("");
    let level = name
        .rsplit_once('/')
        .and_then(|(_, level)| level.parse::<u32>().ok())
        .filter(|_| resource.kind == ResourceKind::Named)
        .unwrap_or(0);
    let scaled = |length: u32| length.checked_shr(level).unwrap_or(0).max(1);
    (scaled(engine.render_width), scaled(engine.render_height))
}

fn resolve_resource(
    state: &mut CustomState,
    engine: &mut RenderEngine,
    resource: ResourceRef,
) -> Option<Texture> {
    match resource.kind {
        ResourceKind::Object => Some(state.src.clone()),
        ResourceKind::Framebuffer => Some(state.dst.clone()),
        ResourceKind::Random => Some(engine.dummy_map_texture.clone()),
        ResourceKind::Named | ResourceKind::TempBuffer | ResourceKind::Cache => {
            let key = resource_key(resource);
            if let Some(tex) = state.resources.get(&key) {
                return Some(tex.clone());
            }
            let (width, height) = resource_size(engine, resource);
            let tex = create_effect_texture(&engine.device, width, height);
            state.resources.insert(key, tex.clone());
            Some(tex)
        }
        ResourceKind::Image => None,
    }
}

unsafe extern "C" fn custom_exec_pixelshader(
    data: *const u8,
    data_len: usize,
    target: ResourceRef,
    resources: *const ResourceRef,
    resource_count: u32,
    constant: *const u8,
    constant_len: usize,
) -> u32 {
    let source = unsafe { std::slice::from_raw_parts(data, data_len) };
    let source = String::from_utf8_lossy(source).into_owned();
    let constant = unsafe { std::slice::from_raw_parts(constant, constant_len) }.to_vec();
    let refs: Vec<ResourceRef> = if resources.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(resources, resource_count as usize) }.to_vec()
    };
    let ok = with_custom(|state, engine| {
        let Some(dst) = resolve_resource(state, engine, target) else {
            return false;
        };
        let src = refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
            .unwrap_or_else(|| state.src.clone());
        let aux = refs
            .get(1)
            .and_then(|r| resolve_resource(state, engine, *r));
        let mut constant = constant.clone();
        state.context.append_to(&mut constant);
        let key = source_key("custom-pixel", &source);
        let size = resource_size(engine, target);
        engine.run_slang_fragment(&key, &source, &src, aux.as_ref(), &dst, size, &constant)
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
}

unsafe extern "C" fn custom_exec_computeshader(
    data: *const u8,
    data_len: usize,
    targets: *const ResourceRef,
    target_count: u32,
    resources: *const ResourceRef,
    resource_count: u32,
    constant: *const u8,
    constant_len: usize,
    dispatch: ComputeDispatch,
) -> u32 {
    let source = unsafe { std::slice::from_raw_parts(data, data_len) };
    let source = String::from_utf8_lossy(source).into_owned();
    let constant = unsafe { std::slice::from_raw_parts(constant, constant_len) }.to_vec();
    let target_refs: Vec<ResourceRef> = if targets.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(targets, target_count as usize) }.to_vec()
    };
    let refs: Vec<ResourceRef> = if resources.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(resources, resource_count as usize) }.to_vec()
    };
    let ok = with_custom(|state, engine| {
        let Some(dst) = target_refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
        else {
            return false;
        };
        let src = refs
            .first()
            .and_then(|r| resolve_resource(state, engine, *r))
            .unwrap_or_else(|| state.src.clone());
        let key = source_key("custom-compute", &source);
        engine.run_slang_compute(&key, &source, &src, &dst, &constant, Some(dispatch))
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
}

unsafe extern "C" fn custom_get_resource_size(
    _resource: ResourceRef,
    width: *mut u32,
    height: *mut u32,
) -> u32 {
    let ok = with_custom(|_state, engine| {
        unsafe {
            *width = engine.render_width;
            *height = engine.render_height;
        }
        true
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
}

unsafe extern "C" fn custom_get_resource_data(
    resource: ResourceRef,
    buffer: *mut u8,
    width: u32,
    height: u32,
    pitch: u32,
) -> u32 {
    let ok = with_custom(|state, engine| {
        let Some(tex) = resolve_resource(state, engine, resource) else {
            return false;
        };
        let flat = engine.read_texture_f32(&tex, width, height);
        for y in 0..height as usize {
            for x in 0..width as usize {
                let i = (y * width as usize + x) * 4;
                let out = unsafe { buffer.add(y * pitch as usize + x * 4) };
                for c in 0..4 {
                    let v = (flat[i + c].clamp(0.0, 1.0) * 255.0).round() as u8;
                    unsafe { *out.add(c) = v };
                }
            }
        }
        true
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
}

unsafe extern "C" fn custom_set_resource_data(
    resource: ResourceRef,
    buffer: *const u8,
    width: u32,
    height: u32,
    pitch: u32,
) -> u32 {
    let ok = with_custom(|state, engine| {
        let Some(tex) = resolve_resource(state, engine, resource) else {
            return false;
        };
        let mut bytes = Vec::with_capacity((width * height * 8) as usize);
        for y in 0..height as usize {
            for x in 0..width as usize {
                let inp = unsafe { buffer.add(y * pitch as usize + x * 4) };
                for c in 0..4 {
                    let v = f32::from(unsafe { *inp.add(c) }) / 255.0;
                    bytes.extend_from_slice(&half::f16::from_f32(v).to_le_bytes());
                }
            }
        }
        engine
            .queue
            .write_texture(
                &tex,
                &bytes,
                &ngpu::api::TextureDataLayout {
                    mip_level: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
            )
            .is_ok()
    })
    .unwrap_or(false);
    if ok { 0 } else { 1 }
}

unsafe extern "C" fn custom_release_resource(resource: ResourceRef) -> u32 {
    with_custom(|state, _engine| {
        state.resources.remove(&resource_key(resource));
    });
    0
}

unsafe extern "C" fn cache_get_image(_id: *const (), name: StrRef) -> CacheImageRef {
    let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
    let found = with_custom(|state, engine| {
        state
            .resources
            .get(&key)
            .map(|_| (engine.render_width, engine.render_height))
    })
    .flatten();
    match found {
        Some((width, height)) => CacheImageRef {
            resource: ResourceRef::cache(name),
            width,
            height,
            valid: 1,
        },
        None => CacheImageRef::empty(),
    }
}

unsafe extern "C" fn cache_create_image(
    _id: *const (),
    name: StrRef,
    width: u32,
    height: u32,
) -> CacheImageRef {
    with_custom(|state, engine| {
        let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
        let tex = create_effect_texture(&engine.device, width.max(1), height.max(1));
        state.resources.insert(key, tex);
    });
    CacheImageRef {
        resource: ResourceRef::cache(name),
        width,
        height,
        valid: 1,
    }
}

unsafe extern "C" fn cache_clear_image(_id: *const (), name: StrRef) {
    with_custom(|state, _engine| {
        let key = format!("Cache:{}", unsafe { name.try_as_str() }.unwrap_or(""));
        state.resources.remove(&key);
    });
}

static CACHE_HANDLE: CacheHandle = CacheHandle {
    get_image: cache_get_image,
    create_image: cache_create_image,
    clear_image: cache_clear_image,
};

#[cfg(test)]
mod tests {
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
}

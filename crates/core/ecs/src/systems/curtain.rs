use shipyard::EntityId;
use std::collections::HashMap;
use zexium_foundation::components::ClipMode;
use zexium_foundation::transform::{Camera, GlobalMatrix};
use zexium_foundation::types::Value;

#[derive(Clone, Copy)]
pub enum ControllerKind {
    Group {
        generate_framebuffer: bool,
        hide_captured: bool,
        camera: Option<Camera>,
    },
    Clip {
        mode: ClipMode,
        chroma_hue: f32,
        chroma_tolerance: f32,
        blend_edge: bool,
    },
}

pub struct CurtainInfo {
    pub entity: EntityId,
    pub layer: i32,
    pub span: (u32, u32),
    pub matrix: GlobalMatrix,
    pub effects: Vec<(String, HashMap<String, Value>)>,
    pub opacity: f32,
    pub kind: ControllerKind,
    pub render_self: bool,
}

impl CurtainInfo {
    pub const fn requires_fb(&self) -> bool {
        match self.kind {
            ControllerKind::Group {
                generate_framebuffer,
                ..
            } => generate_framebuffer,
            ControllerKind::Clip { .. } => true,
        }
    }

    pub const fn hide_captured(&self) -> bool {
        match self.kind {
            ControllerKind::Group { hide_captured, .. } => hide_captured,
            ControllerKind::Clip { .. } => false,
        }
    }
}

pub const fn curtain_covers_layer(curtain_layer: i32, span: (u32, u32), target_layer: i32) -> bool {
    let (down, up) = span;
    if target_layer > curtain_layer {
        target_layer <= curtain_layer.saturating_add_unsigned(down)
    } else {
        target_layer < curtain_layer && target_layer >= curtain_layer.saturating_sub_unsigned(up)
    }
}

pub fn group_only(chain: &[usize], controllers: &[CurtainInfo]) -> Vec<usize> {
    chain
        .iter()
        .copied()
        .filter(|&i| {
            controllers
                .get(i)
                .is_some_and(|c| matches!(c.kind, ControllerKind::Group { .. }))
        })
        .collect()
}

pub fn resolve_group_chain(
    obj_layer: i32,
    controllers: &[CurtainInfo],
    max_depth: i32,
) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut cursor_layer = obj_layer;
    let limit = usize::try_from(max_depth).unwrap_or(0);
    while chain.len() < limit {
        let nearest = controllers
            .iter()
            .enumerate()
            .filter(|(idx, c)| {
                !chain.contains(idx) && curtain_covers_layer(c.layer, c.span, cursor_layer)
            })
            .min_by_key(|(_, c)| cursor_layer.abs_diff(c.layer));
        let Some((idx, controller)) = nearest else {
            break;
        };
        chain.push(idx);
        cursor_layer = controller.layer;
    }
    chain
}

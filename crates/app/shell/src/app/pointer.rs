//! ポインタとホイールの操作。

use super::Slot;
use super::{DRAG_START, Drag, MARQUEE_START, ShellApp};
use crate::dock::{DIVIDER, Direction, Panel};
use crate::menus;
use crate::preview::{self, Gizmo};
use crate::properties::Param;
use crate::surface::{Axis, Part};
use crate::timeline::{Lift, MIN_DURATION, Placement, snap};
use contixion::canvas::CanvasEvent;
use contixion::editing::Editor;
use contixion::platform::Window;
use contixion::widget::Widgets;
use contixion::widgets::ScrollViewAction;
use zexium_actions::{AnyAction, PropertyAction, TimelineAction, TrackDragKind};
use zexium_foundation::num;
use zexium_sdk::extension::MenuLocation;

impl ShellApp<'_> {
    pub(super) fn press(
        &mut self,
        window: &Window,
        part: Part,
        event: CanvasEvent<Slot>,
        clicks: u32,
    ) {
        let at = event.at;
        if part == Part::CurveGraph {
            self.focus(window, None);
            self.curve_press(contixion::input::PointerButton::Primary, clicks, at);
            return;
        }
        let project = self.workspace().active();
        let world = project.world();
        let scale = world.zoom();
        self.drag = match part {
            Part::Text { target, value } => {
                self.edit(window, target, value);
                None
            }
            Part::Area(param) => self.press_area(window, param),
            Part::Preview => {
                let hit = preview::hit(world, self.preview.image, at, self.handles());
                self.press_preview(hit, at, clicks)
            }
            Part::Tool(tool) => {
                self.preview.tool = tool;
                None
            }
            Part::Ruler if event.modifiers.shift => {
                Some(Drag::Range(self.timeline.frame_at(scale, at[0])))
            }
            Part::Ruler => Some(Drag::Ruler),
            Part::Grid => {
                let layer = self.timeline.layer_at(at[1]);
                self.timeline_act(TimelineAction::ClearSelection);
                self.timeline_act(TimelineAction::SelectLayer { layer });
                Some(Drag::Ruler)
            }
            Part::Layer(layer) => {
                self.timeline_act(TimelineAction::SelectLayer { layer });
                self.timeline_act(TimelineAction::ToggleLayerVisible { layer });
                None
            }
            Part::Clip(_) if clicks == 2 => {
                self.layout
                    .reveal_beside(Panel::Properties, Panel::Timeline);
                self.save_layout();
                None
            }
            Part::Clip(id) => self.press_clip(id, at),
            Part::ClipEdge { id, end } => {
                self.select(id, false);
                self.placement(id)
                    .map(|start| Drag::Trim { id, start, end })
            }
            Part::TimelineBar(axis) => Some(Drag::TimelineBar { axis, last: at }),
            Part::Key {
                target,
                span,
                bar,
                frame,
            } => Some(Drag::Key {
                target,
                span,
                bar,
                frame,
            }),
            Part::Track { target, span, bar } if clicks == 2 => {
                let frame = track_frame(self.properties_x(), span, bar, at[0]);
                self.act(AnyAction::Property(PropertyAction::InsertKeyframePoint {
                    target,
                    frame,
                }));
                None
            }
            Part::Tab { path, index } => {
                if let Some(id) = self.shell_id() {
                    self.layout.activate(id, &path, index);
                    self.save_layout();
                }
                None
            }
            Part::CloseTab { panel, .. } => {
                self.layout.close(panel);
                self.save_layout();
                None
            }
            Part::Divider {
                path,
                bounds,
                direction,
            } => Some(Drag::Divider {
                path,
                bounds,
                direction,
            }),
            Part::CurveGraph | Part::Region(_) | Part::PropertiesBody | Part::Track { .. } => None,
        };
        if matches!(self.drag, Some(Drag::Gizmo(_))) {
            self.begin_group();
        }
        self.drag_to(at);
    }

    fn press_area(&mut self, window: &Window, param: Param) -> Option<Drag> {
        // 先に欄を離れ、前の欄の入力を反映する。
        self.focus(window, None);
        if let Some(value) = param.area_value(self.workspace().active().world()) {
            self.area.load(param, value);
            self.focus(window, Some(Slot::Area));
        }
        None
    }

    fn select(&mut self, id: usize, toggle: bool) {
        let Ok(object) = i32::try_from(id) else {
            return;
        };
        let selected = self.workspace().active().world().is_selected(id);
        if toggle {
            self.timeline_act(TimelineAction::ToggleObjectSelection { id: object });
        } else if !selected {
            self.timeline_act(TimelineAction::SelectObject {
                id: object,
                additive: false,
            });
        }
    }

    fn press_clip(&mut self, id: usize, at: [f32; 2]) -> Option<Drag> {
        let toggle = self.held().ctrl;
        self.select(id, toggle);
        let place = self.placement(id)?;
        self.timeline_act(TimelineAction::SelectLayer { layer: place.layer });
        if toggle || self.locked(place.layer) {
            return None;
        }
        let mut starts: Vec<(usize, Placement)> = self
            .workspace()
            .active()
            .selection()
            .into_iter()
            .filter_map(|id| Some((id, self.placement(id)?)))
            .filter(|(_, place)| !self.locked(place.layer))
            .collect();
        let ripple = self.workspace().ripple() && starts.len() == 1;
        if ripple {
            let world = self.workspace().active().world();
            starts.extend(world.followers(id, place.start));
        }
        let scale = self.workspace().active().world().zoom();
        Some(Drag::Clips {
            starts,
            from: at,
            grabbed: (
                self.timeline.frame_at(scale, at[0]),
                self.timeline.layer_at(at[1]),
            ),
            lift: (id, self.timeline.content(at)),
            ripple,
            moved: false,
        })
    }

    fn press_preview(
        &mut self,
        hit: Option<preview::Hit>,
        at: [f32; 2],
        clicks: u32,
    ) -> Option<Drag> {
        let held = self.held();
        let Some(hit) = hit else {
            self.timeline_act(TimelineAction::ClearSelection);
            return None;
        };
        if let preview::Hit::Object(id) = hit {
            self.select(id, held.ctrl && !held.alt);
            if !self.workspace().active().world().is_selected(id) {
                return None;
            }
        }
        let world = self.workspace().active().world();
        if clicks == 2 {
            let actions = preview::reset(world, hit);
            if !actions.is_empty() {
                self.group(actions);
                return None;
            }
        }
        Gizmo::grab(world, self.preview.image, hit, at, held)
            .map(|gizmo| Drag::Gizmo(Box::new(gizmo)))
    }

    pub(super) fn press_secondary(&mut self, part: Part, at: [f32; 2]) {
        let project = self.workspace().active();
        let world = project.world();
        let entries = match part {
            Part::Layer(layer) => {
                let mut entries = menus::layer(world, layer);
                entries.extend(self.extension_entries(&MenuLocation::TimelineLayer));
                entries
            }
            Part::Clip(id) | Part::ClipEdge { id, .. } => {
                self.select(id, false);
                let mut entries = menus::clip(self.workspace(), id);
                entries.extend(self.extension_entries(&MenuLocation::TimelineClip));
                entries
            }
            Part::Grid => {
                let keep = if self.held().ctrl {
                    project.selection()
                } else {
                    Vec::new()
                };
                self.drag = Some(Drag::Marquee {
                    from: at,
                    keep,
                    moved: false,
                });
                return;
            }
            Part::Key { target, frame, .. } => menus::key(&target, frame),
            Part::Track { target, .. } => menus::easing(world, &target),
            Part::Preview => {
                let grabbed = Gizmo::grab_camera(world, self.preview.image, at, self.held());
                if let Some(gizmo) = grabbed {
                    self.drag = Some(Drag::Gizmo(Box::new(gizmo)));
                    self.begin_group();
                    return;
                }
                match preview::hit(world, self.preview.image, at, None) {
                    Some(preview::Hit::Object(id)) => {
                        self.select(id, false);
                        menus::preview(self.workspace().active().world(), id)
                    }
                    _ => Vec::new(),
                }
            }
            Part::Region(path) | Part::Tab { path, .. } | Part::CloseTab { path, .. } => {
                let tabs = self.tabs_at(&path);
                menus::region(&path, &tabs)
            }
            Part::Divider { path, .. } => menus::divider(&path),
            _ => Vec::new(),
        };
        self.open_popup(entries);
    }

    /// つかんでいるものを `at` へ動かす。
    pub(super) fn drag_to(&mut self, at: [f32; 2]) {
        if self.curve_drag(at) {
            return;
        }
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let shift = self.ui.modifiers.shift;
        match &mut drag {
            Drag::Key { .. } => {}
            Drag::Divider {
                path,
                bounds,
                direction,
            } => {
                if let Some(id) = self.shell_id() {
                    let [x, y, w, h] = *bounds;
                    let (offset, length) = match direction {
                        Direction::Row => (at[0] - x, w),
                        Direction::Column => (at[1] - y, h),
                    };
                    let ratio = (offset - DIVIDER / 2.0) / (length - DIVIDER).max(1.0);
                    self.layout.set_ratio(id, path, ratio);
                }
            }
            Drag::Ruler => {
                let world = self.workspace().active().world();
                let frame = self.timeline.frame_at(world.zoom(), at[0]);
                self.timeline_act(TimelineAction::Seek { frame });
            }
            Drag::Range(from) => {
                let world = self.workspace().active().world();
                let to = self.timeline.frame_at(world.zoom(), at[0]);
                let range = (*from != to).then(|| ((*from).min(to), (*from).max(to)));
                self.timeline_act(TimelineAction::SetSelectionRange { range });
            }
            Drag::Clips {
                starts,
                from,
                grabbed,
                lift: (id, anchor),
                ripple,
                moved,
            } => {
                *moved = *moved || (at[0] - from[0]).hypot(at[1] - from[1]) >= DRAG_START;
                if *moved {
                    self.draft.clips = self.moved_clips(starts, *grabbed, at, *ripple, !shift);
                    self.draft.lift = Some(Lift {
                        grabbed: *id,
                        from: *anchor,
                        to: self.timeline.content(at),
                    });
                }
            }
            Drag::Trim { id, start, end } => {
                let place = self.trimmed(*id, *start, *end, at[0], !shift);
                self.draft.clips = [(*id, place)].into();
                if *end && self.workspace().ripple() {
                    let world = self.workspace().active().world();
                    let followers = world.followers(*id, start.end);
                    self.draft.clips.extend(
                        followers
                            .into_iter()
                            .map(|(id, follower)| (id, follower.shifted(place.end - start.end))),
                    );
                }
            }
            Drag::Marquee { from, moved, .. } => {
                *moved = *moved || (at[0] - from[0]).hypot(at[1] - from[1]) >= MARQUEE_START;
                self.draft.marquee = moved.then_some([*from, at]);
            }
            Drag::TimelineBar { axis, last } => {
                let delta = match axis {
                    Axis::Horizontal => at[0] - last[0],
                    Axis::Vertical => at[1] - last[1],
                };
                self.timeline.drag_bar(*axis, delta);
                self.follow = false;
                *last = at;
            }
            Drag::Gizmo(gizmo) => {
                // 選択のための押下が、手ぶれで移動にならないようにする。
                let [x, y] = gizmo.start();
                if self.preview.edited() || (at[0] - x).hypot(at[1] - y) >= DRAG_START {
                    let held = self.held();
                    let dragged = gizmo.drag(self.workspace().active().world(), at, held);
                    self.preview.dragging(&dragged, at, gizmo.part());
                    self.act_all(dragged.actions);
                }
            }
        }
        self.drag = Some(drag);
    }

    /// `grabbed` (フレーム, レイヤー) をつかんで `at` へ運んだ配置。埋まっていれば最も近い空き。
    fn moved_clips(
        &self,
        starts: &[(usize, Placement)],
        grabbed: (i32, i32),
        at: [f32; 2],
        ripple: bool,
        snaps: bool,
    ) -> std::collections::HashMap<usize, Placement> {
        let world = self.workspace().active().world();
        let layers = i32::try_from(world.layer_states().len()).unwrap_or(1);
        let top = starts
            .iter()
            .map(|(_, place)| place.layer)
            .min()
            .unwrap_or(0);
        let bottom = starts
            .iter()
            .map(|(_, place)| place.layer)
            .max()
            .unwrap_or(0);
        let ids: Vec<usize> = starts.iter().map(|(id, _)| *id).collect();
        let mut frames = self.timeline.frame_at(world.zoom(), at[0]) - grabbed.0;
        if snaps {
            let edges: Vec<i32> = starts
                .iter()
                .flat_map(|(_, place)| [place.start + frames, place.end + frames])
                .collect();
            frames += snap(world, &ids, &edges);
        }
        let rows = if ripple {
            0
        } else {
            (self.timeline.layer_at(at[1]) - grabbed.1).clamp(-top, layers - 1 - bottom)
        };
        let targets: Vec<Placement> = starts
            .iter()
            .map(|&(_, place)| Placement {
                layer: place.layer + rows,
                ..place.shifted(frames)
            })
            .collect();
        let shift = world.free_shift(&targets, &ids);
        ids.into_iter()
            .zip(targets.into_iter().map(|place| place.shifted(shift)))
            .collect()
    }

    fn trimmed(&self, id: usize, start: Placement, end: bool, x: f32, snaps: bool) -> Placement {
        let world = self.workspace().active().world();
        let mut frame = self.timeline.frame_at(world.zoom(), x);
        if snaps {
            frame += snap(world, &[id], &[frame]);
        }
        let mut place = start;
        if end {
            place.end = frame.max(start.start + MIN_DURATION);
        } else {
            place.start = frame.min(start.end - MIN_DURATION).max(0);
        }
        // 後続を連れて伸びる場合は、隣で止めない。
        if !(end && self.workspace().ripple()) {
            (place.start, place.end) = world.bounded_span(id, place.start, place.end);
        } else if let Some(length) = world.source_length(id) {
            place.end = place.end.min(place.start.saturating_add(length));
        }
        place
    }

    pub(super) fn release(&mut self, at: [f32; 2]) {
        if self.curve_release() {
            return;
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        let clips = std::mem::take(&mut self.draft.clips);
        let marquee = self.draft.marquee.take();
        self.draft.lift = None;
        let ripple = self.workspace().ripple();
        match drag {
            Drag::Divider { .. } => self.save_layout(),
            Drag::Gizmo(_) => {
                self.preview.drag_ended();
                self.end_group();
            }
            Drag::Clips {
                starts,
                moved: true,
                ..
            } => {
                let changed = starts
                    .iter()
                    .any(|(id, place)| clips.get(id).is_some_and(|new| new != place));
                if !changed {
                    return;
                }
                let placements = clips
                    .into_iter()
                    .map(|(id, place)| (id, place.start, place.layer))
                    .collect();
                self.timeline_act(TimelineAction::PlaceObjects { placements });
            }
            Drag::Trim { id, start, end } => {
                if let Some(place) = clips.get(&id).filter(|place| **place != start) {
                    self.timeline_act(TimelineAction::TrimObject {
                        id,
                        start_frame: place.start,
                        end_frame: place.end,
                        ripple: ripple && end,
                        snap: false,
                    });
                }
            }
            Drag::Marquee {
                keep, moved: true, ..
            } => {
                if let Some(marquee) = marquee {
                    let world = self.workspace().active().world();
                    let mut ids = self.timeline.enclosed(world, marquee);
                    ids.extend(keep);
                    self.timeline_act(TimelineAction::SelectObjects { ids });
                }
            }
            Drag::Marquee { .. } => {
                let scale = self.workspace().active().world().zoom();
                let frame = self.timeline.frame_at(scale, at[0]);
                let layer = self.timeline.layer_at(at[1]);
                self.timeline_act(TimelineAction::SelectLayer { layer });
                let entries = menus::grid(self.workspace(), frame, layer);
                self.open_popup(entries);
            }
            Drag::Key {
                target,
                span,
                bar,
                frame,
            } => {
                let to = track_frame(self.properties_x(), span, bar, at[0]);
                let held = self.held();
                let kind = match (held.shift, held.ctrl) {
                    (true, true) => TrackDragKind::Prefix,
                    (true, false) => TrackDragKind::Suffix,
                    _ => TrackDragKind::Single,
                };
                if to != frame {
                    self.act(AnyAction::Property(PropertyAction::DragKeyframeTrack {
                        target,
                        from: frame,
                        to,
                        kind,
                    }));
                }
            }
            _ => {}
        }
    }

    /// 画面上のドラッグを取りやめ、値を戻す。ドラッグ中でなければ `false`。
    pub(super) fn cancel_gizmo(&mut self) -> bool {
        let Some(Drag::Gizmo(gizmo)) = &self.drag else {
            return false;
        };
        if self.preview.edited() {
            let actions = gizmo.cancel(self.workspace().active().world());
            self.act_all(actions);
        }
        self.drag = None;
        self.preview.drag_ended();
        self.end_group();
        true
    }

    /// 押せる操作子。再生中は表示しないため、なし。
    fn handles(&self) -> Option<preview::Tool> {
        (!self.workspace().playing()).then_some(self.preview.tool)
    }

    /// ポインタの下の操作対象を覚える。
    pub(super) fn hover(&mut self, part: Option<&Part>, at: [f32; 2]) {
        self.preview.hover = match part {
            Some(Part::Preview) => preview::hit(
                self.workspace().active().world(),
                self.preview.image,
                at,
                self.handles(),
            ),
            _ => None,
        };
    }

    pub(super) fn wheel(&mut self, part: Option<&Part>, at: [f32; 2], [dx, dy]: [f32; 2]) {
        let held = self.held();
        let world = self.workspace().active().world();
        match part {
            _ if self.dialog.is_some() => {}
            Some(Part::CurveGraph) => self.curve_wheel(at, [dx, dy]),
            Some(Part::Ruler) => self.zoom_wheel(at[0], dy),
            _ if self.in_grid(at) && (held.ctrl || held.alt) => {
                self.zoom_wheel(at[0], dy);
            }
            Some(Part::Layer(_)) => self.timeline.scroll_by(0.0, -dy),
            _ if self.in_grid(at) => {
                self.follow = false;
                if held.shift {
                    self.timeline.scroll_by(0.0, -dy - dx);
                } else {
                    self.timeline.scroll_by(-dy - dx, 0.0);
                }
            }
            Some(Part::Preview) => {
                let frame = world.current_frame() - num::trunc_i32(f64::from(dy.signum()));
                self.timeline_act(TimelineAction::Seek { frame });
            }
            _ if self.over(Panel::Properties, at) => {
                self.send_scroll(
                    Slot::PropertiesScroll,
                    ScrollViewAction::Wheel { dx: 0.0, dy },
                );
            }
            _ => {}
        }
    }

    fn zoom_wheel(&mut self, x: f32, dy: f32) {
        if dy == 0.0 {
            return;
        }
        let zoom = self.workspace().active().world().zoom() * 100.0;
        let factor = if dy > 0.0 { 1.1 } else { 0.9 };
        // 小さい倍率でも必ず 1% は動かす。
        let step = zoom.mul_add(factor, -zoom).abs().max(1.0).copysign(dy);
        let percent = num::round_i32(f64::from((zoom + step).round()));
        self.zoom_to(TimelineAction::SetZoom { percent }, Some(x));
    }

    fn properties_x(&self) -> f32 {
        self.panel_rect(Panel::Properties)
            .map_or(0.0, |rect| rect[0])
    }

    /// 選んでいるウィンドウの領域 `path` にあるパネル。
    fn tabs_at(&self, path: &[bool]) -> Vec<Panel> {
        let Some(shell) = self.shell_id().and_then(|id| self.layout.shell(id)) else {
            return Vec::new();
        };
        let (areas, _) = shell.root.arrange([0.0; 4]);
        areas
            .into_iter()
            .find(|area| area.path == path)
            .map_or_else(Vec::new, |area| area.tabs.to_vec())
    }
}

/// 中間点の帯の上の `x` が指すフレーム。
fn track_frame(left: f32, (start, end): (i32, i32), [from, width]: [f32; 2], x: f32) -> i32 {
    let ratio = ((x - left - from - 7.0) / width.max(1.0)).clamp(0.0, 1.0);
    start + num::round_i32(f64::from((ratio * num::real_signed(end - start)).round()))
}

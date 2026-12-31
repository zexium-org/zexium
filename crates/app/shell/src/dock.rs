//! パネルの配置。ウィンドウごとに領域の分割木を持つ。
//!
//! パネルは全ウィンドウを通して 1 つだけ存在する。

use serde::{Deserialize, Serialize};

use crate::style::Rect;

/// 領域の区切りの太さ。
pub const DIVIDER: f32 = 5.0;
const RATIO: [f32; 2] = [0.05, 0.95];
const SIZE: [u32; 2] = [1440, 900];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    Timeline,
    Preview,
    Properties,
}

impl Panel {
    pub const ALL: [Self; 3] = [Self::Timeline, Self::Preview, Self::Properties];

    /// 画面に出す名前の翻訳キー。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Timeline => "タイムライン",
            Self::Preview => "プレビュー",
            Self::Properties => "オブジェクト設定",
        }
    }
}

/// 分割した 2 つの領域の並び。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// 左右。
    Row,
    /// 上下。
    Column,
}

/// 分割木の位置。根から、2 つの子のどちらへ進むかの列。`true` は後ろの子。
pub type Path = Vec<bool>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Area {
        tabs: Vec<Panel>,
        active: usize,
    },
    Split {
        direction: Direction,
        /// 前の子が占める割合。
        ratio: f32,
        first: Box<Self>,
        second: Box<Self>,
    },
}

impl Default for Node {
    fn default() -> Self {
        Self::area(Vec::new())
    }
}

/// 画面上の領域。
pub struct Area<'a> {
    pub path: Path,
    pub rect: Rect,
    pub tabs: &'a [Panel],
    pub active: usize,
}

impl Area<'_> {
    pub fn shown(&self) -> Option<Panel> {
        self.tabs.get(self.active).copied()
    }
}

/// 画面上の区切り。
pub struct Divider {
    pub path: Path,
    pub rect: Rect,
    /// 分割している範囲。割合の基準。
    pub bounds: Rect,
    pub direction: Direction,
}

impl Node {
    const fn area(tabs: Vec<Panel>) -> Self {
        Self::Area { tabs, active: 0 }
    }

    /// 領域を 2 つに分ける。元のタブは前の子に残る。
    fn split(direction: Direction, ratio: f32, first: Self, second: Self) -> Self {
        Self::Split {
            direction,
            ratio,
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    fn at(&mut self, path: &[bool]) -> Option<&mut Self> {
        let Some((&back, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Self::Area { .. } => None,
            Self::Split { first, second, .. } => if back { second } else { first }.at(rest),
        }
    }

    /// 全てのタブを、並び順で返す。
    fn panels(&self) -> Vec<Panel> {
        match self {
            Self::Area { tabs, .. } => tabs.clone(),
            Self::Split { first, second, .. } => {
                let mut panels = first.panels();
                panels.extend(second.panels());
                panels
            }
        }
    }

    fn remove(&mut self, panel: Panel) {
        match self {
            Self::Area { tabs, active } => {
                let Some(index) = tabs.iter().position(|&tab| tab == panel) else {
                    return;
                };
                tabs.remove(index);
                if *active > index || *active >= tabs.len() {
                    *active = active.saturating_sub(1);
                }
            }
            Self::Split { first, second, .. } => {
                first.remove(panel);
                second.remove(panel);
            }
        }
    }

    fn find(&self, panel: Panel) -> Option<(Path, usize)> {
        match self {
            Self::Area { tabs, .. } => tabs
                .iter()
                .position(|&tab| tab == panel)
                .map(|index| (Vec::new(), index)),
            Self::Split { first, second, .. } => [(false, first), (true, second)]
                .into_iter()
                .find_map(|(back, child)| {
                    let (mut path, index) = child.find(panel)?;
                    path.insert(0, back);
                    Some((path, index))
                }),
        }
    }

    /// 最初の空の領域。
    fn empty_area(&self) -> Option<Path> {
        match self {
            Self::Area { tabs, .. } => tabs.is_empty().then(Vec::new),
            Self::Split { first, second, .. } => [(false, first), (true, second)]
                .into_iter()
                .find_map(|(back, child)| {
                    let mut path = child.empty_area()?;
                    path.insert(0, back);
                    Some(path)
                }),
        }
    }

    /// 読み込んだ値を、描ける範囲へ直す。`seen` は既に現れたパネル。
    fn normalize(&mut self, seen: &mut Vec<Panel>) {
        match self {
            Self::Area { tabs, active } => {
                tabs.retain(|panel| {
                    let new = !seen.contains(panel);
                    seen.push(*panel);
                    new
                });
                *active = (*active).min(tabs.len().saturating_sub(1));
            }
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                *ratio = clamp_ratio(*ratio);
                first.normalize(seen);
                second.normalize(seen);
            }
        }
    }

    /// `rect` に配置した領域と区切り。
    pub fn arrange(&self, rect: Rect) -> (Vec<Area<'_>>, Vec<Divider>) {
        let mut placed = (Vec::new(), Vec::new());
        self.place(rect, Vec::new(), &mut placed);
        placed
    }

    fn place<'a>(
        &'a self,
        bounds @ [x, y, w, h]: Rect,
        path: Path,
        placed: &mut (Vec<Area<'a>>, Vec<Divider>),
    ) {
        match self {
            Self::Area { tabs, active } => placed.0.push(Area {
                path,
                rect: bounds,
                tabs,
                active: *active,
            }),
            Self::Split {
                direction,
                ratio,
                first,
                second,
            } => {
                let length = match direction {
                    Direction::Row => w,
                    Direction::Column => h,
                };
                let free = (length - DIVIDER).max(0.0);
                let head = (free * ratio).round();
                let tail = free - head;
                let [a, line, b] = match direction {
                    Direction::Row => [
                        [x, y, head, h],
                        [x + head, y, DIVIDER, h],
                        [x + head + DIVIDER, y, tail, h],
                    ],
                    Direction::Column => [
                        [x, y, w, head],
                        [x, y + head, w, DIVIDER],
                        [x, y + head + DIVIDER, w, tail],
                    ],
                };
                placed.1.push(Divider {
                    path: path.clone(),
                    rect: line,
                    bounds,
                    direction: *direction,
                });
                first.place(a, [path.as_slice(), &[false]].concat(), placed);
                second.place(b, [path.as_slice(), &[true]].concat(), placed);
            }
        }
    }
}

const fn clamp_ratio(ratio: f32) -> f32 {
    if ratio.is_finite() {
        ratio.clamp(RATIO[0], RATIO[1])
    } else {
        0.5
    }
}

/// 1 つのウィンドウの配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shell {
    /// 0 は主ウィンドウ。
    pub id: u32,
    pub root: Node,
    /// 論理 px。
    pub size: [u32; 2],
    /// 物理 px。取得できない環境では `None`。
    pub position: Option<[i32; 2]>,
}

impl Shell {
    fn new(id: u32) -> Self {
        Self {
            id,
            root: Node::default(),
            size: SIZE,
            position: None,
        }
    }

    pub const fn is_empty(&self) -> bool {
        matches!(&self.root, Node::Area { tabs, .. } if tabs.is_empty())
    }
}

/// 位置を設定で選ぶバー。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Menu,
    ProjectTabs,
    SceneTabs,
}

/// バーを置く先。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Panel(Panel),
    /// 主ウィンドウ。
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub host: Host,
    pub top: bool,
}

const PLACES: [(Host, bool, &str); 6] = [
    (Host::Panel(Panel::Timeline), true, "タイムラインの上"),
    (Host::Panel(Panel::Timeline), false, "タイムラインの下"),
    (Host::Panel(Panel::Preview), true, "プレビューの上"),
    (Host::Panel(Panel::Preview), false, "プレビューの下"),
    (Host::Window, true, "ウィンドウの上"),
    (Host::Window, false, "ウィンドウの下"),
];

impl Bar {
    /// 上に置くものほど外側になる順。
    pub const ALL: [Self; 3] = [Self::Menu, Self::ProjectTabs, Self::SceneTabs];

    /// `PLACES` の既定の位置。
    const fn base(self) -> usize {
        match self {
            Self::Menu => 0,
            Self::ProjectTabs => 2,
            Self::SceneTabs => 1,
        }
    }

    fn entry(self, stored: usize) -> (Host, bool, &'static str) {
        let index = (self.base() + stored % PLACES.len()) % PLACES.len();
        PLACES
            .get(index)
            .copied()
            .unwrap_or((Host::Window, true, ""))
    }

    /// 保存値 `stored` の位置。0 は既定。
    pub fn place(self, stored: i32) -> Place {
        let (host, top, _) = self.entry(usize::try_from(stored).unwrap_or(0));
        Place { host, top }
    }

    /// 保存値の順に並べた、位置の名前の翻訳キー。
    pub fn choices(self) -> [&'static str; PLACES.len()] {
        std::array::from_fn(|stored| self.entry(stored).2)
    }
}

/// 全ウィンドウの配置。先頭は主ウィンドウ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    shells: Vec<Shell>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            shells: vec![Shell::new(0)],
        }
    }
}

impl Layout {
    /// 保存した内容。読めない値は既定へ戻す。
    pub fn parse(json: &str) -> Self {
        let mut layout: Self = serde_json::from_str(json).unwrap_or_default();
        if layout.shell(0).is_none() {
            layout.shells.insert(0, Shell::new(0));
        }
        let mut ids = Vec::new();
        let mut seen = Vec::new();
        layout.shells.retain_mut(|shell| {
            if ids.contains(&shell.id) {
                return false;
            }
            ids.push(shell.id);
            shell.root.normalize(&mut seen);
            true
        });
        layout.shells.sort_by_key(|shell| shell.id);
        layout
    }

    pub fn shells(&self) -> &[Shell] {
        &self.shells
    }

    pub fn shell(&self, id: u32) -> Option<&Shell> {
        self.shells.iter().find(|shell| shell.id == id)
    }

    pub fn shell_mut(&mut self, id: u32) -> Option<&mut Shell> {
        self.shells.iter_mut().find(|shell| shell.id == id)
    }

    fn node(&mut self, id: u32, path: &[bool]) -> Option<&mut Node> {
        self.shell_mut(id)?.root.at(path)
    }

    /// 空のウィンドウを増やす。
    pub fn add_shell(&mut self) {
        let id = self.shells.iter().map(|shell| shell.id).max().unwrap_or(0) + 1;
        self.shells.push(Shell::new(id));
    }

    /// 主ウィンドウ以外を閉じる。
    pub fn remove_shell(&mut self, id: u32) {
        self.shells.retain(|shell| shell.id == 0 || shell.id != id);
    }

    /// 領域を分ける。元のタブは前の側に残り、後ろの側は空になる。
    pub fn split(&mut self, id: u32, path: &[bool], direction: Direction) {
        if let Some(node) = self.node(id, path) {
            let kept = std::mem::take(node);
            *node = Node::split(direction, 0.5, kept, Node::default());
        }
    }

    /// 区切りを消し、両側の全てのパネルを 1 つの領域のタブにする。
    pub fn merge(&mut self, id: u32, path: &[bool]) {
        if let Some(node) = self.node(id, path)
            && matches!(node, Node::Split { .. })
        {
            *node = Node::area(node.panels());
        }
    }

    pub fn set_ratio(&mut self, id: u32, path: &[bool], value: f32) {
        if let Some(Node::Split { ratio, .. }) = self.node(id, path) {
            *ratio = clamp_ratio(value);
        }
    }

    pub fn activate(&mut self, id: u32, path: &[bool], index: usize) {
        if let Some(Node::Area { tabs, active }) = self.node(id, path)
            && index < tabs.len()
        {
            *active = index;
        }
    }

    pub fn close(&mut self, panel: Panel) {
        for shell in &mut self.shells {
            shell.root.remove(panel);
        }
    }

    /// パネルを指定の領域へ移し、前面に出す。
    pub fn show(&mut self, id: u32, path: &[bool], panel: Panel) {
        if !matches!(self.node(id, path), Some(Node::Area { .. })) {
            return;
        }
        self.close(panel);
        if let Some(Node::Area { tabs, active }) = self.node(id, path) {
            *active = tabs.len();
            tabs.push(panel);
        }
    }

    pub fn contains(&self, panel: Panel) -> bool {
        self.shells
            .iter()
            .any(|shell| shell.root.find(panel).is_some())
    }

    fn find(&self, panel: Panel) -> Option<(u32, Path, usize)> {
        self.shells.iter().find_map(|shell| {
            let (path, index) = shell.root.find(panel)?;
            Some((shell.id, path, index))
        })
    }

    /// パネルを前面に出す。なければ `id` の空の領域、空きもなければ最初の領域に加える。
    pub fn reveal(&mut self, id: u32, panel: Panel) {
        if let Some((id, path, index)) = self.find(panel) {
            self.activate(id, &path, index);
            return;
        }
        let Some(shell) = self.shell(id) else {
            return;
        };
        let path = shell.root.empty_area().unwrap_or_else(|| {
            let (areas, _) = shell.root.arrange([0.0; 4]);
            areas
                .into_iter()
                .next()
                .map_or_else(Vec::new, |area| area.path)
        });
        self.show(id, &path, panel);
    }

    /// パネルを前面に出す。なければ `beside` の右に領域を作る。
    pub fn reveal_beside(&mut self, panel: Panel, beside: Panel) {
        if let Some((id, path, index)) = self.find(panel) {
            self.activate(id, &path, index);
            return;
        }
        let Some((id, path, _)) = self.find(beside) else {
            return;
        };
        if let Some(node) = self.node(id, &path) {
            let kept = std::mem::take(node);
            *node = Node::split(Direction::Row, 0.7, kept, Node::area(vec![panel]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, Bar, DIVIDER, Direction, Host, Layout, Node, Panel, Place};

    fn root(layout: &Layout) -> &Node {
        &layout.shell(0).unwrap().root
    }

    /// 左にタイムライン、右を上下に分けてプレビューと値の欄。
    fn three() -> Layout {
        let mut layout = Layout::default();
        layout.show(0, &[], Panel::Timeline);
        layout.split(0, &[], Direction::Row);
        layout.split(0, &[true], Direction::Column);
        layout.show(0, &[true, false], Panel::Preview);
        layout.show(0, &[true, true], Panel::Properties);
        layout
    }

    #[test]
    fn bars_default_to_their_own_place() {
        let at = |bar: Bar| bar.place(0);
        assert_eq!(
            at(Bar::Menu),
            Place {
                host: Host::Panel(Panel::Timeline),
                top: true
            }
        );
        assert_eq!(at(Bar::ProjectTabs).host, Host::Panel(Panel::Preview));
        assert!(!at(Bar::SceneTabs).top);
        assert_eq!(Bar::SceneTabs.choices()[0], "タイムラインの下");
    }

    #[test]
    fn starts_with_one_empty_area() {
        let layout = Layout::default();
        assert!(layout.shell(0).unwrap().is_empty());
        assert_eq!(layout.shells().len(), 1);
    }

    #[test]
    fn merge_stacks_every_panel_of_both_sides() {
        let mut layout = three();
        layout.merge(0, &[]);
        assert_eq!(
            *root(&layout),
            Node::Area {
                tabs: vec![Panel::Timeline, Panel::Preview, Panel::Properties],
                active: 0
            }
        );
    }

    #[test]
    fn a_panel_moves_instead_of_duplicating() {
        let mut layout = three();
        layout.show(0, &[false], Panel::Preview);
        let (areas, _) = root(&layout).arrange([0.0, 0.0, 100.0, 100.0]);
        let tabs: Vec<_> = areas.iter().map(|area| area.tabs.to_vec()).collect();
        assert_eq!(
            tabs,
            [
                vec![Panel::Timeline, Panel::Preview],
                vec![],
                vec![Panel::Properties]
            ]
        );
        assert_eq!(areas.first().and_then(Area::shown), Some(Panel::Preview));
    }

    #[test]
    fn areas_and_dividers_fill_the_rect() {
        let layout = three();
        let (areas, dividers) = root(&layout).arrange([0.0, 0.0, 205.0, 105.0]);
        let rects: Vec<_> = areas.iter().map(|area| area.rect).collect();
        assert_eq!(
            rects,
            [
                [0.0, 0.0, 100.0, 105.0],
                [105.0, 0.0, 100.0, 50.0],
                [105.0, 55.0, 100.0, 50.0]
            ]
        );
        assert_eq!(
            dividers.first().map(|divider| divider.rect),
            Some([100.0, 0.0, DIVIDER, 105.0])
        );
    }

    #[test]
    fn restores_what_it_saved_and_repairs_bad_values() {
        let mut layout = three();
        layout.add_shell();
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(Layout::parse(&json), layout);
        assert_eq!(Layout::parse("broken"), Layout::default());
        let repeated = json.replace("Properties", "Preview");
        let parsed = Layout::parse(&repeated);
        let (areas, _) = root(&parsed).arrange([0.0; 4]);
        assert_eq!(areas.last().map(|area| area.tabs.len()), Some(0));
    }

    #[test]
    fn only_extra_shells_close() {
        let mut layout = Layout::default();
        layout.add_shell();
        layout.remove_shell(0);
        layout.remove_shell(1);
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn reveal_beside_opens_a_new_area() {
        let mut layout = Layout::default();
        layout.reveal(0, Panel::Timeline);
        layout.reveal_beside(Panel::Properties, Panel::Timeline);
        let (areas, _) = root(&layout).arrange([0.0; 4]);
        let tabs: Vec<_> = areas.iter().map(|area| area.tabs.to_vec()).collect();
        assert_eq!(tabs, [vec![Panel::Timeline], vec![Panel::Properties]]);
    }
}

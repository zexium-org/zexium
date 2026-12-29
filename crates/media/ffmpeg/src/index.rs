pub struct FrameIndexEntry {
    pub pts: i64,
    pub dts: i64,
    pub is_key: bool,
}

pub struct FrameIndex {
    pub entries: Vec<FrameIndexEntry>,
    pub prev_keyframe: Vec<i64>,
    pub gop_end: Vec<i64>,
}

impl FrameIndex {
    pub fn len(&self) -> i64 {
        self.entries.len() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn pts_at(&self, index: i64) -> i64 {
        self.entries[index as usize].pts
    }

    pub fn is_key_at(&self, index: i64) -> bool {
        self.entries[index as usize].is_key
    }

    pub fn index_of_pts(&self, pts: i64) -> Option<i64> {
        if self.entries.is_empty() {
            return None;
        }
        if let Ok(i) = self.entries.binary_search_by_key(&pts, |e| e.pts) {
            return Some(i as i64);
        }

        let idx = self.entries.partition_point(|e| e.pts < pts);
        let mut best: Option<(usize, i64)> = None;
        for cand in [idx.checked_sub(1), Some(idx)] {
            let Some(i) = cand else { continue };
            if i >= self.entries.len() {
                continue;
            }
            let diff = (self.entries[i].pts - pts).abs();
            if best.is_none_or(|(_, d)| diff < d) {
                best = Some((i, diff));
            }
        }

        best.and_then(|(i, diff)| {
            let neighbor_gap = if i + 1 < self.entries.len() {
                (self.entries[i + 1].pts - self.entries[i].pts).abs()
            } else if i > 0 {
                (self.entries[i].pts - self.entries[i - 1].pts).abs()
            } else {
                i64::MAX
            };
            (diff.saturating_mul(2) <= neighbor_gap).then_some(i as i64)
        })
    }

    pub fn preceding_keyframe(&self, target: i64) -> i64 {
        self.prev_keyframe[target as usize]
    }

    pub fn gop_end_of(&self, target: i64) -> i64 {
        self.gop_end[self.preceding_keyframe(target) as usize]
    }

    pub fn index_from_seconds(&self, seconds: f64, time_base: (i32, i32)) -> i64 {
        if self.is_empty() {
            return 0;
        }
        let tb = time_base.0 as f64 / time_base.1.max(1) as f64;
        if tb <= 0.0 {
            return 0;
        }
        let target_pts = (seconds / tb).round() as i64;
        let idx = self.entries.partition_point(|e| e.pts < target_pts) as i64;
        if idx <= 0 {
            return 0;
        }
        if idx >= self.len() {
            return self.len() - 1;
        }
        let a = self.entries[(idx - 1) as usize].pts;
        let b = self.entries[idx as usize].pts;
        if (target_pts - a).abs() <= (b - target_pts).abs() {
            idx - 1
        } else {
            idx
        }
    }
}

impl FrameIndex {
    /// C++ 側（open_decoder）で構築したインデックスを取り込む。
    pub(crate) fn from_index_data(data: crate::bridge::ffi::IndexData) -> Self {
        Self {
            entries: data
                .entries
                .into_iter()
                .map(|e| FrameIndexEntry {
                    pts: e.pts,
                    dts: e.dts,
                    is_key: e.is_key,
                })
                .collect(),
            prev_keyframe: data.prev_keyframe,
            gop_end: data.gop_end,
        }
    }
}

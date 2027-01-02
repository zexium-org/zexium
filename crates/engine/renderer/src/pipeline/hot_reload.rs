use super::{ReloadEvent, RenderEngine, build_standard_pipelines};

impl<'d> RenderEngine<'d> {
    pub(super) fn drain_hot_reload_events(&mut self) {
        let Some(rx) = &self.hot_reload_rx else {
            return;
        };
        let events: Vec<ReloadEvent> = rx.try_iter().collect();
        for event in events {
            match event {
                ReloadEvent::Object(path) => self.apply_object_reload(&path),
                ReloadEvent::Effect(path) => self.apply_effect_reload(&path),
            }
        }
    }

    fn apply_object_reload(&mut self, path: &std::path::Path) {
        if let Err(err) = zexium_objects::loader::reload_one(path) {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] ホットリロード失敗（objects） %{arg0}: %{arg1}",
                    arg0 = format!("{}", path.display()),
                    arg1 = format!("{err}")
                )
            );
            return;
        }
        // 標準オブジェクトは内蔵shapeシェーダのため、頂点数表だけ更新する。
        match build_standard_pipelines(&self.device) {
            Ok(pipelines) => self.pipelines = pipelines,
            Err(error) => eprintln!("[Zexium] {error}"),
        }
    }

    fn apply_effect_reload(&mut self, path: &std::path::Path) {
        if let Err(err) = zexium_effects::loader::reload_one(path) {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] ホットリロード失敗（effects） %{arg0}: %{arg1}",
                    arg0 = format!("{}", path.display()),
                    arg1 = format!("{err}")
                )
            );
        }
        self.plugin_pipelines.clear();
        self.plugin_compute_pipelines.clear();
    }
}

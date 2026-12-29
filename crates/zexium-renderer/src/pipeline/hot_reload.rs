use super::*;

impl RenderEngine {
    pub(super) fn drain_hot_reload_events(&mut self) {
        let Some(rx) = &self.hot_reload_rx else {
            return;
        };
        let events: Vec<ReloadEvent> = rx.try_iter().collect();
        for event in events {
            match event {
                ReloadEvent::Object(path) => self.apply_object_reload(&path),
                ReloadEvent::Effect(path) => self.apply_effect_reload(&path),
                ReloadEvent::Script(path) => self.apply_script_reload(&path),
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
        self.pipelines = build_standard_pipelines(&self.device);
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
        // エフェクトパイプラインは保持しない（ephekta経路のみ）。
    }

    fn apply_script_reload(&mut self, _path: &std::path::Path) {
        let Some(sys) = &self.lua_system else {
            return;
        };
        if let Err(err) = sys.reload_dir(&self.scripts_dir) {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] ホットリロード失敗（scripts） %{arg0}: %{arg1}",
                    arg0 = format!("{}", self.scripts_dir.display()),
                    arg1 = format!("{err}")
                )
            );
            return;
        }
        let computes = sys.drain_computes();
        if !computes.is_empty() {
            eprintln!(
                "{}",
                t!(
                    "[Zexium] Lua compute %{arg0}件はWGSLのためngpuでは未実行（ABI v2でSlang化）",
                    arg0 = format!("{}", computes.len())
                )
            );
        }
        zexium_effects::loader::reload_lua(sys.drain_effects());
        eprintln!(
            "{}",
            t!(
                "[Zexium] scriptsホットリロード完了: %{arg0}",
                arg0 = format!("{}", self.scripts_dir.display())
            )
        );
    }
}

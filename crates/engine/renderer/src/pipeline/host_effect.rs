//! ephekta が実行するエフェクト。

use super::RenderEngine;
use ngpu::api::Texture;
use std::collections::HashMap;
use zexium_ephekta::{Compositor, Request};
use zexium_foundation::types::Value;

/// エフェクト1件を ephekta の指定へ写す。
pub(super) fn request(id: &str, params: &HashMap<String, Value>) -> Request {
    Request {
        id: id.to_owned(),
        values: zexium_ecs::systems::numeric_params(params),
        file: params.values().find_map(|value| match value {
            Value::FilePath(path) => Some(path.into()),
            _ => None,
        }),
    }
}

impl RenderEngine {
    /// ephekta実行器。初回に生成する。
    pub(super) fn compositor(&mut self) -> Result<&mut Compositor, String> {
        if self.compositor.is_none() {
            self.compositor = Some(Compositor::new(self.device.clone(), self.queue.clone())?);
        }
        self.compositor
            .as_mut()
            .ok_or_else(|| "ephekta未初期化".to_owned())
    }

    /// ephekta のエフェクト1件を `source` から `target` へ適用する。
    pub(super) fn run_host_effect(
        &mut self,
        id: &str,
        params: &HashMap<String, Value>,
        source: &Texture,
        target: &Texture,
    ) -> bool {
        let request = request(id, params);
        let result = self
            .compositor()
            .and_then(|compositor| compositor.apply(source, &[request], target));
        if let Err(err) = &result {
            eprintln!("{}", t!("[Zexium] ephekta実行失敗: %{arg0}", arg0 = err));
        }
        result.is_ok()
    }
}

//! 書き出し専用の場面と描画器。画面の編集と干渉しない。

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use contixion::gpu::{Device, Queue};
use zexium_ecs::EcsWorld;
use zexium_ecs::systems::get_active_objects_system;
use zexium_project::export::ExportHost;
use zexium_renderer::RenderEngine;

struct Session<'d> {
    world: EcsWorld,
    engine: RenderEngine<'d>,
}

pub struct Exporter<'d> {
    gpu: (Device<'d>, Queue<'d>),
    session: Mutex<Option<Session<'d>>>,
}

impl<'d> Exporter<'d> {
    pub(crate) const fn new(device: Device<'d>, queue: Queue<'d>) -> Self {
        Self {
            gpu: (device, queue),
            session: Mutex::new(None),
        }
    }
}

impl ExportHost for Exporter<'_> {
    fn activate_session(&self, dir: &Path) -> Result<(), String> {
        let world = zexium_session::load_world(dir)?;
        let format = world.get_project();
        let (device, queue) = self.gpu.clone();
        let mut engine = RenderEngine::new(device, queue, format.width, format.height)?;
        engine.wait_for_media = true;
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(Session { world, engine });
        Ok(())
    }

    fn project_format(&self) -> (u32, u32, u32) {
        self.session
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map_or((0, 0, 0), |session| {
                let format = session.world.get_project();
                (format.width, format.height, format.fps)
            })
    }

    fn render_frame_rgba8(&self, frame: i32, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let Session { world, engine } =
            session.as_mut().ok_or("書き出すプロジェクトがありません")?;
        world.set_current_frame(frame);
        if [engine.render_width, engine.render_height] != [width, height] {
            engine.resize_render_target(width, height)?;
        }
        let (active, captured) = get_active_objects_system(world);
        engine.render(world, &active, &captured, &world.get_project());
        let rgba = engine.read_frame_rgba8();
        drop(session);
        Ok(rgba)
    }
}

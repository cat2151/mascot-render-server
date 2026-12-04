use std::path::Path;

use super::MascotApp;
use eframe::egui::Rect;
use mascot_render_server::AlphaBounds;

impl MascotApp {
    pub(super) fn publish_pane_frame(
        &mut self,
        path: &Path,
        image_rect: Rect,
        image_size: [u32; 2],
        content_bounds: AlphaBounds,
        portrait_uv: [f32; 4],
        bend_offset_x: Option<f32>,
    ) {
        if let Some(feed) = &mut self.pane_feed {
            let view_rect = self.window_layout.pane_view_rect(
                image_rect,
                image_size,
                content_bounds,
                bend_offset_x,
            );
            // A failed hot reload leaves the previous skin on screen.
            let psd = if self.open_skin.path == self.config.png_path {
                self.config.psd_path_in_zip.as_path()
            } else {
                Path::new("")
            };
            feed.publish(path, psd, view_rect, image_rect, portrait_uv, bend_offset_x);
        }
    }

    pub(super) fn clear_pane_frame(&mut self) {
        if let Some(feed) = &mut self.pane_feed {
            feed.clear();
        }
    }
}

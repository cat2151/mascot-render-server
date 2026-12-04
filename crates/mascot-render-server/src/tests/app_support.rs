use std::path::PathBuf;

use mascot_render_core::MascotImageData;

use crate::app_support::cached_skin_from_image;

#[cfg(windows)]
#[test]
fn portrait_uv_starts_at_the_visible_top_and_fits_the_head_width() {
    use crate::app_support::{content_bounds, portrait_uv};

    let size = [10, 20];
    let mut alpha = [0; 200];
    for y in 8..11 {
        alpha[y * 10 + 3..y * 10 + 7].fill(1);
    }
    for y in 11..18 {
        alpha[y * 10 + 1..y * 10 + 9].fill(255);
    }
    let bounds = content_bounds(size, &alpha);
    assert_eq!(portrait_uv(size, &alpha, bounds), [0.3, 0.4, 0.7, 0.55]);
}

#[test]
fn cached_skin_from_image_accepts_taller_image_before_backend_texture_limit_is_known() {
    const HEIGHT: usize = 2049;

    let ctx = eframe::egui::Context::default();
    assert_eq!(ctx.input(|input| input.max_texture_side), 2048);

    let image = MascotImageData {
        path: PathBuf::from("cache/demo/tall.png"),
        width: 1,
        height: HEIGHT as u32,
        rgba: vec![255; HEIGHT * 4],
    };

    let skin = cached_skin_from_image(&ctx, &image);

    assert_eq!(skin.image_size, [1, HEIGHT as u32]);
}

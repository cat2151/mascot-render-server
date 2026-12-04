use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2};
#[cfg(not(test))]
use mascot_render_control::log_server_info;
use mascot_render_core::{
    load_or_build_skin_details, mascot_window_size, MascotConfig, MascotImageData,
    SkinContentBounds, SkinDetailsReport,
};
use mascot_render_server::{alpha_bounds_from_mask, AlphaBounds};

const CONTENT_BOUNDS_ALPHA_THRESHOLD: u8 = 1;

#[derive(Clone)]
pub(crate) struct CachedSkin {
    pub(crate) path: PathBuf,
    pub(crate) texture: TextureHandle,
    pub(crate) image_size: [u32; 2],
    pub(crate) alpha_mask: Arc<[u8]>,
    pub(crate) content_bounds: AlphaBounds,
    #[cfg(windows)]
    pub(crate) portrait_uv: [f32; 4],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CachedSkinBuildReport {
    pub(crate) elapsed_ms: u64,
    pub(crate) alpha_mask_ms: u64,
    pub(crate) content_bounds_ms: u64,
    pub(crate) texture_alloc_ms: u64,
    pub(crate) detail_cache_hit: bool,
    pub(crate) detail_cache_read_ms: u64,
    pub(crate) detail_cache_write_ms: u64,
}

pub(crate) fn window_title(config: &MascotConfig, config_path: &Path) -> String {
    if config.ensemble_mode.is_ensemble() {
        return format!(
            "Mascot Render Server: {:?} ensemble ({})",
            config.ensemble_mode,
            config_path
                .file_name()
                .unwrap_or(config_path.as_os_str())
                .to_string_lossy()
        );
    }
    format!(
        "Mascot Render Server: {} ({})",
        config.psd_path_in_zip.display(),
        config_path
            .file_name()
            .unwrap_or(config_path.as_os_str())
            .to_string_lossy()
    )
}

pub(crate) fn cached_skin_from_image(ctx: &egui::Context, image: &MascotImageData) -> CachedSkin {
    cached_skin_from_image_with_report(ctx, image).0
}

pub(crate) fn cached_skin_from_image_with_report(
    ctx: &egui::Context,
    image: &MascotImageData,
) -> (CachedSkin, CachedSkinBuildReport) {
    let started_at = Instant::now();
    let details_report;
    let (alpha_mask, content_bounds) = match load_or_build_skin_details(image) {
        Ok((details, report)) => {
            details_report = report;
            (
                details.alpha_mask,
                alpha_bounds_from_skin_bounds(details.content_bounds),
            )
        }
        Err(error) => {
            eprintln!(
                "failed to load cached skin details for {}; rebuilding without persistent cache: {error:#}",
                image.path.display()
            );
            let alpha_mask_started_at = Instant::now();
            let alpha_mask = alpha_mask(&image.rgba);
            let alpha_mask_ms = elapsed_ms_since(alpha_mask_started_at);
            let content_bounds_started_at = Instant::now();
            let content_bounds = content_bounds([image.width, image.height], alpha_mask.as_ref());
            let content_bounds_ms = elapsed_ms_since(content_bounds_started_at);
            details_report = SkinDetailsReport {
                alpha_mask_ms,
                content_bounds_ms,
                ..SkinDetailsReport::default()
            };
            (alpha_mask, content_bounds)
        }
    };
    let texture_started_at = Instant::now();
    let texture = load_texture(ctx, image);
    let texture_alloc_ms = elapsed_ms_since(texture_started_at);
    let skin = CachedSkin {
        path: image.path.clone(),
        texture,
        image_size: [image.width, image.height],
        #[cfg(windows)]
        portrait_uv: portrait_uv([image.width, image.height], &alpha_mask, content_bounds),
        alpha_mask,
        content_bounds,
    };
    let report = CachedSkinBuildReport {
        elapsed_ms: elapsed_ms_since(started_at),
        alpha_mask_ms: details_report.alpha_mask_ms,
        content_bounds_ms: details_report.content_bounds_ms,
        texture_alloc_ms,
        detail_cache_hit: details_report.cache_hit,
        detail_cache_read_ms: details_report.cache_read_ms,
        detail_cache_write_ms: details_report.cache_write_ms,
    };
    (skin, report)
}

pub(crate) fn size_vec(width: u32, height: u32, scale: Option<f32>) -> Vec2 {
    let [width, height] = mascot_window_size(width, height, scale);
    Vec2::new(width, height)
}

pub(crate) fn path_modified_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

fn load_texture(ctx: &egui::Context, image: &MascotImageData) -> TextureHandle {
    let color_image = ColorImage::from_rgba_unmultiplied(
        [image.width as usize, image.height as usize],
        &image.rgba,
    );
    let texture_name = format!("mascot-png:{}", image.path.display());
    log_if_image_exceeds_current_egui_texture_hint(ctx, image, &texture_name);

    let texture_manager = ctx.tex_manager();
    let texture_id =
        texture_manager
            .write()
            .alloc(texture_name, color_image.into(), TextureOptions::LINEAR);
    TextureHandle::new(texture_manager, texture_id)
}

fn log_if_image_exceeds_current_egui_texture_hint(
    ctx: &egui::Context,
    image: &MascotImageData,
    texture_name: &str,
) {
    let max_texture_side = ctx.input(|input| input.max_texture_side);
    if image.width as usize <= max_texture_side && image.height as usize <= max_texture_side {
        return;
    }

    #[cfg(not(test))]
    {
        log_server_info(format!(
            "trigger=skin_texture action=allocate_oversized_texture texture_name={} image_size={}x{} egui_current_max_texture_side={} note=egui may still hold the pre-first-frame default limit during startup; the renderer upload uses the backend limit",
            texture_name,
            image.width,
            image.height,
            max_texture_side
        ));
    }
    #[cfg(test)]
    let _ = texture_name;
}

pub(crate) fn alpha_mask(rgba: &[u8]) -> Arc<[u8]> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[3])
        .collect::<Vec<_>>()
        .into()
}

pub(crate) fn content_bounds(image_size: [u32; 2], alpha_mask: &[u8]) -> AlphaBounds {
    alpha_bounds_from_mask(image_size, alpha_mask, CONTENT_BOUNDS_ALPHA_THRESHOLD).unwrap_or_else(
        || {
            eprintln!(
                "mascot skin {:?} has no visible alpha region or an invalid alpha mask; keeping full image bounds",
                image_size
            );
            AlphaBounds::full(image_size)
        },
    )
}

pub(crate) fn alpha_bounds_from_skin_bounds(bounds: SkinContentBounds) -> AlphaBounds {
    AlphaBounds {
        min_x: bounds.min_x,
        min_y: bounds.min_y,
        max_x: bounds.max_x,
        max_y: bounds.max_y,
    }
}

#[cfg(windows)]
pub(crate) fn portrait_uv(size: [u32; 2], alpha_mask: &[u8], bounds: AlphaBounds) -> [f32; 4] {
    let [width, height] = size;
    let rows = (u64::from(bounds.height()) * 3).div_ceil(10) as u32;
    let start = bounds.min_y as usize * width as usize;
    let end = start + rows as usize * width as usize;
    let top = alpha_mask.get(start..end).and_then(|mask| {
        alpha_bounds_from_mask([width, rows], mask, CONTENT_BOUNDS_ALPHA_THRESHOLD)
    });
    let bounds = top.map_or(bounds, |top| AlphaBounds {
        min_y: top.min_y + bounds.min_y,
        max_y: top.max_y + bounds.min_y,
        ..top
    });
    [
        bounds.min_x as f32 / width as f32,
        bounds.min_y as f32 / height as f32,
        bounds.max_x as f32 / width as f32,
        bounds.max_y as f32 / height as f32,
    ]
}

fn elapsed_ms_since(started_at: Instant) -> u64 {
    u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

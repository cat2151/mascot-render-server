mod always_bend;
mod app_support;
mod cli;
mod ensemble;
mod eye_blink;
mod eye_blink_timing;
mod mascot_app;
mod mascot_scale;
mod mouth_flap;
mod mouth_flap_frames;
#[cfg(windows)]
mod pane_feed;
mod psd_file_name_catalog;
mod ui_font;

#[cfg(test)]
mascot_render_test_support::install_test_data_root!();
#[cfg(test)]
#[path = "tests/always_bend.rs"]
mod always_bend_tests;
#[cfg(test)]
#[path = "tests/app_support.rs"]
mod app_support_tests;
#[cfg(test)]
#[path = "tests/character_resolver.rs"]
mod character_resolver_tests;
#[cfg(test)]
#[path = "tests/cli.rs"]
mod cli_tests;
#[cfg(test)]
#[path = "tests/context_menu_shortcut.rs"]
mod context_menu_shortcut_tests;
#[cfg(test)]
#[path = "tests/control.rs"]
mod control_tests;
#[cfg(test)]
#[path = "tests/ensemble.rs"]
mod ensemble_tests;
#[cfg(test)]
#[path = "tests/mascot_app_logging.rs"]
mod mascot_app_logging_tests;
#[cfg(test)]
#[path = "tests/mascot_app_persistence.rs"]
mod mascot_app_persistence_tests;
#[cfg(test)]
#[path = "tests/mascot_app_reload.rs"]
mod mascot_app_reload_tests;
#[cfg(test)]
#[path = "tests/mascot_app_status.rs"]
mod mascot_app_status_tests;
#[cfg(test)]
#[path = "tests/mascot_scale.rs"]
mod mascot_scale_tests;
#[cfg(test)]
#[path = "tests/psd_file_name_catalog.rs"]
mod psd_file_name_catalog_tests;
#[cfg(test)]
#[path = "tests/runtime.rs"]
mod runtime_tests;
#[cfg(test)]
#[path = "tests/ui_font.rs"]
mod ui_font_tests;
#[cfg(test)]
#[path = "tests/window_history.rs"]
mod window_history_tests;
#[cfg(test)]
#[path = "tests/window_position_reset.rs"]
mod window_position_reset_tests;

use std::sync::mpsc;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use cli::{parse_cli, CliAction};
use eframe::egui;
use eframe::NativeOptions;
use ensemble::load_active_ensemble;
use mascot_app::{MascotApp, MascotAppStartup};
use mascot_render_control::{
    init_server_log, log_server_error, log_server_info, start_mascot_control_server_with_notify,
};
use mascot_render_core::{
    check_workspace_update, load_mascot_config, load_mascot_image, load_or_build_skin_details,
    mascot_runtime_state_path, run_workspace_update, Core, CoreConfig,
};
use mascot_render_protocol::{ServerStatusSnapshot, ServerStatusStore};
use mascot_render_server::window_history::{
    load_window_position, outer_position_for_anchor, window_history_path,
};
use mascot_render_server::{AlphaBounds, MascotWindowLayout};
use psd_file_name_catalog::PsdFileNameCatalog;

use app_support::{
    alpha_bounds_from_skin_bounds, alpha_mask, content_bounds, size_vec, window_title,
};

const BUILD_COMMIT_HASH: &str = env!("BUILD_COMMIT_HASH");

const SKIN_CACHE_CAPACITY: usize = 16;

fn main() -> Result<()> {
    let (config_path, show_window_with_repl) = match parse_cli(std::env::args_os())? {
        CliAction::Run {
            config_path,
            show_window_with_repl,
        } => (config_path, show_window_with_repl),
        CliAction::Update => {
            run_workspace_update()?;
            return Ok(());
        }
        CliAction::Check => {
            println!("{}", check_workspace_update(BUILD_COMMIT_HASH)?);
            return Ok(());
        }
        CliAction::PrintHelp(help) => {
            println!("{help}");
            return Ok(());
        }
    };
    let log_path = init_server_log()?;
    log_server_info(format!(
        "trigger=startup mascot-render-server を起動します: config_path={} log_path={}",
        config_path.display(),
        log_path.display()
    ));
    let config = load_mascot_config(&config_path)?;
    let core = Core::new(CoreConfig::default());
    let psd_file_name_catalog = PsdFileNameCatalog::load_startup_fixed(&core)?;
    let ensemble = load_active_ensemble(&core, config.ensemble_mode)?;
    let status_store = ServerStatusStore::new(ServerStatusSnapshot::starting(
        config_path.clone(),
        mascot_runtime_state_path(&config_path),
        config.png_path.clone(),
        config.zip_path.clone(),
        config.psd_path_in_zip.clone(),
    ));
    let image = load_mascot_image(&config.png_path)?;
    let initial_window_layout = if let Some(ensemble) = &ensemble {
        let scale = config.ensemble_scale.unwrap_or(1.0).max(0.01);
        let image_size = [
            ensemble.canvas_size[0].ceil().max(1.0) as u32,
            ensemble.canvas_size[1].ceil().max(1.0) as u32,
        ];
        let base_size = egui::Vec2::new(
            (ensemble.canvas_size[0] * scale).max(1.0),
            (ensemble.canvas_size[1] * scale).max(1.0),
        );
        MascotWindowLayout::new(
            base_size,
            image_size,
            AlphaBounds::full(image_size),
            config.bounce,
            config.squash_motion_bounds(),
            config.always_idle_sink,
        )
    } else {
        let base_size = size_vec(image.width, image.height, config.scale);
        let initial_content_bounds = match load_or_build_skin_details(&image) {
            Ok((details, _)) => alpha_bounds_from_skin_bounds(details.content_bounds),
            Err(error) => {
                log_server_error(format!(
                    "failed to load cached startup skin details for {}; rebuilding without persistent cache: {error:#}",
                    image.path.display()
                ));
                let initial_alpha_mask = alpha_mask(&image.rgba);
                content_bounds([image.width, image.height], initial_alpha_mask.as_ref())
            }
        };
        MascotWindowLayout::new(
            base_size,
            [image.width, image.height],
            initial_content_bounds,
            config.bounce,
            config.squash_motion_bounds(),
            config.always_idle_sink,
        )
    };
    let window_size = initial_window_layout.window_size();
    let history_path = window_history_path(&config);
    let saved_window_position = match load_window_position(&history_path) {
        Ok(position) => position,
        Err(error) => {
            log_server_error(format!(
                "failed to load mascot window history {}: {error:#}",
                history_path.display()
            ));
            None
        }
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(window_title(&config, &config_path))
        .with_inner_size(window_size)
        .with_active(false)
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_title_shown(false);
    if let Some(position) = saved_window_position {
        viewport = viewport.with_position(outer_position_for_anchor(
            position,
            initial_window_layout.anchor_offset(),
            egui::Vec2::ZERO,
        ));
    }
    let native_options = NativeOptions {
        viewport,
        centered: saved_window_position.is_none(),
        persist_window: false,
        ..Default::default()
    };

    let app_name = "mascot render server";
    eframe::run_native(
        app_name,
        native_options,
        Box::new(move |cc| {
            ui_font::configure_ui_fonts(&cc.egui_ctx, &config);
            let (control_tx, control_rx) = mpsc::channel();
            let catalog = psd_file_name_catalog.clone();
            let repaint_ctx = cc.egui_ctx.clone();
            let notify = Arc::new(move || repaint_ctx.request_repaint());
            let _control_server = start_mascot_control_server_with_notify(
                control_tx,
                status_store.clone(),
                move || Ok(catalog.snapshot()),
                Some(notify),
            )?;
            Ok(Box::new(MascotApp::new(
                cc,
                config_path.clone(),
                config,
                image,
                ensemble,
                MascotAppStartup {
                    control_rx,
                    saved_window_position,
                    status_store: status_store.clone(),
                    show_window_with_repl,
                },
            )))
        }),
    )
    .map_err(|error| anyhow!(error.to_string()))?;
    Ok(())
}

#[cfg(test)]
#[path = "tests/playback.rs"]
mod playback_tests;

#[cfg(test)]
#[path = "tests/mouth_flap_frames.rs"]
mod mouth_flap_frames_tests;

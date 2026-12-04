use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect};
use eframe::App;
use mascot_render_core::MotionTransform;
use mascot_render_server::{
    captures_logical_point, transformed_image_rect, TransparentHitTestUpdate,
};

use crate::always_bend;
use crate::eye_blink_timing::always_idle_sink_for_blink_median;
use crate::mouth_flap_frames::select_frame;

use super::{
    click_interaction_hit_test, keyboard_scale_steps, logging::ScaleChangeTrigger,
    mouth_flap_state::mouth_flap_skin_state, scroll_scale_steps, should_log_rendered_skin,
    should_refresh_auxiliary_skins_now, MascotApp,
};

impl App for MascotApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Err(error) = self.apply_control_commands(ctx) {
            self.record_and_log_status_error(format!("{error:#}"));
        }

        if let Err(error) = self.favorite_shuffle.update(
            &self.core,
            &self.config_path,
            &self.config,
            Instant::now(),
        ) {
            self.record_and_log_status_error(format!("{error:#}"));
        }

        let config_reloaded = match self.reload_config_if_needed(ctx) {
            Ok(config_reloaded) => config_reloaded,
            Err(error) => {
                self.record_and_log_status_error(format!("{error:#}"));
                false
            }
        };
        if should_refresh_auxiliary_skins_now(
            config_reloaded,
            self.has_pending_auxiliary_skin_refresh(),
        ) {
            if let Err(error) = self.refresh_pending_auxiliary_skins(ctx) {
                self.record_and_log_status_error(format!("{error:#}"));
            }
        }
        self.apply_pending_restored_anchor_position(ctx);
        self.update_window_visibility(ctx);
        let draws_window = self.window_visibility.draws_window();

        let playback = self.playback_snapshot(ctx);
        let now = Instant::now();
        let playback_transform =
            super::playback::transform(playback.as_ref(), now, self.config.musical_squash_bounce);
        if let Err(error) = self.sync_window_history(ctx, now) {
            self.record_and_log_status_error(format!("{error:#}"));
        }
        if draws_window && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if let Err(error) = self.reset_window_position_if_requested(ctx, now) {
            self.record_and_log_status_error(format!("{error:#}"));
        }
        let keyboard_steps = ctx.input(|input| {
            if !draws_window || !input.focused {
                return 0;
            }
            keyboard_scale_steps(
                input.modifiers,
                input.key_pressed(egui::Key::Plus) || input.key_pressed(egui::Key::Equals),
                input.key_pressed(egui::Key::Minus),
            )
        });
        if let Err(error) =
            self.apply_scale_steps(ctx, now, keyboard_steps, ScaleChangeTrigger::Keyboard)
        {
            self.record_and_log_status_error(format!("{error:#}"));
        }
        let blink_requested_closed = self.eye_blink.is_closed(now);
        if blink_requested_closed && self.closed_skin.is_none() && !self.closed_skin_unavailable {
            let config = self.config.clone();
            match self.load_closed_eye_skin_for_config(ctx, &config) {
                Ok(Some(closed_skin)) => {
                    self.closed_skin = Some(closed_skin);
                }
                Ok(None) => {
                    self.closed_skin_unavailable = true;
                }
                Err(error) => {
                    self.closed_skin_unavailable = true;
                    self.record_and_log_status_error(format!("{error:#}"));
                }
            }
        }
        let blink_closed = blink_requested_closed && self.closed_skin.is_some();
        let mouth_flap_open =
            mouth_flap_skin_state(self.mouth_flap_skins.is_some(), &mut self.motion, now);
        let mouth_flap_open = if self.mouth_flap_skins.is_some() && playback.is_some() {
            playback.as_ref().and_then(|p| p.mouth_open(now))
        } else {
            mouth_flap_open
        };
        let always_idle_sink = always_idle_sink_for_blink_median(
            self.config.always_idle_sink,
            self.eye_blink.current_median_ms(),
        );
        if self.ensemble_scene.is_some() {
            #[cfg(windows)]
            self.clear_pane_frame();
            // ensemble では単一の表示 PNG を表せないため、単体 skin 用の重複抑止状態を戻す。
            self.clear_last_logged_skin_path();
            self.transparent_hit_test
                .update(TransparentHitTestUpdate { now });

            if draws_window {
                let canvas_origin = self
                    .window_layout
                    .image_rect(self.base_size, MotionTransform::identity())
                    .min
                    .to_vec2();
                let scale = self.scale.max(0.01);
                let response = {
                    let ensemble_scene = self
                        .ensemble_scene
                        .as_mut()
                        .expect("ensemble_scene checked above");
                    egui::Area::new("ensemble-scene".into())
                        .fixed_pos(Pos2::ZERO)
                        .show(ctx, |ui| {
                            ui.set_min_size(self.window_layout.window_size());
                            let (response, painter) = ui.allocate_painter(
                                self.window_layout.window_size(),
                                egui::Sense::click_and_drag(),
                            );
                            let pointer_pos = response.interact_pointer_pos();
                            let mut handled_click = false;

                            for member in ensemble_scene.members.iter_mut() {
                                let blink_closed =
                                    member.closed_skin.is_some() && member.eye_blink.is_closed(now);
                                let always_idle_sink = always_idle_sink_for_blink_median(
                                    self.config.always_idle_sink,
                                    member.eye_blink.current_median_ms(),
                                );
                                let member_transform = member.motion.sample(
                                    now,
                                    self.config.bounce,
                                    self.config.squash_bounce,
                                    always_idle_sink,
                                );
                                let member_transform =
                                    playback_transform.unwrap_or(member_transform);
                                let member_origin = canvas_origin + member.origin.to_vec2() * scale;
                                let member_base_size = member.base_size * scale;
                                let image_rect =
                                    transformed_image_rect(member_base_size, member_transform)
                                        .translate(member_origin);
                                let phase_offset_ratio = member.phase_offset_ratio;
                                let active_skin =
                                    member.playback_skin(playback.as_ref(), blink_closed, now);

                                if let Some(bend_transform) =
                                    self.config.always_bend.enabled.then(|| {
                                        always_bend::sample_always_bend(
                                            now - self.always_bend_started_at,
                                            phase_offset_ratio,
                                            image_rect,
                                            self.config.always_bend,
                                        )
                                    })
                                {
                                    painter.add(egui::Shape::mesh(always_bend::mesh(
                                        active_skin.texture.id(),
                                        image_rect,
                                        bend_transform,
                                    )));
                                } else {
                                    painter.image(
                                        active_skin.texture.id(),
                                        image_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }

                                if !handled_click
                                    && response.clicked()
                                    && pointer_pos.is_some_and(|pos| {
                                        click_interaction_hit_test(image_rect, pos)
                                    })
                                {
                                    member.motion.trigger(now);
                                    handled_click = true;
                                }
                            }

                            if response.drag_started() || response.dragged() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }

                            response
                        })
                        .inner
                };
                response.context_menu(|ui| self.show_placement_context_menu(ui, ctx));

                if response.hovered() {
                    let (scroll_steps, raw_scroll_delta_y) = ctx.input(|input| {
                        (
                            scroll_scale_steps(input.raw_scroll_delta.y),
                            input.raw_scroll_delta.y,
                        )
                    });
                    if let Err(error) = self.apply_scale_steps(
                        ctx,
                        now,
                        scroll_steps,
                        ScaleChangeTrigger::MouseWheel { raw_scroll_delta_y },
                    ) {
                        self.record_and_log_status_error(format!("{error:#}"));
                    }
                }
            }
            if let Err(error) = self.persist_pending_scale_if_due(now) {
                self.record_and_log_status_error(format!("{error:#}"));
            }

            let ensemble_mouth_flap_open = self
                .ensemble_scene
                .as_mut()
                .and_then(|ensemble_scene| ensemble_scene.mouth_flap_is_open(now));
            self.refresh_status_snapshot(
                ctx,
                self.config.png_path.clone(),
                blink_closed,
                ensemble_mouth_flap_open,
            );
            let repaint_after = self
                .ensemble_scene
                .as_mut()
                .expect("ensemble_scene should still exist")
                .repaint_after(
                    now,
                    self.config.bounce,
                    self.config.squash_bounce,
                    self.config.always_idle_sink,
                )
                .unwrap_or_else(|| Duration::from_millis(250));
            let repaint_after = self
                .pending_scale_persist_remaining(now)
                .map(|remaining| repaint_after.min(remaining))
                .unwrap_or(repaint_after);
            let repaint_after = if self.config.always_bend.enabled {
                repaint_after.min(always_bend::repaint_after())
            } else {
                repaint_after
            };
            ctx.request_repaint_after(repaint_after);
            return;
        }
        let transform = self.motion.sample(
            now,
            self.config.bounce,
            self.config.squash_bounce,
            always_idle_sink,
        );
        let transform = playback_transform.unwrap_or(transform);
        let image_rect = self.window_layout.image_rect(self.base_size, transform);
        let active_skin = select_frame(
            &self.open_skin,
            self.closed_skin.as_ref(),
            self.mouth_flap_skins.as_ref(),
            mouth_flap_open,
            blink_closed,
        );
        let should_log_active_skin = should_log_rendered_skin(
            self.last_logged_skin_path.as_deref(),
            active_skin.path.as_path(),
        );
        let texture_id = active_skin.texture.id();
        #[cfg(windows)]
        let (active_content_bounds, portrait_uv) =
            (active_skin.content_bounds, active_skin.portrait_uv);
        let active_image_size = active_skin.image_size;
        let active_alpha_mask = Arc::clone(&active_skin.alpha_mask);
        let active_status_png_path = active_skin.path.clone();
        let active_skin_path = should_log_active_skin.then(|| active_skin.path.clone());
        if let Some(active_skin_path) = active_skin_path.as_deref() {
            self.log_rendered_skin_if_changed(active_skin_path);
        }
        let bend_transform = self.config.always_bend.enabled.then(|| {
            always_bend::sample_always_bend(
                now - self.always_bend_started_at,
                0.0,
                image_rect,
                self.config.always_bend,
            )
        });
        #[cfg(windows)]
        self.publish_pane_frame(
            &active_status_png_path,
            image_rect,
            active_image_size,
            active_content_bounds,
            portrait_uv,
            bend_transform.map(|transform| transform.offset_x),
        );
        self.transparent_hit_test
            .update(TransparentHitTestUpdate { now });
        let transparent_input_visual_remaining = self
            .transparent_hit_test
            .transparent_input_visual_remaining(now);

        if draws_window {
            let response = egui::Area::new("mascot-image".into())
                .fixed_pos(Pos2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_size(self.window_layout.window_size());
                    let (response, painter) = ui.allocate_painter(
                        self.window_layout.window_size(),
                        egui::Sense::click_and_drag(),
                    );

                    if transparent_input_visual_remaining.is_some() {
                        painter.rect_filled(response.rect, 0.0, Color32::from_rgb(0, 120, 255));
                    }

                    if let Some(bend_transform) = bend_transform {
                        painter.add(egui::Shape::mesh(always_bend::mesh(
                            texture_id,
                            image_rect,
                            bend_transform,
                        )));
                    } else {
                        painter.image(
                            texture_id,
                            image_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }

                    if response.clicked()
                        && response
                            .interact_pointer_pos()
                            .is_some_and(|pos| click_interaction_hit_test(image_rect, pos))
                    {
                        self.motion.trigger(now);
                    }

                    if response.is_pointer_button_down_on()
                        && response.interact_pointer_pos().is_some_and(|pos| {
                            !captures_logical_point(
                                active_image_size,
                                image_rect,
                                active_alpha_mask.as_ref(),
                                pos,
                                8,
                            )
                        })
                    {
                        self.transparent_hit_test
                            .flash_transparent_input_visual(now);
                    }

                    if response.drag_started() || response.dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }

                    response
                })
                .inner;
            response.context_menu(|ui| self.show_placement_context_menu(ui, ctx));

            if response.hovered() {
                let (scroll_steps, raw_scroll_delta_y) = ctx.input(|input| {
                    (
                        scroll_scale_steps(input.raw_scroll_delta.y),
                        input.raw_scroll_delta.y,
                    )
                });
                if let Err(error) = self.apply_scale_steps(
                    ctx,
                    now,
                    scroll_steps,
                    ScaleChangeTrigger::MouseWheel { raw_scroll_delta_y },
                ) {
                    self.record_and_log_status_error(format!("{error:#}"));
                }
            }
        }
        if let Err(error) = self.persist_pending_scale_if_due(now) {
            self.record_and_log_status_error(format!("{error:#}"));
        }

        self.refresh_status_snapshot(ctx, active_status_png_path, blink_closed, mouth_flap_open);
        let repaint_after = self
            .motion
            .repaint_after(
                now,
                self.config.bounce,
                self.config.squash_bounce,
                always_idle_sink,
            )
            .unwrap_or_else(|| {
                self.eye_blink
                    .repaint_after(now, Duration::from_millis(250))
            });
        let repaint_after = transparent_input_visual_remaining
            .map(|remaining| repaint_after.min(remaining))
            .unwrap_or(repaint_after);
        let repaint_after = self
            .pending_scale_persist_remaining(now)
            .map(|remaining| repaint_after.min(remaining))
            .unwrap_or(repaint_after);
        let repaint_after = if self.config.always_bend.enabled {
            repaint_after.min(always_bend::repaint_after())
        } else {
            repaint_after
        };
        ctx.request_repaint_after(repaint_after);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.record_lifecycle_stopping();
        if let Some(scale) = self.pending_persisted_scale {
            if let Err(error) = self.persist_pending_scale(scale) {
                self.record_and_log_status_error(format!("{error:#}"));
            }
        }
        if let Err(error) = self.window_history.flush() {
            self.record_and_log_status_error(format!("{error:#}"));
        }
    }
}

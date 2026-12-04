#[cfg(windows)]
use std::time::Duration;

use eframe::egui;

use super::MascotApp;

pub(super) struct WindowVisibility {
    show_with_repl: bool,
    requested_visible: bool,
    visible: bool,
    restore: bool,
}

impl WindowVisibility {
    pub(super) fn new(show_with_repl: bool) -> Self {
        Self {
            show_with_repl,
            requested_visible: true,
            visible: true,
            restore: false,
        }
    }

    pub(super) fn request_show(&mut self) {
        self.requested_visible = true;
        self.restore = true;
    }

    pub(super) fn request_hide(&mut self) {
        self.requested_visible = false;
        self.restore = false;
    }

    pub(super) fn draws_window(&self) -> bool {
        self.visible
    }

    fn update(&mut self, ctx: &egui::Context, repl_running: bool) {
        let visible = self.requested_visible && (!repl_running || self.show_with_repl);
        if visible && std::mem::take(&mut self.restore) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        }
        if visible != self.visible {
            self.visible = visible;
            // A hidden native window stops eframe updates on Windows. Leave its
            // transparent surface running so pose publication and polling continue.
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!visible));
        }
    }
}

impl MascotApp {
    pub(super) fn update_window_visibility(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        let repl_running = if !self.window_visibility.show_with_repl {
            ctx.request_repaint_after(Duration::from_millis(100));
            repl_running()
        } else {
            false
        };
        #[cfg(not(windows))]
        let repl_running = false;
        self.window_visibility.update(ctx, repl_running);
    }
}

#[cfg(windows)]
fn repl_running() -> bool {
    use mascot_render_protocol::REPL_RUNNING_EVENT_NAME;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{OpenEventW, SYNCHRONIZATION_SYNCHRONIZE};

    let name: Vec<_> = REPL_RUNNING_EVENT_NAME.encode_utf16().chain([0]).collect();
    // SAFETY: The name is NUL-terminated. A successful call returns an owned handle.
    let event = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    if event.is_null() {
        return false;
    }
    drop(unsafe { OwnedHandle::from_raw_handle(event) });
    true
}

#[cfg(test)]
#[path = "../tests/window_visibility.rs"]
mod tests;

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use anyhow::{Context, Result};
use eframe::egui::Rect;
use mascot_render_control::log_server_error;
use mascot_render_protocol::{
    now_unix_ms,
    pane_frame::{PaneFrame, LENGTH_SIZE, MAPPING_NAME, MAPPING_SIZE, MUTEX_NAME},
};
use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        Memory::{
            CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE,
            MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
        },
        Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
    },
};

pub(crate) struct Publisher {
    view: View,
    _mapping: OwnedHandle,
    mutex: OwnedHandle,
    failed: bool,
}

impl Publisher {
    pub(crate) fn start() -> Option<Self> {
        match Self::open(MAPPING_NAME, MUTEX_NAME) {
            Ok(publisher) => Some(publisher),
            Err(error) => {
                log_server_error(format!("open pane feed: {error:#}"));
                None
            }
        }
    }

    fn open(mapping_name: &str, mutex_name: &str) -> Result<Self> {
        let mutex_name = wide_name(mutex_name);
        let mapping_name = wide_name(mapping_name);
        // SAFETY: Both names are NUL-terminated and live through their calls.
        // A null security descriptor selects the process's default ACL.
        let (mutex, mapping) = unsafe {
            let mutex = CreateMutexW(ptr::null(), 0, mutex_name.as_ptr());
            if mutex.is_null() {
                return Err(io::Error::last_os_error()).context("create pane mutex");
            }
            let mutex = OwnedHandle::from_raw_handle(mutex);
            let mapping = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                ptr::null(),
                PAGE_READWRITE,
                0,
                MAPPING_SIZE as u32,
                mapping_name.as_ptr(),
            );
            if mapping.is_null() {
                return Err(io::Error::last_os_error()).context("create pane mapping");
            }
            (mutex, OwnedHandle::from_raw_handle(mapping))
        };
        // SAFETY: The handle is live and MapViewOfFile checks the requested size.
        let view =
            unsafe { MapViewOfFile(mapping.as_raw_handle(), FILE_MAP_WRITE, 0, 0, MAPPING_SIZE) };
        if view.Value.is_null() {
            return Err(io::Error::last_os_error()).context("map pane output");
        }
        Ok(Self {
            view: View(view),
            _mapping: mapping,
            mutex,
            failed: false,
        })
    }

    pub(crate) fn publish(
        &mut self,
        path: &Path,
        psd_path_in_zip: &Path,
        view_rect: Rect,
        rect: Rect,
        portrait_uv: [f32; 4],
        bend_offset_x: Option<f32>,
    ) {
        let result = encode_frame(
            path,
            psd_path_in_zip,
            view_rect,
            rect,
            portrait_uv,
            bend_offset_x,
        )
        .and_then(|payload| self.write(&payload));
        if result.is_err() {
            let _ = self.write(&[]);
        }
        self.report(result);
    }

    pub(crate) fn clear(&mut self) {
        let result = self.write(&[]);
        self.report(result);
    }

    fn report(&mut self, result: Result<()>) {
        let failed = result.is_err();
        if let Err(error) = result {
            if !self.failed {
                log_server_error(format!("publish pane frame: {error:#}"));
            }
        }
        self.failed = failed;
    }

    fn write(&self, payload: &[u8]) -> Result<()> {
        anyhow::ensure!(
            payload.len() <= MAPPING_SIZE - LENGTH_SIZE,
            "pane frame exceeds mapping capacity"
        );
        // SAFETY: The handle is live. An abandoned mutex is acquired by the
        // caller, which can repair the record by overwriting it.
        let _guard = match unsafe { WaitForSingleObject(self.mutex.as_raw_handle(), 0) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => MutexGuard(&self.mutex),
            WAIT_TIMEOUT => return Ok(()),
            _ => return Err(io::Error::last_os_error()).context("lock pane mapping"),
        };
        // SAFETY: The view is writable, covers the record, and the mutex
        // excludes readers and writers using this protocol. The source is local.
        unsafe {
            let base = self.view.0.Value.cast::<u8>();
            base.copy_from_nonoverlapping([0; LENGTH_SIZE].as_ptr(), LENGTH_SIZE);
            base.add(LENGTH_SIZE)
                .copy_from_nonoverlapping(payload.as_ptr(), payload.len());
            base.copy_from_nonoverlapping(
                (payload.len() as u32).to_le_bytes().as_ptr(),
                LENGTH_SIZE,
            );
        }
        Ok(())
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.clear();
    }
}

fn encode_frame(
    path: &Path,
    psd_path_in_zip: &Path,
    view_rect: Rect,
    rect: Rect,
    portrait_uv: [f32; 4],
    bend_offset_x: Option<f32>,
) -> Result<Vec<u8>> {
    let path = std::path::absolute(path).context("resolve pane PNG path")?;
    let frame = PaneFrame {
        writer_pid: std::process::id(),
        captured_at_unix_ms: now_unix_ms(),
        png_path: path
            .into_os_string()
            .into_string()
            .map_err(|_| anyhow::anyhow!("pane PNG path is not Unicode"))?,
        psd_path_in_zip: psd_path_in_zip.to_string_lossy().into_owned(),
        view_rect: [
            view_rect.left(),
            view_rect.top(),
            view_rect.right(),
            view_rect.bottom(),
        ],
        image_rect: [rect.left(), rect.top(), rect.right(), rect.bottom()],
        portrait_uv,
        bend_offset_x,
    };
    Ok(serde_json::to_vec(&frame)?)
}

fn wide_name(name: &str) -> Vec<u16> {
    name.encode_utf16().chain(std::iter::once(0)).collect()
}

struct View(MEMORY_MAPPED_VIEW_ADDRESS);

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: This owned view came from a successful MapViewOfFile call.
        unsafe { UnmapViewOfFile(self.0) };
    }
}

struct MutexGuard<'a>(&'a OwnedHandle);

impl Drop for MutexGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: The current thread acquired this mutex and the handle is live.
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

#[cfg(test)]
#[path = "tests/pane_feed.rs"]
mod tests;

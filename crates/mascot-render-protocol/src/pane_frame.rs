//! Windows shared memory for the desktop server's single-character render output.
//!
//! Open the existing mapping with FILE_MAP_READ and the existing mutex with
//! SYNCHRONIZE | MUTEX_MODIFY_STATE. Wait with timeout zero. On success copy
//! the payload, then release the mutex before decoding or loading images.
//! On timeout keep the last frame. On abandonment release the mutex and discard
//! the frame. On disconnect drop both handles and reopen when the server returns.
//!
//! The first four bytes hold a little-endian u32 payload length. Zero means
//! no single-character frame. Reject lengths larger than the mapping capacity
//! minus four. The payload is UTF-8 JSON. Check that the writer process is
//! still alive: Windows can keep the mapping alive after a writer crash.

use serde::{Deserialize, Serialize};

pub const MAPPING_NAME: &str = r"Local\mascot-render-pane-v1";
pub const MUTEX_NAME: &str = r"Local\mascot-render-pane-v1-mutex";
pub const MAPPING_SIZE: usize = 64 * 1024;
pub const LENGTH_SIZE: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaneFrame {
    pub writer_pid: u32,
    pub captured_at_unix_ms: u64,
    /// Absolute PNG path to the selected pose, including mouth and eye variants.
    pub png_path: String,
    /// PSD path within the source archive for this pose.
    pub psd_path_in_zip: String,
    /// Left, top, right, bottom of the viewport to fit in the pane, in server logical points.
    pub view_rect: [f32; 4],
    /// Left, top, right, bottom of the transformed image in the same coordinates.
    pub image_rect: [f32; 4],
    /// Tight UV bounds of the upper 30% of the visible character.
    pub portrait_uv: [f32; 4],
    /// Horizontal bend displacement in logical points. When present, at
    /// image UV (u, v) add this displacement times (1-v)^2 times 4*u*(1-u).
    pub bend_offset_x: Option<f32>,
}

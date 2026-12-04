mod command;
pub mod pane_frame;

/// Windows event held by REPL Plugin Player throughout its GUI session. Only
/// existence matters; readers must close their handles immediately.
pub const REPL_RUNNING_EVENT_NAME: &str = r"Local\mascot-render-repl-running-v1";
mod playback;
pub use playback::{PlaybackRequest, PlaybackSnapshot, DEFAULT_MOUTH_FLAP_FPS, PLAYBACK_LEASE};
mod status;
mod store;

#[cfg(test)]
mascot_render_test_support::install_test_data_root!();

#[cfg(test)]
mod tests;

pub use command::{
    validate_motion_timeline_request, validate_preview_target_request,
    validate_vpt_ensemble_request, ChangeCharacterRequest, MotionTimelineKind,
    MotionTimelineRequest, MotionTimelineStep, PreviewTargetRequest, VptEnsembleRequest,
};
pub use status::{
    now_unix_ms, PlacementAnchorKind, PlacementAnchorPlan, PlacementAnchorPlanTarget,
    PlacementAnchorPolicy, PlacementAnchorPositions, PlacementMode, PlacementTargetScope,
    ScreenRectPx, ServerCommandKind, ServerCommandStage, ServerCommandStatus, ServerEnsembleMode,
    ServerLifecyclePhase, ServerMotionStatus, ServerPlacementStatus, ServerStatusSnapshot,
    ServerWindowStatus, ServerWorkStatus, SharedVisualSizePolicy, VisualSizePx,
};
pub use store::ServerStatusStore;

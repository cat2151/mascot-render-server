use super::*;
use egui::ViewportCommand::{Minimized, MousePassthrough, SetTheme};

fn commands(state: &mut WindowVisibility, repl_running: bool) -> Vec<egui::ViewportCommand> {
    let ctx = egui::Context::default();
    ctx.run_pass(egui::RawInput::default(), |ctx| {
        state.update(ctx, repl_running)
    })
    .viewport_output
    .remove(&egui::ViewportId::ROOT)
    .unwrap()
    .commands
    .into_iter()
    // egui は新しい Context の最初の pass で SetTheme を自分で出す。
    .filter(|command| !matches!(command, SetTheme(_)))
    .collect()
}

#[test]
fn server_suppresses_drawing_until_repl_exits() {
    let mut state = WindowVisibility::new(false);
    assert!(commands(&mut state, false).is_empty());
    assert!(state.draws_window());
    assert_eq!(commands(&mut state, true), [MousePassthrough(true)]);
    assert!(!state.draws_window());
    assert!(commands(&mut state, true).is_empty());
    assert_eq!(commands(&mut state, false), [MousePassthrough(false)]);
    assert!(state.draws_window());
}

#[test]
fn manual_hide_and_show_respect_repl_presence() {
    let mut state = WindowVisibility::new(false);
    state.request_hide();
    assert_eq!(commands(&mut state, false), [MousePassthrough(true)]);
    assert!(commands(&mut state, true).is_empty());
    assert!(commands(&mut state, false).is_empty());
    state.request_show();
    assert!(commands(&mut state, true).is_empty());
    assert_eq!(
        commands(&mut state, false),
        [Minimized(false), MousePassthrough(false)]
    );
}

#[test]
fn opt_out_keeps_the_window_drawn_while_repl_runs() {
    let mut state = WindowVisibility::new(true);
    assert!(commands(&mut state, true).is_empty());
    assert!(state.draws_window());
}

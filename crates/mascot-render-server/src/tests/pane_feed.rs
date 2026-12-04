use super::*;
use eframe::egui::pos2;
use std::process::Command;
use std::sync::mpsc;
use windows_sys::Win32::System::{
    Memory::{OpenFileMappingW, FILE_MAP_READ},
    Threading::{OpenMutexW, MUTEX_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE},
};

const CHILD_TEST: &str = "pane_feed::tests::read_from_child_process";
const READER_MAPPING: &str = "MASCOT_TEST_PANE_MAPPING";
const READER_PHASE: &str = "MASCOT_TEST_PANE_PHASE";

#[test]
fn publishes_pose_and_geometry_to_a_read_only_process() {
    let name = format!(r"Local\mascot-pane-test-{}", std::process::id());
    let mutex = format!("{name}-mutex");
    let mut publisher = Publisher::open(&name, &mutex).unwrap();
    let first_rect = Rect::from_min_max(pos2(4.0, 8.0), pos2(44.0, 75.0));
    let view_rect = Rect::from_min_max(pos2(10.0, 12.0), pos2(40.0, 72.0));
    publisher.publish(
        Path::new("ずんだもん-open.png"),
        Path::new("ずんだもん.psd"),
        view_rect,
        first_rect,
        [0.2, 0.1, 0.8, 0.4],
        None,
    );
    run_reader(&name, "open");

    let squash_rect = Rect::from_min_max(pos2(2.0, 18.0), pos2(46.0, 75.0));
    let mutex_copy = publisher.mutex.try_clone().unwrap();
    let (locked_tx, locked_rx) = mpsc::channel();
    let (unlock_tx, unlock_rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        // SAFETY: This thread owns a live duplicate of the named mutex handle.
        assert_eq!(
            unsafe { WaitForSingleObject(mutex_copy.as_raw_handle(), 0) },
            WAIT_OBJECT_0
        );
        let _guard = MutexGuard(&mutex_copy);
        locked_tx.send(()).unwrap();
        unlock_rx.recv().unwrap();
    });
    locked_rx.recv().unwrap();
    publisher.clear();
    unlock_tx.send(()).unwrap();
    reader.join().unwrap();
    run_reader(&name, "open");

    publisher.publish(
        Path::new("ずんだもん-closed-blink.png"),
        Path::new("ずんだもん.psd"),
        view_rect,
        squash_rect,
        [0.2, 0.15, 0.8, 0.4],
        Some(1.25),
    );
    run_reader(&name, "closed-blink");

    publisher.clear();
    run_reader(&name, "empty");
}

fn run_reader(name: &str, phase: &str) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", CHILD_TEST])
        .env(READER_MAPPING, name)
        .env(READER_PHASE, phase)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn read_from_child_process() {
    let Ok(name) = std::env::var(READER_MAPPING) else {
        return;
    };
    let phase = std::env::var(READER_PHASE).unwrap();
    let mutex_name = wide_name(&format!("{name}-mutex"));
    let mapping_name = wide_name(&name);
    // SAFETY: Both names are terminated and the returned handles are checked
    // before taking ownership or mapping a read-only view.
    let bytes = unsafe {
        let mutex = OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
            0,
            mutex_name.as_ptr(),
        );
        assert!(!mutex.is_null(), "{}", io::Error::last_os_error());
        let mutex = OwnedHandle::from_raw_handle(mutex);
        let mapping = OpenFileMappingW(FILE_MAP_READ, 0, mapping_name.as_ptr());
        assert!(!mapping.is_null(), "{}", io::Error::last_os_error());
        let mapping = OwnedHandle::from_raw_handle(mapping);
        let view = MapViewOfFile(mapping.as_raw_handle(), FILE_MAP_READ, 0, 0, MAPPING_SIZE);
        assert!(!view.Value.is_null(), "{}", io::Error::last_os_error());
        let view = View(view);
        assert_eq!(WaitForSingleObject(mutex.as_raw_handle(), 0), WAIT_OBJECT_0);
        let _guard = MutexGuard(&mutex);
        let region = std::slice::from_raw_parts(view.0.Value.cast::<u8>(), MAPPING_SIZE);
        let len = u32::from_le_bytes(region[..LENGTH_SIZE].try_into().unwrap()) as usize;
        assert!(len <= MAPPING_SIZE - LENGTH_SIZE);
        region[LENGTH_SIZE..LENGTH_SIZE + len].to_vec()
    };

    if phase == "empty" {
        assert!(bytes.is_empty());
        return;
    }
    let frame: PaneFrame = serde_json::from_slice(&bytes).unwrap();
    assert_ne!(frame.writer_pid, std::process::id());
    assert!(frame.captured_at_unix_ms > 0);
    assert_eq!(frame.view_rect, [10.0, 12.0, 40.0, 72.0]);
    let path = Path::new(&frame.png_path);
    assert_eq!(frame.psd_path_in_zip, "ずんだもん.psd");
    assert!(path.is_absolute());
    assert_eq!(
        path.file_name().unwrap().to_str().unwrap(),
        format!("ずんだもん-{phase}.png")
    );
    if phase == "open" {
        assert_eq!(frame.portrait_uv, [0.2, 0.1, 0.8, 0.4]);
        assert_eq!(frame.image_rect, [4.0, 8.0, 44.0, 75.0]);
        assert_eq!(frame.bend_offset_x, None);
    } else {
        assert_eq!(frame.portrait_uv, [0.2, 0.15, 0.8, 0.4]);
        assert_eq!(frame.image_rect, [2.0, 18.0, 46.0, 75.0]);
        assert_eq!(frame.bend_offset_x, Some(1.25));
    }
}

# mascot-render-server

A desktop mascot (lightweight version). Written in Rust.

## Features
- Easy installation. Just place the zip file.
- Effortless editing. Intuitively change outfits and poses using a TUI.
- Playful reactions. Click on the head to...
- Speaks: [voicevox-playground-tui](https://github.com/cat2151/voicevox-playground-tui/blob/main/README.ja.md)
- Gather everyone: Have fun by lining up the stand-up images of members registered in your favorites via TUI. You can even line up everyone. Lightweight version.
- This is a lightweight version. Features are minimal, so a playful spirit is required.

## Download

[Download Windows version](https://github.com/cat2151/mascot-render-server/releases/download/v0.1.0/mascot-render-server-0.1.0-windows-x64.zip)

Extract the zip, keep the three executables in the same folder, and run `psd-viewer-tui.exe`.

## Install

For Rust users. Rust is required.

```
cargo install --force --git https://github.com/cat2151/mascot-render-server mascot-render-server psd-viewer-tui mascot-render-status-tui
```

## Setup

Place the following three zip files in `C:/Users/<YOUR NAME>/AppData/Local/mascot-render-server/assets/zip/`.

Created by Sakamoto Ahiru:
- `ずんだもん立ち絵素材2.3.zip` (Zundamon Stand-up Image Assets 2.3.zip)
- `ずんだもん立ち絵素材V3.2.zip` (Zundamon Stand-up Image Assets V3.2.zip)
- `ずんだもん立ち絵素材改1.1.1.zip` (Zundamon Stand-up Image Assets Kai 1.1.1.zip)

## Running

```
psd-viewer-tui
```

- The following will be executed automatically:
    - Extraction of zip files
    - Analysis of PSD files contained in the zip
    - Analysis of layers contained within the PSDs
    - Display of the desktop mascot
        - Displayed using the default layers

- Changing the outfit or pose layers will update the appearance.
- If you register favorites in the TUI, the server will reference the cache and shuffle through different favorites every minute.

- When `Ctrl+, → b` in the cat-smf-editor settings / "Zundamon Performance Synchronization" in the palette is turned ON, the displayed Zundamon plays a performance-specific scaling/bouncing animation (`musical_squash_bounce` setting; default: 500ms, vertical movement 3px, 1 cycle, damping 2, horizontal 0.1, vertical 0.05) based on regular click reactions for each quarter note of the performance, starting from the beginning, and switches the mouth image at a default rate of 4 fps during the target singing note segment. The duration of the scaling remains unchanged, cutting off the in-progress movement on the next beat and restarting (every 500ms at 120 BPM). It follows tempo changes, mid-stream playback, and loops. Mouth images use the existing delayed generation, and editor performances proceed even during preparation. Enabling/disabling synchronization is saved by the editor and restored upon restart. Stopping, turning OFF, closing the editor, or connection loss clears the server's performance state and does not re-save appearance, placement, or server settings. Beat synchronization for SMPTE division is not supported.

- For detailed features, please refer to the in-app help.

## Configuration
- mascot-render-server.toml
    - always_idle_sink
        - The initial value is `true`.
        - When set to true, continuously plays a small IdleSink breathing-like motion for UX verification.
    - always_bend
        - The initial value is `true`.
        - When set to true, continuously plays left/right bends for UX verification.
    - bend
        - You can specify the bend width as a ratio to the mascot image width using `amplitude_ratio`. The default is `0.0075`.
    - musical_squash_bounce
        - Scaling specifically for performance synchronization. This is independent of `squash_bounce` (used during normal clicks).
        - You can directly edit `duration_ms` (movement duration), `amplitude_px` (vertical movement amount), `cycles` (number of cycles), `damping`, `squash_amount` (horizontal spread amount), and `stretch_amount` (vertical squash amount). `algorithm` currently supports only one type: `squash_stretch`.
        - Automatically reloads when the TOML is saved. Since it plays from the beginning of every beat, if `duration_ms` is longer than the beat interval, it will be cut off midway.
    - idle_sink
        - IdleSink breathing settings exclusive to always_idle_sink.
        - By default, it sinks and lifts more gently than regular squash_bounce, and the tempo changes gradually in accordance with the fluctuation of the median blink interval.
        - You can adjust the poses for the exhalation and inhalation sides independently using `sink_amount` and `lift_amount`.

## Architecture
- Modular
    - Emphasizing reusability, implemented by splitting into small crates separated by responsibility.
- Server
    - `POST /playback` on localhost maintains the latest performance position, beat tempo, and singing enabled state, clearing it with a 750ms update timeout. The mouth opening/closing cycle is not reset by continuous state updates. This is a temporary state separate from the existing one-off `/timeline`, and the storage format remains unchanged.
    - Strictly acts as a `visual-render-server`. Responsibilities such as orchestrating dialogue and motions are intended to be handled by a separate higher-tier application.
- Sixel
    - Used as a fallback in case the desktop mascot fails to work; displays a preview of the mascot in the terminal.
- PSDTool
    - Supports the extended formats of [PSDTool](https://oov.github.io/psdtool/manual.html), such as "radio button conversion" and "forced display conversion," to achieve a comfortable editing experience.
- Format
    - Management formats such as ghost or shell have not been implemented.
        - Currently, testing is only done with Zundamon stand-up image assets created by Sakamoto Ahiru.
            - It is possible that it can be used generically by rewriting the toml file, but this is unverified.

## About `vendor/`

- `vendor/rawpsd` is an AI-assisted vendored copy patched to fix bugs in the [rawpsd](https://github.com/wareya/rawpsd-rs) library.
- This was fixed using Codex CLI because it was panicking when trying to read PSDs handled by mascot-render-server.
- Refactored for CI purposes. [PR 17](https://github.com/cat2151/mascot-render-server/pull/17#pullrequestreview-3988754980)

## Prerequisites
- This is an application for personal use, so it is not designed for others to use. If you want similar features, we recommend cloning or building your own.
- Breaking changes occur frequently. Even if someone were to build a related feature, it might stop working by the very next day.

## Goals of this App
- PoC: Demonstrate (and have demonstrated) that an application helpful for personal use can be built using Codex CLI (Codex Plus 30-day free trial).
- PSD: Easily handling PSDs in Rust.
- Desktop Mascot: Easily implementing a desktop mascot in Rust.
- Blinking and lip-syncing.
- Server: Easily controlling the desktop mascot from other apps via an HTTP REST API.

## Non-Goals (Out of Scope)
- Establishing a new high-performance, general-purpose desktop mascot common standard, developing a governance structure for it, and continuous operation.
- Support: Responding to requests and proposals.
// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A check of the window fails when a thread of the program panics (issue #1361).
//!
//! A panic ends only its own thread, so without this a check goes on and passes. The panics
//! that a check brings about itself are listed by name in [`is_known`].
//!
//! This sees the process that runs the check, not the content processes of `--multiprocess`.

use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static DRAWING_ENDED_ON_PURPOSE: AtomicBool = AtomicBool::new(false);

static CARD_LOST: AtomicBool = AtomicBool::new(false);

static UNEXPECTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Notes every panic from here on that [`is_known`] does not list. The panic is printed as
/// before.
pub fn watch() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        print(info);
        let thread = std::thread::current();
        let thread = thread.name().unwrap_or("<unnamed>");
        let file = info.location().map_or("", |location| location.file());
        let ended = DRAWING_ENDED_ON_PURPOSE.load(Ordering::SeqCst);
        let card = CARD_LOST.load(Ordering::SeqCst);
        if !is_known(thread, file, ended, card) &&
            let Ok(mut unexpected) = UNEXPECTED.lock()
        {
            unexpected.push(format!("thread '{thread}' in {file}"));
        }
    }));
}

/// Said by the step of a check that ends WebRender's scene builder (issue #968), before it
/// does.
pub fn drawing_ends_on_purpose() {
    DRAWING_ENDED_ON_PURPOSE.store(true, Ordering::SeqCst);
}

/// Said by a run that takes the graphics card away (`--lose-card`, issue #1221), before it
/// does.
pub fn card_is_lost_on_purpose() {
    CARD_LOST.store(true, Ordering::SeqCst);
}

/// The known panics. Each is expected only where its cause was brought about on purpose.
///
/// After the step that ends drawing:
///
/// - `WRSceneBuilder#…` in `scene_builder_thread.rs`: the step sends WebRender a transaction
///   for a document that it never had.
/// - Any thread in `render_api.rs`: a call into WebRender that finds the thread gone, before
///   the painter has heard of it (`components/paint/drawing.rs` catches it).
///
/// In a run that takes the graphics card away:
///
/// - `main` in `wgpu_core.rs`: `wgpu` panics on the lost device where it cannot return an
///   error (`third_party/iced_wgpu` catches it).
fn is_known(
    thread: &str,
    file: &str,
    drawing_ended_on_purpose: bool,
    card_lost_on_purpose: bool,
) -> bool {
    let drawing = drawing_ended_on_purpose &&
        ((thread.starts_with("WRSceneBuilder#") && file.ends_with("scene_builder_thread.rs")) ||
            file.ends_with("render_api.rs"));
    let card = card_lost_on_purpose && thread == "main" && file.ends_with("wgpu_core.rs");
    drawing || card
}

/// The exit code of a run that would end with `code`: a failure if a thread panicked.
pub fn verdict(code: ExitCode) -> ExitCode {
    let Ok(unexpected) = UNEXPECTED.lock() else {
        return ExitCode::FAILURE;
    };
    if unexpected.is_empty() {
        return code;
    }
    for panic in unexpected.iter() {
        eprintln!("preck-shell: the check failed: a panic of {panic}");
    }
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = "webrender/src/scene_builder_thread.rs";
    const WGPU: &str = "wgpu-27.0.1/src/backend/wgpu_core.rs";

    #[test]
    fn the_panics_of_drawing_are_known_only_after_it_was_ended_on_purpose() {
        let render_api = "webrender/src/render_api.rs";
        assert!(is_known("WRSceneBuilder#0", SCENE, true, false));
        assert!(is_known("main", render_api, true, false));
        for card in [false, true] {
            assert!(!is_known("WRSceneBuilder#0", SCENE, false, card));
            assert!(!is_known("main", render_api, false, card));
        }
    }

    #[test]
    fn the_panic_of_wgpu_is_known_only_where_the_card_is_taken_away() {
        assert!(is_known("main", WGPU, false, true));
        assert!(!is_known("main", WGPU, false, false));
        assert!(!is_known("main", WGPU, true, false));
    }

    #[test]
    fn other_panics_are_not_known() {
        assert!(!is_known("WRRenderBackend#0", SCENE, true, true));
        assert!(!is_known(
            "WRSceneBuilder#0",
            "webrender/src/scene.rs",
            true,
            true
        ));
        assert!(!is_known("Constellation", "constellation.rs", true, true));
        assert!(!is_known("WRRenderBackend#0", WGPU, true, true));
        assert!(!is_known("main", "preck/shell/src/app.rs", true, true));
    }
}

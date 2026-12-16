// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The join between the window that Iced made and the accessibility interface of the system.
//!
//! On Windows this is AccessKit's adapter for UI Automation, attached to the window from
//! outside: Iced is not changed and does not know. The adapter takes over the window's message
//! handler for the one message that asks "what is in this window?" (`WM_GETOBJECT`), and
//! passes everything else on.
//!
//! On other systems there is no adapter here. The tree is still built, and `--dump-tree`
//! prints it.

use accesskit::{ActionRequest, TreeUpdate};
use iced::window::Window;

/// What comes from the system's side.
#[derive(Clone, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum FromPlatform {
    /// An assistive tool asked for the tree for the first time.
    Activated,
    /// An assistive tool asked for something to be done: press this, focus that, set a value.
    Action(ActionRequest),
}

/// What became of a set of tree updates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Published {
    /// There is no adapter on this thread (or on this system).
    NoAdapter,
    /// The adapter has them ready, but no assistive tool has asked yet.
    Waiting,
    /// The adapter took them and told the system what changed.
    Sent,
}

/// Attaches the adapter to the window. Call it on the thread that owns the window, before
/// the window is shown for the first time: AccessKit's adapter requires both.
pub fn install(
    window: &dyn Window,
    notify: impl Fn(FromPlatform) + Clone + Send + 'static,
) -> Result<&'static str, String> {
    platform::install(window, notify)
}

/// Gives the adapter the latest trees, in the order of `tree::build`. Call it on the thread
/// that owns the window.
pub fn publish(updates: Vec<TreeUpdate>) -> Published {
    platform::publish(updates)
}

#[cfg(windows)]
mod platform {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;

    use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
    use accesskit_windows::{HWND, SubclassingAdapter};
    use iced::window::Window;
    use iced::window::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use super::{FromPlatform, Published};

    thread_local! {
        static ADAPTER: RefCell<Option<SubclassingAdapter>> = const { RefCell::new(None) };
        /// The latest trees, for the moment an assistive tool first asks.
        static LATEST: RefCell<Option<Vec<TreeUpdate>>> = const { RefCell::new(None) };
        /// Whether the adapter has been given the window's own tree.
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }

    struct Activation<F>(F);

    impl<F: Fn(FromPlatform)> ActivationHandler for Activation<F> {
        fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
            // Only the window's own tree can be handed over here. The trees of the page are
            // sent right after, when the window hears `Activated` and publishes again; until
            // then their place in the window's tree is empty.
            let first = LATEST.with_borrow(|latest| {
                latest
                    .as_ref()
                    .and_then(|updates| updates.first().cloned())
            });
            STARTED.set(first.is_some());
            (self.0)(FromPlatform::Activated);
            first
        }
    }

    struct Actions<F>(F);

    impl<F: Fn(FromPlatform)> ActionHandler for Actions<F> {
        fn do_action(&mut self, request: ActionRequest) {
            (self.0)(FromPlatform::Action(request));
        }
    }

    pub fn install(
        window: &dyn Window,
        notify: impl Fn(FromPlatform) + Clone + Send + 'static,
    ) -> Result<&'static str, String> {
        let handle = window
            .window_handle()
            .map_err(|error| format!("the window has no handle: {error}"))?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("the window is not a Win32 window".to_owned());
        };
        let hwnd = HWND(handle.hwnd.get() as *mut c_void);
        // Panics if the window is already visible, which is why the probe opens it hidden.
        let adapter = SubclassingAdapter::new(hwnd, Activation(notify.clone()), Actions(notify));
        ADAPTER.with_borrow_mut(|slot| *slot = Some(adapter));
        Ok("AccessKit's adapter for UI Automation is attached to the window")
    }

    pub fn publish(updates: Vec<TreeUpdate>) -> Published {
        LATEST.with_borrow_mut(|latest| *latest = Some(updates.clone()));
        if ADAPTER.with_borrow(|slot| slot.is_none()) {
            return Published::NoAdapter;
        }

        let mut sent = false;
        for (index, update) in updates.into_iter().enumerate() {
            // The trees of the page may only follow the window's tree, which holds the node
            // they hang from.
            if index > 0 && !STARTED.get() {
                break;
            }
            let mut used = false;
            let events = ADAPTER.with_borrow_mut(|slot| {
                slot.as_mut().and_then(|adapter| {
                    adapter.update_if_active(|| {
                        used = true;
                        update
                    })
                })
            });
            if used && index == 0 {
                STARTED.set(true);
            }
            sent |= used;
            // Outside the borrow: telling the system can make it ask the window something
            // at once, on this same thread.
            if let Some(events) = events {
                events.raise();
            }
        }
        if sent {
            Published::Sent
        } else {
            Published::Waiting
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use accesskit::TreeUpdate;
    use iced::window::Window;

    use super::{FromPlatform, Published};

    pub fn install(
        _window: &dyn Window,
        _notify: impl Fn(FromPlatform) + Clone + Send + 'static,
    ) -> Result<&'static str, String> {
        Ok("no adapter on this system: the tree is built and can be printed, nothing reads it")
    }

    pub fn publish(_updates: Vec<TreeUpdate>) -> Published {
        Published::NoAdapter
    }
}

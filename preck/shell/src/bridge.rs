// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The join between the window that Iced made and the accessibility interface of the system.
//!
//! On Windows this is AccessKit's adapter for UI Automation, attached to the window from
//! outside: Iced is not changed and does not know. The adapter takes over the window's message
//! handler for the one message that asks "what is in this window?" (`WM_GETOBJECT`), and passes
//! everything else on. The tree it answers with is the one `access.rs` builds.
//!
//! On other systems there is no adapter yet; the window works as before and nothing reads it.
//!
//! This is piece 1 of `docs/design/accessibility-route.md`, section 5.3. The code follows the
//! probe of the trial (`docs/design/accessibility-route/probe/src/bridge.rs`), which was run on
//! Windows.

use std::sync::{Mutex, OnceLock};

use accesskit::{ActionRequest, TreeUpdate};
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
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

// The adapter speaks from wherever the system calls it. What it says goes through one channel,
// made when it is first needed and read by a subscription of the window.
type Channel = (
    UnboundedSender<FromPlatform>,
    Mutex<Option<UnboundedReceiver<FromPlatform>>>,
);
static CHANNEL: OnceLock<Channel> = OnceLock::new();

fn channel() -> &'static Channel {
    CHANNEL.get_or_init(|| {
        let (sender, receiver) = mpsc::unbounded();
        (sender, Mutex::new(Some(receiver)))
    })
}

/// What the system asks of the window, one after the other, as the window's own messages.
pub fn events() -> impl Stream<Item = FromPlatform> {
    iced::stream::channel(16, async |mut output| {
        let receiver = channel().1.lock().ok().and_then(|mut slot| slot.take());
        if let Some(mut receiver) = receiver {
            while let Some(event) = receiver.next().await {
                if output.send(event).await.is_err() {
                    break;
                }
            }
        }
    })
}

/// Whether the window must be hidden until [`install`] has run. AccessKit's adapter must be
/// attached before the window is first shown, and on Windows it panics if it is not.
pub const HIDE_UNTIL_INSTALLED: bool = cfg!(windows);

/// Attaches the adapter to the window. Call it on the thread that owns the window, before the
/// window is shown for the first time: AccessKit's adapter requires both. Says whether there is
/// an adapter now; on a system that has none yet it says no, and the window works as it did.
pub fn install(window: &dyn Window) -> Result<bool, String> {
    platform::install(window)
}

/// Gives the adapter the latest trees, the window's first. Call it on the thread that owns the
/// window.
pub fn publish(updates: Vec<TreeUpdate>) -> Published {
    platform::publish(updates)
}

/// Gives the adapter trees of the page, which the engine sent, in the order it sent them. Call
/// it on the thread that owns the window, after the window's own tree with the node that they
/// hang from has been given (`publish`): a tree of a page that no node of the window holds
/// stops AccessKit.
pub fn publish_page(updates: Vec<TreeUpdate>) -> Published {
    platform::publish_page(updates)
}

#[cfg(windows)]
mod platform {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;

    use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
    use accesskit_windows::{HWND, SubclassingAdapter};
    use iced::window::Window;
    use iced::window::raw_window_handle::RawWindowHandle;

    use super::{FromPlatform, Published, channel};

    thread_local! {
        static ADAPTER: RefCell<Option<SubclassingAdapter>> = const { RefCell::new(None) };
        /// The latest trees, for the moment an assistive tool first asks.
        static LATEST: RefCell<Option<Vec<TreeUpdate>>> = const { RefCell::new(None) };
        /// Whether the adapter has been given the window's own tree.
        static STARTED: Cell<bool> = const { Cell::new(false) };
    }

    fn notify(event: FromPlatform) {
        let _ = channel().0.unbounded_send(event);
    }

    struct Activation;

    impl ActivationHandler for Activation {
        fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
            // Only the window's own tree can be handed over here. Any tree of a page is sent
            // right after, when the window hears `Activated` and publishes again.
            let first = LATEST
                .with_borrow(|latest| latest.as_ref().and_then(|updates| updates.first().cloned()));
            STARTED.set(first.is_some());
            notify(FromPlatform::Activated);
            first
        }
    }

    struct Actions;

    impl ActionHandler for Actions {
        fn do_action(&mut self, request: ActionRequest) {
            notify(FromPlatform::Action(request));
        }
    }

    pub fn install(window: &dyn Window) -> Result<bool, String> {
        let handle = window
            .window_handle()
            .map_err(|error| format!("the window has no handle: {error}"))?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("the window is not a Win32 window".to_owned());
        };
        let hwnd = HWND(handle.hwnd.get() as *mut c_void);
        // Panics if the window is already visible, which is why the window is opened hidden.
        let adapter = SubclassingAdapter::new(hwnd, Activation, Actions);
        ADAPTER.with_borrow_mut(|slot| *slot = Some(adapter));
        Ok(true)
    }

    pub fn publish(updates: Vec<TreeUpdate>) -> Published {
        LATEST.with_borrow_mut(|latest| *latest = Some(updates.clone()));
        if ADAPTER.with_borrow(|slot| slot.is_none()) {
            return Published::NoAdapter;
        }

        let mut sent = false;
        for (index, update) in updates.into_iter().enumerate() {
            // The trees of a page may only follow the window's tree, which holds the node they
            // hang from.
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
            // Outside the borrow: telling the system can make it ask the window something at
            // once, on this same thread.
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

    /// Trees of the page, after the window's own tree has been used. They are not kept for a
    /// later assistive tool: the window makes its own tree again when one asks, and the engine
    /// is asked for the page's tree again then.
    pub fn publish_page(updates: Vec<TreeUpdate>) -> Published {
        if ADAPTER.with_borrow(|slot| slot.is_none()) {
            return Published::NoAdapter;
        }
        if !STARTED.get() {
            return Published::Waiting;
        }
        let mut sent = false;
        for update in updates {
            let mut used = false;
            let events = ADAPTER.with_borrow_mut(|slot| {
                slot.as_mut().and_then(|adapter| {
                    adapter.update_if_active(|| {
                        used = true;
                        update
                    })
                })
            });
            sent |= used;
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

    use super::Published;

    pub fn install(_window: &dyn Window) -> Result<bool, String> {
        Ok(false)
    }

    pub fn publish(_updates: Vec<TreeUpdate>) -> Published {
        Published::NoAdapter
    }

    pub fn publish_page(_updates: Vec<TreeUpdate>) -> Published {
        Published::NoAdapter
    }
}

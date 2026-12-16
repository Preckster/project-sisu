// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part of the probe that talks to Windows, and which Iced does not offer.
//!
//! Iced 0.14 and its window library (winit 0.30) can make a window with no title bar
//! (`decorations: false`), and can start a drag, a resize, the system menu, minimise, maximise
//! and close from the application's own code. They cannot answer `WM_NCHITTEST`, the question
//! that Windows asks of a window for every position of the mouse ("what is under it?"). The
//! answers decide almost everything that Windows does for a title bar by itself: a drag (the
//! answer `HTCAPTION`), a double click, the system menu on a right click, the snap layouts menu
//! over the maximise button (`HTMAXBUTTON`), and the edges that resize.
//!
//! So this file **subclasses the window** from outside, as AccessKit's adapter does
//! (`SetWindowSubclass`). Iced is not changed and does not know. The subclass answers
//! `WM_NCHITTEST` for the probe's own drawn bar, keeps the state of the caption buttons that only
//! the non-client messages carry (which one the mouse is over), and reads the system's colours
//! and the high-contrast setting when Windows says that they changed.

use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

use iced::window::Window;

/// The height of the bar in the window's own units (before the screen's scale).
pub const BAR_HEIGHT: f32 = 40.0;
/// The width of each of the three caption buttons (46 is what Windows 11 itself uses).
pub const BUTTON_WIDTH: f32 = 46.0;
/// Where the one tab stands, from the left of the window.
#[cfg_attr(not(windows), allow(dead_code))]
pub const TAB_LEFT: f32 = 8.0;
#[cfg_attr(not(windows), allow(dead_code))]
pub const TAB_RIGHT: f32 = 208.0;
/// How far from the edge of the window a drag resizes it.
pub const EDGE: f32 = 5.0;

/// Which caption button the mouse is over: 0 none, 1 minimise, 2 maximise, 3 close.
static HOVER: AtomicU8 = AtomicU8::new(0);
/// 1 when Windows says that a high-contrast theme is on.
static CONTRAST: AtomicU8 = AtomicU8::new(0);
/// Counts how often the system's colours were read, so that the window can tell that they changed.
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// The system's colours as Windows gives them (`0x00BBGGRR`): window, window text, button face,
/// button text, highlight, highlight text.
static COLOURS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];

pub fn hover() -> u8 {
    HOVER.load(Ordering::Relaxed)
}

/// What Windows says about the colours: whether a high-contrast theme is on, how often they were
/// read, and the six colours as red, green and blue.
pub fn system_colours() -> (bool, u32, [[u8; 3]; 6]) {
    let mut colours = [[0; 3]; 6];
    for (colour, slot) in colours.iter_mut().zip(&COLOURS) {
        let value = slot.load(Ordering::Relaxed);
        *colour = [value as u8, (value >> 8) as u8, (value >> 16) as u8];
    }
    (
        CONTRAST.load(Ordering::Relaxed) != 0,
        GENERATION.load(Ordering::Relaxed),
        colours,
    )
}

/// Attaches the subclass to the window. `custom_frame` says that the window has no system title
/// bar, so that the subclass answers where the bar's parts are. Call it on the thread that owns
/// the window.
pub fn install(
    window: &dyn Window,
    custom_frame: bool,
    dwm: bool,
    own_menu: bool,
) -> Result<String, String> {
    platform::install(window, custom_frame, dwm, own_menu)
}

#[cfg(not(windows))]
mod platform {
    use iced::window::Window;

    pub fn install(
        _window: &dyn Window,
        _custom_frame: bool,
        _dwm: bool,
        _own_menu: bool,
    ) -> Result<String, String> {
        Err("this is not Windows: there is nothing to attach".to_owned())
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::atomic::Ordering;

    use iced::window::Window;
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows::Win32::Graphics::Gdi::{
        COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
        COLOR_WINDOWTEXT, GetSysColor, ScreenToClient,
    };
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::Controls::MARGINS;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetSystemMenu, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
        HTCLOSE, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsZoomed,
        PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SPI_GETHIGHCONTRAST,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, SystemParametersInfoW,
        TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN, TrackPopupMenu, WM_NCDESTROY,
        WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
        WM_NCRBUTTONUP, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_SYSCOMMAND, WM_THEMECHANGED,
    };

    use super::{
        BAR_HEIGHT, BUTTON_WIDTH, COLOURS, CONTRAST, EDGE, GENERATION, HOVER, TAB_LEFT, TAB_RIGHT,
    };

    const SUBCLASS_ID: usize = 0x7462_7072;

    pub fn install(
        window: &dyn Window,
        custom_frame: bool,
        dwm: bool,
        own_menu: bool,
    ) -> Result<String, String> {
        let handle = window
            .window_handle()
            .map_err(|error| format!("the window has no handle: {error}"))?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("the window is not a Win32 window".to_owned());
        };
        let hwnd = HWND(handle.hwnd.get() as *mut c_void);
        let attached = unsafe {
            SetWindowSubclass(
                hwnd,
                Some(subclass_proc),
                SUBCLASS_ID,
                usize::from(custom_frame) | (usize::from(own_menu) << 1),
            )
        };
        if !attached.as_bool() {
            return Err("SetWindowSubclass failed".to_owned());
        }
        read_colours();
        let mut text = "attached a subclass to the window".to_owned();
        if custom_frame && dwm {
            // A window with no frame has no shadow either. This asks the window manager of
            // Windows for a one pixel frame, which is what gives a window with no title bar a
            // shadow.
            let margins = MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            };
            let result = unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) };
            text.push_str(&format!("; DwmExtendFrameIntoClientArea: {result:?}"));
        }
        Ok(text)
    }

    fn set_hover(value: u8) {
        HOVER.store(value, Ordering::Relaxed);
    }

    fn read_colours() {
        let indexes = [
            COLOR_WINDOW,
            COLOR_WINDOWTEXT,
            COLOR_BTNFACE,
            COLOR_BTNTEXT,
            COLOR_HIGHLIGHT,
            COLOR_HIGHLIGHTTEXT,
        ];
        for (slot, index) in COLOURS.iter().zip(indexes) {
            slot.store(unsafe { GetSysColor(index) }, Ordering::Relaxed);
        }
        let mut contrast = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..HIGHCONTRASTW::default()
        };
        let asked = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                Some((&mut contrast as *mut HIGHCONTRASTW).cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        let on = asked.is_ok() && contrast.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0;
        CONTRAST.store(u8::from(on), Ordering::Relaxed);
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }

    /// What is at this place of the screen, for the window with no title bar of the probe:
    /// the edges, then the bar (its three caption buttons, the tab, and the rest of it, which is
    /// the title bar's empty part), then the page.
    fn hit_test(hwnd: HWND, lparam: LPARAM) -> Option<u32> {
        let mut point = POINT {
            x: i32::from((lparam.0 & 0xffff) as u16 as i16),
            y: i32::from(((lparam.0 >> 16) & 0xffff) as u16 as i16),
        };
        let mut client = RECT::default();
        unsafe {
            let _ = ScreenToClient(hwnd, &mut point);
            GetClientRect(hwnd, &mut client).ok()?;
        }
        let scale = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
        let (x, y) = (point.x as f32, point.y as f32);
        let (width, height) = (client.right as f32, client.bottom as f32);

        if !unsafe { IsZoomed(hwnd) }.as_bool() {
            let edge = (EDGE * scale).max(1.0);
            let left = x < edge;
            let right = x >= width - edge;
            let top = y < edge;
            let bottom = y >= height - edge;
            match (left, right, top, bottom) {
                (true, _, true, _) => return Some(HTTOPLEFT),
                (_, true, true, _) => return Some(HTTOPRIGHT),
                (true, _, _, true) => return Some(HTBOTTOMLEFT),
                (_, true, _, true) => return Some(HTBOTTOMRIGHT),
                (true, ..) => return Some(HTLEFT),
                (_, true, ..) => return Some(HTRIGHT),
                (_, _, true, _) => return Some(HTTOP),
                (_, _, _, true) => return Some(HTBOTTOM),
                _ => {},
            }
        }

        if y < BAR_HEIGHT * scale {
            let from_right = width - x;
            let button = BUTTON_WIDTH * scale;
            if from_right <= button {
                return Some(HTCLOSE);
            }
            if from_right <= 2.0 * button {
                return Some(HTMAXBUTTON);
            }
            if from_right <= 3.0 * button {
                return Some(HTMINBUTTON);
            }
            let in_tab = x >= TAB_LEFT * scale && x < TAB_RIGHT * scale && y >= 8.0 * scale;
            return Some(if in_tab { HTCLIENT } else { HTCAPTION });
        }
        Some(HTCLIENT)
    }

    fn caption_button(wparam: WPARAM) -> bool {
        matches!(wparam.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        data: usize,
    ) -> LRESULT {
        let custom_frame = data & 1 != 0;
        let own_menu = data & 2 != 0;
        match message {
            WM_NCHITTEST if custom_frame => {
                if let Some(hit) = hit_test(hwnd, lparam) {
                    return LRESULT(hit as isize);
                }
            },
            // The mouse is over a part of the window that is not its client area, so the
            // window's own mouse events do not come: only these do.
            WM_NCMOUSEMOVE if custom_frame => {
                let over = match wparam.0 as u32 {
                    HTMINBUTTON => 1,
                    HTMAXBUTTON => 2,
                    HTCLOSE => 3,
                    _ => 0,
                };
                set_hover(over);
                if over != 0 {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = unsafe { TrackMouseEvent(&mut track) };
                }
            },
            WM_NCMOUSELEAVE if custom_frame => set_hover(0),
            // The press is kept from Windows, which would draw a button that is not there, and
            // the release does what the button says: the way a title bar's own buttons work.
            WM_NCLBUTTONDOWN if custom_frame && caption_button(wparam) => return LRESULT(0),
            WM_NCLBUTTONUP if custom_frame && caption_button(wparam) => {
                let command = match wparam.0 as u32 {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTMAXBUTTON if unsafe { IsZoomed(hwnd) }.as_bool() => SC_RESTORE,
                    HTMAXBUTTON => SC_MAXIMIZE,
                    _ => SC_CLOSE,
                };
                let _ = unsafe {
                    PostMessageW(
                        Some(hwnd),
                        WM_SYSCOMMAND,
                        WPARAM(command as usize),
                        LPARAM(0),
                    )
                };
                return LRESULT(0);
            },
            // A right click on the empty part of the bar: the system menu, shown from here.
            WM_NCRBUTTONUP if custom_frame && own_menu && wparam.0 as u32 == HTCAPTION => {
                let x = i32::from((lparam.0 & 0xffff) as u16 as i16);
                let y = i32::from(((lparam.0 >> 16) & 0xffff) as u16 as i16);
                let menu = unsafe { GetSystemMenu(hwnd, false) };
                let _ = unsafe { SetForegroundWindow(hwnd) };
                let flags = TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON;
                let chosen = unsafe { TrackPopupMenu(menu, flags, x, y, Some(0), hwnd, None) };
                if chosen.0 != 0 {
                    let _ = unsafe {
                        PostMessageW(
                            Some(hwnd),
                            WM_SYSCOMMAND,
                            WPARAM(chosen.0 as usize),
                            LPARAM(0),
                        )
                    };
                }
                return LRESULT(0);
            },
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => read_colours(),
            WM_NCDESTROY => {
                let _ = unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
            },
            _ => {},
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
}

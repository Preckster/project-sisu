// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the engine does for zoom (`docs/design/ux/find-and-zoom.md`, rules PZ1 to PZ7): each page
//! has a zoom of its own, and the pages that are made later have the default.

use super::Engine;

impl Engine {
    /// The zoom that a page is given when it is made (the setting "Zoom for web pages"). It
    /// changes no page that is open: the window gives each its own with [`Engine::set_zoom_of`].
    pub fn set_default_zoom(&self, zoom: f32) {
        self.zoom.set(zoom);
    }

    /// Zooms the page of the tab in this place.
    pub fn set_zoom_of(&self, index: usize, zoom: f32) {
        if let Some(view) = self.views.get(index) &&
            (view.webview.page_zoom() - zoom).abs() > f32::EPSILON
        {
            view.webview.set_page_zoom(zoom);
        }
    }

    /// The zoom that the page of the tab in this place has now.
    pub fn zoom_of(&self, index: usize) -> Option<f32> {
        self.views.get(index).map(|view| view.webview.page_zoom())
    }
}

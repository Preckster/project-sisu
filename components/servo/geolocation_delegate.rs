/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedder_traits::{
    GeolocationError, GeolocationPositionData, GeolocationRequestOptions, GeolocationResult,
    GeolocationWatchId,
};
use servo_base::generic_channel::GenericCallback;
use servo_config::pref;

use crate::WebView;
#[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
use crate::geoclue::Geoclue;

/// What `ask` answers, which is only called while the connection is direct. An answer that
/// comes when a proxy has been set in the meantime is dropped. The system's location
/// service sends on its own, around any proxy, so everything that asks it comes through here
/// (rule XP15 of `docs/design/proxy.md`).
pub fn unless_proxied<T>(ask: impl FnOnce() -> T) -> Option<T> {
    net::door::configured_as_direct()
        .then(ask)
        .filter(|_| net::door::configured_as_direct())
}

/// A request for a single geolocation fix, corresponding to one call to
/// navigator.geolocation.getCurrentPosition()
pub struct PositionRequest {
    result_sender: GenericCallback<GeolocationResult>,
    options: GeolocationRequestOptions,
    response_sent: bool,
}

impl PositionRequest {
    pub(crate) fn new(
        result_sender: GenericCallback<GeolocationResult>,
        options: GeolocationRequestOptions,
    ) -> Self {
        Self {
            result_sender,
            options,
            response_sent: false,
        }
    }

    /// Hints about how the position should be acquired.
    pub fn options(&self) -> &GeolocationRequestOptions {
        &self.options
    }

    /// Report the acquired position.
    pub fn success(mut self, position: GeolocationPositionData) {
        let _ = self.result_sender.send(Ok(position));
        self.response_sent = true;
    }

    /// Report that the position could not be acquired.
    pub fn failure(mut self, error: GeolocationError) {
        let _ = self.result_sender.send(Err(error));
        self.response_sent = true;
    }

    /// Hand the request on with a function that sees the answer first and may change it. An
    /// embedder that passes a request to another delegate (for instance
    /// [`DefaultGeolocationDelegate`]) uses it to learn what the answer was, and to say it in
    /// its own words, before the page is told. If the engine cannot set up the extra step, the
    /// request is returned as it was.
    pub fn map_result(
        mut self,
        map: impl FnOnce(GeolocationResult) -> GeolocationResult + Send + 'static,
    ) -> Self {
        let inner = self.result_sender.clone();
        let mut map = Some(map);
        let callback = GenericCallback::new(move |message| {
            if let (Ok(result), Some(map)) = (message, map.take()) {
                let _ = inner.send(map(result));
            }
        });
        if let Ok(callback) = callback {
            self.result_sender = callback;
        }
        self
    }
}

impl Drop for PositionRequest {
    fn drop(&mut self) {
        if !self.response_sent {
            let _ = self
                .result_sender
                .send(Err(GeolocationError::position_unavailable(
                    "No response sent for request.",
                )));
        }
    }
}

/// An ongoing subscription to position updates, corresponding to one call to
/// navigator.geolocation.watchPosition()
#[derive(Clone)]
pub struct PositionWatch {
    id: GeolocationWatchId,
    result_sender: GenericCallback<GeolocationResult>,
    options: GeolocationRequestOptions,
}

impl PositionWatch {
    pub(crate) fn new(
        id: GeolocationWatchId,
        result_sender: GenericCallback<GeolocationResult>,
        options: GeolocationRequestOptions,
    ) -> Self {
        Self {
            id,
            result_sender,
            options,
        }
    }

    /// The identifier used to stop this watch.
    pub fn id(&self) -> GeolocationWatchId {
        self.id.clone()
    }

    /// Hints about how positions should be acquired.
    pub fn options(&self) -> &GeolocationRequestOptions {
        &self.options
    }

    /// Deliver a new position to script. May be called any number of times.
    pub fn update(&self, position: GeolocationPositionData) {
        let _ = self.result_sender.send(Ok(position));
    }

    /// Report that a position could not be acquired. This does not end the watch: script keeps
    /// listening, and the embedder may still call PositionWatch::update() later.
    pub fn error(&self, error: GeolocationError) {
        let _ = self.result_sender.send(Err(error));
    }

    /// Hand the watch on with a function that sees each answer first. It returns the answer to
    /// pass on to the page, changed or not, or `None` to pass nothing on: an embedder that
    /// tells the page itself, through a clone of the watch, when it chooses to (see
    /// [`PositionRequest::map_result`]). If the engine cannot set up the extra step, the watch
    /// is returned as it was.
    pub fn map_results(
        mut self,
        mut map: impl FnMut(GeolocationResult) -> Option<GeolocationResult> + Send + 'static,
    ) -> Self {
        let inner = self.result_sender.clone();
        let callback = GenericCallback::new(move |message| {
            if let Ok(result) = message &&
                let Some(result) = map(result)
            {
                let _ = inner.send(result);
            }
        });
        if let Ok(callback) = callback {
            self.result_sender = callback;
        }
        self
    }
}

/// A delegate responsible for acquiring the device's geographic position.
pub trait GeolocationDelegate {
    /// A request for a single position fix.
    fn request_position(&self, _webview: WebView, request: PositionRequest) {
        match default_position_response() {
            Ok(position) => request.success(position),
            Err(error) => request.failure(error),
        }
    }

    /// A request to start delivering continuous position updates.
    fn start_watch(&self, _webview: WebView, watch: PositionWatch) {
        match default_position_response() {
            Ok(position) => watch.update(position),
            Err(error) => watch.error(error),
        }
    }

    /// A request to stop delivering updates for a watch previously passed to
    /// GeolocationDelegate::start_watch(), and to drop the corresponding PositionWatch.
    fn stop_watch(&self, _webview: WebView, _id: &GeolocationWatchId) {}
}

/// The position described by the `dom_geolocation_test_position_*` preferences, or an error if
/// they are not set.
fn default_position_response() -> GeolocationResult {
    if !pref!(dom_geolocation_test_position_enabled) {
        return Err(GeolocationError::position_unavailable(
            "No geolocation backend is available.",
        ));
    }

    Ok(GeolocationPositionData {
        accuracy: pref!(dom_geolocation_test_accuracy),
        latitude: pref!(dom_geolocation_test_latitude),
        longitude: pref!(dom_geolocation_test_longitude),
        altitude: None,
        altitude_accuracy: None,
        heading: Some(pref!(dom_geolocation_test_heading)),
        speed: Some(pref!(dom_geolocation_test_speed)),
    })
}

/// The delegate installed when the embedder does not supply one. It uses the platform's location
/// service when Servo has a backend for it, and otherwise reports that no position is available.
#[derive(Default)]
pub struct DefaultGeolocationDelegate {}

#[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
impl DefaultGeolocationDelegate {
    /// The system backend, or `None` if it is unavailable or the testing preferences are standing
    /// in for one.
    fn backend(&self) -> Option<&Geoclue> {
        if pref!(dom_geolocation_test_position_enabled) {
            return None;
        }

        unless_proxied(Geoclue::singleton).flatten()
    }

    /// What a watch is stopped with: a task that is there already, whatever the proxy is now.
    fn backend_to_stop(&self) -> Option<&Geoclue> {
        Geoclue::running()
    }
}

impl GeolocationDelegate for DefaultGeolocationDelegate {
    fn request_position(&self, _webview: WebView, request: PositionRequest) {
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        if let Some(geoclue) = self.backend() {
            return geoclue.request_position(request);
        }
        match default_position_response() {
            Ok(position) => request.success(position),
            Err(error) => request.failure(error),
        }
    }

    fn start_watch(&self, _webview: WebView, watch: PositionWatch) {
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        if let Some(geoclue) = self.backend() {
            return geoclue.start_watch(watch);
        }
        match default_position_response() {
            Ok(position) => watch.update(position),
            Err(error) => watch.error(error),
        }
    }

    fn stop_watch(&self, _webview: WebView, _id: &GeolocationWatchId) {
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        if let Some(geoclue) = self.backend_to_stop() {
            geoclue.stop_watch(_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use servo_config::prefs::{self, Preferences};

    use super::*;

    /// One test, since the preferences belong to the whole process.
    #[test]
    fn the_system_is_not_asked_for_a_place_while_a_proxy_is_set() {
        let before = prefs::get().clone();
        let mut preferences = Preferences::default();
        preferences.network_proxy_mode = "manual".into();
        preferences.network_proxy_url = "http://proxy.invalid:3128".into();
        prefs::set(preferences.clone());
        // Without a runtime there is no GeoClue backend at all, and the check below would say
        // nothing.
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        let _runtime = (!net::async_runtime::async_runtime_initialized())
            .then(net::async_runtime::init_async_runtime);

        assert_eq!(
            unless_proxied(|| panic!("the system was asked")),
            None::<()>
        );
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        assert!(DefaultGeolocationDelegate::default().backend().is_none());
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        crate::geoclue::tests::a_proxy_ends_what_is_under_way();

        preferences.network_proxy_mode = "none".into();
        prefs::set(preferences.clone());
        assert_eq!(unless_proxied(|| 1), Some(1));
        // A proxy that is set while the system is being asked: the answer is dropped.
        let mut proxied = preferences.clone();
        proxied.network_proxy_mode = "manual".into();
        assert_eq!(unless_proxied(|| prefs::set(proxied)), None);
        prefs::set(preferences);
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        assert!(DefaultGeolocationDelegate::default().backend().is_some());
        // A watch that began before the proxy was set can still be stopped.
        #[cfg(all(feature = "geolocation", target_os = "linux", not(target_env = "ohos")))]
        {
            let mut proxied = prefs::get().clone();
            proxied.network_proxy_mode = "refuse".into();
            prefs::set(proxied);
            assert!(
                DefaultGeolocationDelegate::default()
                    .backend_to_stop()
                    .is_some()
            );
        }
        prefs::set(before);
    }
}

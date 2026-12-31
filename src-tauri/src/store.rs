//! Drives the window that shows cyberpowerpc.com. Rust polls the page; the page
//! has no access to any app command.

use std::{sync::mpsc, thread, time::Duration};

use serde::de::DeserializeOwned;
use tauri::{
    utils::config::BackgroundThrottlingPolicy, AppHandle, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const ORIGIN: &str = "https://www.cyberpowerpc.com";
const LABEL: &str = "store";
const POLL: Duration = Duration::from_millis(500);

pub struct Store(WebviewWindow);

/// A window left open for the user to finish an order in.
const CONFIGURE: &str = "configure";

impl Store {
    pub fn open(app: &AppHandle, visible: bool) -> Result<Self, String> {
        Self::window(app, LABEL, &format!("{ORIGIN}/gaming-pcs/"), visible)
    }

    /// A hidden window that prices PCs alongside others.
    pub fn worker(app: &AppHandle, number: usize) -> Result<Self, String> {
        let url = format!("{ORIGIN}/gaming-pcs/");
        Self::window(app, &format!("{LABEL}-{number}"), &url, false)
    }

    /// Shows `url` in its own window, replacing an earlier one.
    pub fn configure(app: &AppHandle, url: &str) -> Result<Self, String> {
        if let Some(old) = tauri::Manager::get_webview_window(app, CONFIGURE) {
            old.destroy().map_err(|e| e.to_string())?;
            thread::sleep(POLL);
        }
        Self::window(app, CONFIGURE, url, true)
    }

    fn window(app: &AppHandle, label: &str, url: &str, visible: bool) -> Result<Self, String> {
        let url = url.parse().map_err(|e| format!("{e}"))?;
        let window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
            .title("CyberPowerPC")
            .inner_size(1200.0, 850.0)
            .visible(visible)
            .background_throttling(BackgroundThrottlingPolicy::Disabled)
            .initialization_script(include_str!("inject.js"))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self(window))
    }

    /// Evaluates `js` until it yields a non-null value. `None` waits as long as the window is open.
    pub fn wait<T: DeserializeOwned>(
        &self,
        js: &str,
        timeout: Option<Duration>,
    ) -> Result<T, String> {
        let mut waited = Duration::ZERO;
        loop {
            if !tauri::Manager::webview_windows(&self.0).contains_key(self.0.label()) {
                return Err("The store window was closed.".into());
            }
            let (send, receive) = mpsc::channel();
            self.0
                .eval_with_callback(js, move |json| {
                    let _ = send.send(json);
                })
                .map_err(|e| e.to_string())?;
            if let Ok(json) = receive.recv_timeout(Duration::from_secs(5)) {
                if let Ok(Some(value)) = serde_json::from_str::<Option<T>>(&json) {
                    return Ok(value);
                }
            }
            if timeout.is_some_and(|limit| waited >= limit) {
                return Err("Timed out waiting for the page.".into());
            }
            thread::sleep(POLL);
            waited += POLL;
        }
    }

    /// Navigates and waits until `ready` holds on the new document.
    pub fn visit(&self, url: &str, ready: &str) -> Result<(), String> {
        let target = serde_json::to_string(url).map_err(|e| e.to_string())?;
        self.0
            .eval(format!("window.cpStale = true; location.href = {target}"))
            .map_err(|e| e.to_string())?;
        self.wait::<bool>(
            &format!("(!window.cpStale && ({ready})) || null"),
            Some(Duration::from_secs(30)),
        )
        .map(|_| ())
    }

    pub fn close(self) {
        let _ = self.0.destroy();
    }
}

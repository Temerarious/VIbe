//! How the backend tells the launcher's window what happens: every event is
//! sent, as JSON, through the function the window gives [`AppHandle::new`].

use std::sync::Arc;

use serde::Serialize;

/// One event: its name (`process-status`, `runtime-progress`, ...) and its
/// payload as JSON.
#[derive(Clone, Debug)]
pub struct Event {
    pub name: String,
    pub payload: serde_json::Value,
}

/// The window's end of the backend's events.
#[derive(Clone)]
pub struct AppHandle(Arc<dyn Fn(Event) + Send + Sync>);

impl AppHandle {
    /// Events go to `sink` (a channel's sender, say), on whatever thread
    /// sends them.
    pub fn new(sink: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self(Arc::new(sink))
    }

    /// The window's main window: asks it to minimise, restore or focus.
    pub fn get_webview_window(&self, _label: &str) -> Option<Window> {
        Some(Window(self.clone()))
    }

    /// Asks the launcher to quit (after an update is installed).
    pub fn exit(&self, code: i32) {
        let _ = self.emit("exit", code);
    }
}

/// The backend's `emit`, as the window toolkit's was.
pub trait Emitter {
    fn emit<S: Serialize>(&self, name: &str, payload: S) -> anyhow::Result<()>;
}

impl Emitter for AppHandle {
    fn emit<S: Serialize>(&self, name: &str, payload: S) -> anyhow::Result<()> {
        (self.0)(Event { name: name.to_owned(), payload: serde_json::to_value(&payload)? });
        Ok(())
    }
}

/// A marker the backend's imports name; nothing to do here.
pub trait Manager {}
impl Manager for AppHandle {}

/// The launcher's window, as the backend asks things of it.
pub struct Window(AppHandle);

impl Window {
    pub fn minimize(&self) -> anyhow::Result<()> {
        self.0.emit("window", "minimize")
    }
    pub fn unminimize(&self) -> anyhow::Result<()> {
        self.0.emit("window", "restore")
    }
    pub fn set_focus(&self) -> anyhow::Result<()> {
        self.0.emit("window", "focus")
    }
}

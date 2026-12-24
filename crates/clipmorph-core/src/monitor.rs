//! Connects native clipboard events to the capture pipeline.

use crate::Engine;
use clipmorph_platform::Listener;
use std::{
    sync::{mpsc, Weak},
    thread::JoinHandle,
    time::Duration,
};

/// While this value exists, monitoring is on. Dropping it stops the native listener first and then
/// waits for the worker, so nothing is captured after `drop` returns.
pub struct Monitor {
    listener: Option<Listener>,
    worker: Option<JoinHandle<()>>,
}

impl Monitor {
    pub fn start(engine: Weak<Engine>) -> clipmorph_platform::Result<Self> {
        // One slot is enough: a pending wake-up already means "read the latest clipboard", so extra
        // events coalesce instead of queueing up work.
        let (tx, rx) = mpsc::sync_channel::<()>(1);
        let listener = Listener::start(move || {
            let _ = tx.try_send(());
        })?;
        let worker = std::thread::Builder::new()
            .name("capture".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    // Apps often write several formats in quick succession.
                    std::thread::sleep(Duration::from_millis(40));
                    let _ = rx.try_recv();
                    let Some(engine) = engine.upgrade() else {
                        return;
                    };
                    engine.on_clipboard_event();
                }
            })
            .map_err(|e| {
                clipmorph_platform::ClipboardError::MonitoringUnavailable(e.to_string())
            })?;
        Ok(Self {
            listener: Some(listener),
            worker: Some(worker),
        })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // Dropping the listener also drops the channel sender, which ends the worker loop.
        drop(self.listener.take());
        if let Some(w) = self.worker.take() {
            if w.thread().id() != std::thread::current().id() {
                let _ = w.join();
            }
        }
    }
}

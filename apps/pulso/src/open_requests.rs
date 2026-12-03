//! Documents the file manager asks the running Pulso to open, and the macOS quit event.
//!
//! Finder double-clicks, Open With, drops on the Dock icon and `open -a Pulso x.pulso` reach macOS
//! apps as a `kAEOpenDocuments` Apple event rather than as arguments, and on Linux and Windows a
//! second launch that only names files should open them in the window already running. Both
//! arrive through `nodalia-open` (nodalia-design), shared by every Nodalia app; its Objective-C
//! interop is isolated in that crate, so this workspace keeps `unsafe` forbidden.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nodalia_open::{Inbox, Request};

/// The queue the app drains every frame ([`Opened::feed`]); requests arriving later wake `ctx`.
pub fn connect(opener: &nodalia_open::Opener, ctx: &egui::Context) -> Opened {
    let ctx = ctx.clone();
    opener.set_wake(move || ctx.request_repaint());
    Opened { inbox: opener.inbox(), pending: Vec::new() }
}

/// Documents the file manager asked us to open, waiting for the UI to take them.
pub struct Opened {
    inbox: Inbox,
    /// Paths that arrived before the UI was ready (the Finder event that launched the app comes
    /// before the first frame is drawn).
    pending: Vec<PathBuf>,
}

impl Opened {
    /// Hand the documents to the dropped-file handling once the UI is `ready` (a project opens,
    /// asking about unsaved changes first; media is imported), and act on quit requests.
    pub fn feed(&mut self, ready: bool, ctx: &egui::Context, raw: &mut egui::RawInput) {
        for e in self.inbox.drain() {
            match e {
                Request::Open(paths) => self.pending.extend(paths),
                Request::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        if self.pending.is_empty() {
            return;
        }
        if !ready {
            ctx.request_repaint();
            return;
        }
        raw.dropped_files.extend(self.pending.drain(..).map(|p| Arc::new(OpenedFile(p)) as egui::DroppedFileHandle));
    }
}

/// A document the file manager asked us to open, presented to egui as a dropped file.
#[derive(Debug)]
struct OpenedFile(PathBuf);

impl egui::DroppedFile for OpenedFile {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

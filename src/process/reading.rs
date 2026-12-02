use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// How often a command that exited is checked for output still on its way,
/// and how long at most: something it left running may keep printing.
const SETTLE: Duration = Duration::from_millis(10);
const DRAIN: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Reading {
    pub(super) chunks: AtomicUsize,
    pub(super) holding: AtomicBool,
    pub(super) done: AtomicBool,
}

impl Reading {
    /// Waits until the output has ended, or nothing has come for [`SETTLE`]:
    /// the pty stays open, and never ends, while anything else still has it.
    pub(super) fn settle(&self) {
        let deadline = Instant::now() + DRAIN;
        let mut idle_at = None;
        while !self.done.load(Ordering::SeqCst) && Instant::now() < deadline {
            let chunks = self.chunks.load(Ordering::SeqCst);
            let now = (!self.holding.load(Ordering::SeqCst)).then_some(chunks);
            if now.is_some() && now == idle_at {
                break;
            }
            idle_at = now;
            thread::sleep(SETTLE);
        }
    }
}

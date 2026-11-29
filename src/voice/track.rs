use std::sync::{Arc, OnceLock};
use tokio_util::sync::CancellationToken;

pub type EndReasonCell = Arc<OnceLock<EndReason>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    Finished,
    LoadFailed,
    Stopped,
    Replaced,
    Cleanup,
}

impl EndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            EndReason::Finished => "finished",
            EndReason::LoadFailed => "loadFailed",
            EndReason::Stopped => "stopped",
            EndReason::Replaced => "replaced",
            EndReason::Cleanup => "cleanup",
        }
    }

    pub fn from_cell(cell: &EndReasonCell) -> EndReason {
        cell.get().copied().unwrap_or(EndReason::Finished)
    }
}

#[derive(Debug)]
pub struct TrackControl {
    cancel: CancellationToken,
    end_reason: EndReasonCell,
}

impl TrackControl {
    pub fn new(cancel: CancellationToken) -> Self {
        Self {
            cancel,
            end_reason: Arc::default(),
        }
    }

    pub fn end_reason(&self) -> EndReasonCell {
        self.end_reason.clone()
    }

    pub fn is(&self, end_reason: &EndReasonCell) -> bool {
        Arc::ptr_eq(&self.end_reason, end_reason)
    }

    pub fn end(self, reason: EndReason) {
        let _ = self.end_reason.set(reason);
        self.cancel.cancel();
    }
}

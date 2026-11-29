/*
 * Ibuki - Standalone Discord audio sending node written in Rust
 * Copyright (C) 2026 Deivu
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as
 * published by the Free Software Foundation, either version 3 of the
 * License, or (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 */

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

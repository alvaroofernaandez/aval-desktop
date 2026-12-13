//! What the overlay shows and when it may ask again. Pure.

use aval_desktop_core::usage::{Refresh, View, view};

use super::source::Data;

/// What the body shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Loading,
    /// The read failed; the last good view stays under the message.
    Failed(Option<View>),
    Empty,
    Ready(View),
}

#[derive(Default)]
pub struct Model {
    data: Option<Data>,
    failed: bool,
    loading: bool,
    refresh: Refresh,
}

impl Model {
    /// A read starts at `now` (ms).
    pub fn begin(&mut self, now: u64) {
        self.loading = true;
        self.refresh.started(now);
    }

    /// The poll rule, and never while a read is out.
    pub fn due(&self, now: u64) -> bool {
        !self.loading && self.refresh.poll_due(now)
    }

    pub fn finish(&mut self, result: Result<Data, String>) {
        self.loading = false;
        match result {
            Ok(data) => {
                self.data = Some(data);
                self.failed = false;
            }
            Err(_) => self.failed = true,
        }
    }

    pub fn shown(&self) -> Shown {
        let last = self
            .data
            .as_ref()
            .map(|d| view(d.billing, &d.snapshot, &d.today));
        match (self.failed, last) {
            (true, last) => Shown::Failed(last),
            (false, Some(v)) if v.empty => Shown::Empty,
            (false, Some(v)) => Shown::Ready(v),
            (false, None) => Shown::Loading,
        }
    }

    pub fn billing(&self) -> Option<aval_desktop_core::usage::Billing> {
        self.data.as_ref().map(|d| d.billing)
    }
}

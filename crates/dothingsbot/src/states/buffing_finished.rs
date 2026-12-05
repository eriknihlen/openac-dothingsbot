//! Slice B1: `BotBuffing_FinishedState` (§3.4: the marker state, class `Finished`).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B1 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `Finished`.
#[derive(Debug)]
pub struct BotBuffingFinishedState {
    bundle: BundleRef,
}

impl BotBuffingFinishedState {
    /// `new Finished(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotBuffingFinishedState {
    fn name(&self) -> &'static str {
        "BotBuffing_FinishedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

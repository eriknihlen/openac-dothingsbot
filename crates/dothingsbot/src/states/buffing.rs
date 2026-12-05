//! Slice B1: `BotBuffingState` (§3.4: the self-buff wrapper, a child machine starting in BotBuffing_EnsureBuffedState).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B1 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotBuffingState`.
#[derive(Debug)]
pub struct BotBuffingState {
    bundle: BundleRef,
}

impl BotBuffingState {
    /// `new BotBuffingState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotBuffingState {
    fn name(&self) -> &'static str {
        "BotBuffingState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

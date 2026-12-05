//! Slice B1: `BotBuffing_EnsureBuffedState` (§3.4, §4.1.4, §4.1.6: self-buffing).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B1 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotBuffing_EnsureBuffedState`.
#[derive(Debug)]
pub struct BotBuffingEnsureBuffedState {
    bundle: BundleRef,
}

impl BotBuffingEnsureBuffedState {
    /// `new BotBuffing_EnsureBuffedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotBuffingEnsureBuffedState {
    fn name(&self) -> &'static str {
        "BotBuffing_EnsureBuffedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

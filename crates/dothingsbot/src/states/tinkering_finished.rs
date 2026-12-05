//! Slice B2: `BotTinkering_FinishedState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_FinishedState`.
#[derive(Debug)]
pub struct BotTinkeringFinishedState {
    bundle: BundleRef,
}

impl BotTinkeringFinishedState {
    /// `new BotTinkering_FinishedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringFinishedState {
    fn name(&self) -> &'static str {
        "BotTinkering_FinishedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

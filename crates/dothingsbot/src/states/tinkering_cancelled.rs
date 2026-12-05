//! Slice B2: `BotTinkering_CancelledState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_CancelledState`.
#[derive(Debug)]
pub struct BotTinkeringCancelledState {
    bundle: BundleRef,
}

impl BotTinkeringCancelledState {
    /// `new BotTinkering_CancelledState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringCancelledState {
    fn name(&self) -> &'static str {
        "BotTinkering_CancelledState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

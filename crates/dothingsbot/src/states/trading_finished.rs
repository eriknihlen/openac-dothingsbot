//! Slice B3: `BotTrading_FinishedState` (§3.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTrading_FinishedState`.
#[derive(Debug)]
pub struct BotTradingFinishedState {
    bundle: BundleRef,
}

impl BotTradingFinishedState {
    /// `new BotTrading_FinishedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingFinishedState {
    fn name(&self) -> &'static str {
        "BotTrading_FinishedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

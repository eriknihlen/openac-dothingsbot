//! Slice B3: `BotTrading_TradeCancelledState` (§3.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTrading_TradeCancelledState`.
#[derive(Debug)]
pub struct BotTradingTradeCancelledState {
    bundle: BundleRef,
}

impl BotTradingTradeCancelledState {
    /// `new BotTrading_TradeCancelledState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingTradeCancelledState {
    fn name(&self) -> &'static str {
        "BotTrading_TradeCancelledState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

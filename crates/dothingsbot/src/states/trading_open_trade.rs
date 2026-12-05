//! Slice B3: `BotTrading_OpenTradeState` (§3.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTrading_OpenTradeState`.
#[derive(Debug)]
pub struct BotTradingOpenTradeState {
    bundle: BundleRef,
}

impl BotTradingOpenTradeState {
    /// `new BotTrading_OpenTradeState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingOpenTradeState {
    fn name(&self) -> &'static str {
        "BotTrading_OpenTradeState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

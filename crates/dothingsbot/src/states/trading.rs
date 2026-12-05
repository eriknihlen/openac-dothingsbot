//! Slice B3: `BotTradingState` (§3.4: the trade wrapper, a child machine starting in BotTrading_OpenTradeState).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTradingState`.
#[derive(Debug)]
pub struct BotTradingState {
    bundle: BundleRef,
}

impl BotTradingState {
    /// `new BotTradingState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingState {
    fn name(&self) -> &'static str {
        "BotTradingState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

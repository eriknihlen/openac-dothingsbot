//! Slice B3: `BotTrading_AwaitingItemsState` (§3.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTrading_AwaitingItemsState`.
#[derive(Debug)]
pub struct BotTradingAwaitingItemsState {
    bundle: BundleRef,
}

impl BotTradingAwaitingItemsState {
    /// `new BotTrading_AwaitingItemsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingAwaitingItemsState {
    fn name(&self) -> &'static str {
        "BotTrading_AwaitingItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

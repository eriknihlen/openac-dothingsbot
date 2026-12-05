//! Slice B3: `BotTrading_ReturnItemsState` (§3.4, §4.6).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTrading_ReturnItemsState`.
#[derive(Debug)]
pub struct BotTradingReturnItemsState {
    bundle: BundleRef,
}

impl BotTradingReturnItemsState {
    /// `new BotTrading_ReturnItemsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTradingReturnItemsState {
    fn name(&self) -> &'static str {
        "BotTrading_ReturnItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

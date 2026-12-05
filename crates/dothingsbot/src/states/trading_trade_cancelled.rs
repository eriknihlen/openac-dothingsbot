//! `BotTrading_TradeCancelledState` (§3.4): ends the trade on entering; a
//! marker the parent reacts to.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};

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

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        cx.game.trade_end();
    }
}

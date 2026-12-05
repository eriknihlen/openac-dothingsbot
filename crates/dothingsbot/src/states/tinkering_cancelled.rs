//! `BotTinkering_CancelledState` (§4.2.4): declines the open craft
//! question and finishes.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::states::tinkering_finished::BotTinkeringFinishedState;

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

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        cx.click_no();
        let next = BotTinkeringFinishedState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

//! `BotTinkering_FinishedState` (§4.2.4): the child machine's end marker;
//! its constructor declines any open question.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_FinishedState`.
#[derive(Debug)]
pub struct BotTinkeringFinishedState {
    bundle: BundleRef,
}

impl BotTinkeringFinishedState {
    /// `new BotTinkering_FinishedState(itemBundle)`: declines the open
    /// question.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        cx.click_no();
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

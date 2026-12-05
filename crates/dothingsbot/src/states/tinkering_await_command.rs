//! Slice B2: `BotTinkering_AwaitCommandState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_AwaitCommandState`.
#[derive(Debug)]
pub struct BotTinkeringAwaitCommandState {
    bundle: BundleRef,
}

impl BotTinkeringAwaitCommandState {
    /// `new BotTinkering_AwaitCommandState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringAwaitCommandState {
    fn name(&self) -> &'static str {
        "BotTinkering_AwaitCommandState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

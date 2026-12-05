//! Slice B2: `BotTinkering_ConfirmedState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_ConfirmedState`.
#[derive(Debug)]
pub struct BotTinkeringConfirmedState {
    bundle: BundleRef,
}

impl BotTinkeringConfirmedState {
    /// `new BotTinkering_ConfirmedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringConfirmedState {
    fn name(&self) -> &'static str {
        "BotTinkering_ConfirmedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

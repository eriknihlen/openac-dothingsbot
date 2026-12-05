//! Slice B2: `BotTinkering_TrySuccessState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_TrySuccessState`.
#[derive(Debug)]
pub struct BotTinkeringTrySuccessState {
    bundle: BundleRef,
}

impl BotTinkeringTrySuccessState {
    /// `new BotTinkering_TrySuccessState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringTrySuccessState {
    fn name(&self) -> &'static str {
        "BotTinkering_TrySuccessState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

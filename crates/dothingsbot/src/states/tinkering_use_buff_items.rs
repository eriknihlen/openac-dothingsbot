//! Slice B2: `BotTinkering_UseBuffItemsState` (§4.2.4).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkering_UseBuffItemsState`.
#[derive(Debug)]
pub struct BotTinkeringUseBuffItemsState {
    bundle: BundleRef,
}

impl BotTinkeringUseBuffItemsState {
    /// `new BotTinkering_UseBuffItemsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringUseBuffItemsState {
    fn name(&self) -> &'static str {
        "BotTinkering_UseBuffItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

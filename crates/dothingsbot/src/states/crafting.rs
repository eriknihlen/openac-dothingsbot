//! Slice B2: `BotCraftingState` (§4.3.5–§4.3.7).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotCraftingState`.
#[derive(Debug)]
pub struct BotCraftingState {
    bundle: BundleRef,
}

impl BotCraftingState {
    /// `new BotCraftingState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotCraftingState {
    fn name(&self) -> &'static str {
        "BotCraftingState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

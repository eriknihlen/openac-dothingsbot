//! Slice B2: `BotInfinites_ChooseDyeState` (§4.5.3).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotInfinites_ChooseDyeState`.
#[derive(Debug)]
pub struct BotInfinitesChooseDyeState {
    bundle: BundleRef,
}

impl BotInfinitesChooseDyeState {
    /// `new BotInfinites_ChooseDyeState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotInfinitesChooseDyeState {
    fn name(&self) -> &'static str {
        "BotInfinites_ChooseDyeState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

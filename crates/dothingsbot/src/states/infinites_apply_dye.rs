//! Slice B2: `BotInfinites_ApplyDye` (§4.5.3).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotInfinites_ApplyDye`.
#[derive(Debug)]
pub struct BotInfinitesApplyDyeState {
    bundle: BundleRef,
}

impl BotInfinitesApplyDyeState {
    /// `new BotInfinites_ApplyDye(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotInfinitesApplyDyeState {
    fn name(&self) -> &'static str {
        "BotInfinites_ApplyDye"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

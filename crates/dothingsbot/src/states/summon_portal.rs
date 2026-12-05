//! Slice B3: `BotSummonPortalState` (§4.4.5).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B3 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotSummonPortalState`.
#[derive(Debug)]
pub struct BotSummonPortalState {
    bundle: BundleRef,
}

impl BotSummonPortalState {
    /// `new BotSummonPortalState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotSummonPortalState {
    fn name(&self) -> &'static str {
        "BotSummonPortalState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

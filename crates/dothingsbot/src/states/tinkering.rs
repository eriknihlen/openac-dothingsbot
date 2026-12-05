//! Slice B2: `BotTinkeringState` (§4.2.4: the tinker wrapper and its child machine).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotTinkeringState`.
#[derive(Debug)]
pub struct BotTinkeringState {
    bundle: BundleRef,
}

impl BotTinkeringState {
    /// `new BotTinkeringState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotTinkeringState {
    fn name(&self) -> &'static str {
        "BotTinkeringState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

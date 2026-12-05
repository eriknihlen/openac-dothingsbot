//! Slice B1: `BotBuffState` (§4.1.7: buffing a customer).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B1 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotBuffState`.
#[derive(Debug)]
pub struct BotBuffState {
    bundle: BundleRef,
}

impl BotBuffState {
    /// `new BotBuffState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotBuffState {
    fn name(&self) -> &'static str {
        "BotBuffState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

//! Slice B2: `BotInfinites_LeatherState` (§4.5.2).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotInfinites_LeatherState`.
#[derive(Debug)]
pub struct BotInfinitesLeatherState {
    bundle: BundleRef,
}

impl BotInfinitesLeatherState {
    /// `new BotInfinites_LeatherState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotInfinitesLeatherState {
    fn name(&self) -> &'static str {
        "BotInfinites_LeatherState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

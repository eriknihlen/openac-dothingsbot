//! Slice B2: `BotTrading_ReturnItemsState` (§4.5.1; the original's `Name` is wrongly `BotTrading_ReturnItemsState`, kept).
//!
//! Stub: its name, its constructor and an empty body, already wired into
//! the transitions; slice B2 fills the body.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `BotInfinites_RationsState`.
#[derive(Debug)]
pub struct BotInfinitesRationsState {
    bundle: BundleRef,
}

impl BotInfinitesRationsState {
    /// `new BotInfinites_RationsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotInfinitesRationsState {
    fn name(&self) -> &'static str {
        "BotTrading_ReturnItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

//! `BotBuffing_FinishedState` (class `Finished`, §3.4): the marker the
//! self-buffing child machine ends in; it does nothing. `BotBuffingState`
//! watches for it.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::State;

/// `Finished`.
#[derive(Debug)]
pub struct BotBuffingFinishedState {
    bundle: BundleRef,
}

impl BotBuffingFinishedState {
    /// `new Finished(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotBuffingFinishedState {
    fn name(&self) -> &'static str {
        "BotBuffing_FinishedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }
}

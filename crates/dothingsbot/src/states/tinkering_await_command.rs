//! `BotTinkering_AwaitCommandState` (§4.2.4): tells the customer the
//! chance and waits 15 s for `go` or `cancel` (from anyone, as the
//! original).
//!
//! Kept as the original: the prompt reads `I I have a …'. Respond with
//! 'go' or 'cancel'.` (a doubled "I" and a stray quote).

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::tinkering_cancelled::BotTinkeringCancelledState;
use crate::states::tinkering_confirmed::BotTinkeringConfirmedState;

/// `BotTinkering_AwaitCommandState`.
#[derive(Debug)]
pub struct BotTinkeringAwaitCommandState {
    bundle: BundleRef,
    start_time: i64,
}

impl BotTinkeringAwaitCommandState {
    /// `new BotTinkering_AwaitCommandState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            start_time: cx.now,
        }
    }
}

impl State for BotTinkeringAwaitCommandState {
    fn name(&self) -> &'static str {
        "BotTinkering_AwaitCommandState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        let (owner, full) = {
            let b = self.bundle.borrow();
            (b.owner(), b.success_chance_full_string.clone())
        };
        cx.tell(
            &owner,
            &format!("I {full}'. Respond with 'go' or 'cancel'."),
        );
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        let BotEvent::Command(command) = event else {
            return;
        };
        match command.command.as_str() {
            "go" => {
                let next = BotTinkeringConfirmedState::new(cx, self.bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            "cancel" => {
                let next = BotTinkeringCancelledState::new(cx, self.bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            _ => {}
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.start_time > 15_000 {
            let owner = self.bundle.borrow().owner();
            cx.tell(&owner, "Your request has timed out.");
            let next = BotTinkeringCancelledState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }
}

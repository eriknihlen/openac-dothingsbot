//! `BotTinkeringState` (§4.2.4): the tinker wrapper. It owns a child
//! machine that starts in `BotTinkering_UseBuffItemsState`, hears
//! `cancel` (from anyone, while the child is not waiting for `go`), and
//! when the child finishes gives the items back or closes the job.
//!
//! Kept as the original: after 180 s it tells the customer once and asks
//! the child to cancel, but from then on it returns before ticking the
//! child, so the child never gets there and the bot stays in this state
//! until someone says `cancel`.
//!
//! When it exits the original only stopped the child machine: a child state
//! that listened (buff-item chat, the craft question, `go`/`cancel`, the
//! result line) kept listening. The port hands such a child to
//! [`crate::bot::Shared::orphaned_machines`], as the trading state does.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::finish::BotFinishState;
use crate::states::tinkering_cancelled::BotTinkeringCancelledState;
use crate::states::tinkering_use_buff_items::BotTinkeringUseBuffItemsState;
use crate::states::trading::BotTradingState;

/// Hands the stopped child machine to the bot's orphans when its current
/// state still listens (the original never unsubscribed it).
pub fn orphan(cx: &mut Ctx<'_>, child: Machine) {
    if child.current_name().is_some_and(|name| {
        matches!(
            name,
            "BotTinkering_UseBuffItemsState"
                | "BotTinkering_TrySuccessState"
                | "BotTinkering_AwaitCommandState"
                | "BotTinkering_ConfirmedState"
        )
    }) {
        cx.bot.orphaned_machines.push(child);
    }
}

/// `BotTinkeringState`.
#[derive(Debug)]
pub struct BotTinkeringState {
    bundle: BundleRef,
    machine: Machine,
    is_running: bool,
    first_thought: i64,
    last_thought: i64,
    did_fail: bool,
    did_cancel: bool,
}

impl BotTinkeringState {
    /// `new BotTinkeringState(itemBundle)`: the job type becomes `tinker`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        bundle.borrow_mut().set_job_type("tinker");
        Self {
            bundle,
            machine: Machine::new(),
            is_running: false,
            first_thought: cx.now,
            last_thought: cx.now,
            did_fail: false,
            did_cancel: false,
        }
    }

    /// The child machine (for tests and the windows).
    #[must_use]
    pub fn child(&self) -> &Machine {
        &self.machine
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }
}

impl State for BotTinkeringState {
    fn name(&self) -> &'static str {
        "BotTinkeringState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.is_running = true;
        cx.click_no();
        self.machine.set_parent_state("BotTinkeringState");
        let first = BotTinkeringUseBuffItemsState::new(cx, self.bundle.clone());
        self.machine.change_state(cx, Box::new(first));
        self.machine.start();
    }

    fn exit(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.is_running = false;
        self.machine.stop();
        orphan(cx, std::mem::take(&mut self.machine));
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if let BotEvent::Command(command) = event
            && !self
                .machine
                .is_or_will_be_in_state("BotTinkering_AwaitCommandState")
            && command.command == "cancel"
        {
            self.did_cancel = true;
            let owner = self.owner();
            cx.tell(&owner, "Cancelling this tinkering session.");
            self.bundle.borrow_mut().save_player_data(cx);
            self.bundle
                .borrow_mut()
                .set_craft_mode(CraftMode::GiveBackItems);
            let next = BotTradingState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
        // The child's states subscribed after this one.
        self.machine.deliver(cx, event);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self.did_cancel {
            return;
        }
        if cx.now - self.first_thought > 180_000 {
            if !self.did_fail {
                self.did_fail = true;
                let owner = self.owner();
                cx.tell(
                    &owner,
                    "The tinkering request timed out, probably because something went wrong.",
                );
                let next = BotTinkeringCancelledState::new(cx, self.bundle.clone());
                self.machine.change_state(cx, Box::new(next));
            }
            return;
        }
        if cx.now - self.last_thought > 200 {
            self.last_thought = cx.now;
            if self.machine.is_in_state("BotTinkering_FinishedState") {
                let has_items = !self.bundle.borrow().items().is_empty();
                if has_items {
                    self.bundle
                        .borrow_mut()
                        .set_craft_mode(CraftMode::GiveBackItems);
                    let next = BotTradingState::new(cx, self.bundle.clone());
                    machine.change_state(cx, Box::new(next));
                } else {
                    let next = BotFinishState::new(cx, self.bundle.clone());
                    machine.change_state(cx, Box::new(next));
                }
                return;
            }
        }
        if self.is_running {
            self.machine.think(cx);
        }
    }
}

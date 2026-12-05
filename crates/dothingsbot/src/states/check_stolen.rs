//! `BotCheckStolenItemsState` (§3.4): never constructed by the original
//! (dead code), ported for completeness. Merges the player's stolen ids
//! into the job, drops ids no longer in the pack, and hands them back.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::states::idle::BotIdleState;
use crate::states::trading_return_items::BotTradingReturnItemsState;

/// The stolen-items check.
#[derive(Debug)]
pub struct BotCheckStolenItemsState {
    bundle: BundleRef,
    started_thinking: i64,
}

impl BotCheckStolenItemsState {
    /// `new BotCheckStolenItemsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            started_thinking: cx.now,
        }
    }
}

impl State for BotCheckStolenItemsState {
    fn name(&self) -> &'static str {
        "BotCheckStolenItemsState"
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.bundle.borrow().owner();
        let stolen = self.bundle.borrow().stolen_items(cx);
        if stolen.is_empty() {
            cx.tell(&owner, "I don't think I have anything of yours...");
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
            return;
        }
        self.bundle.borrow_mut().add_stolen_items_to_main_items(cx);
        let inventory: Vec<i32> = cx.game.inventory().iter().map(|o| o.id).collect();
        let items = self.bundle.borrow().items();
        for id in items {
            if !inventory.contains(&id) {
                self.bundle.borrow_mut().remove_item(cx, id);
                cx.echo(&format!(
                    "Removed {id} because it seems to be missing from inventory"
                ));
            }
        }
        if self.bundle.borrow().items().is_empty() {
            cx.tell(&owner, "I don't think I have anything of yours...");
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
        } else {
            let names = self.bundle.borrow().cached_item_names();
            cx.tell(&owner, &format!("I will attempt to return your: {names}"));
            let next = BotTradingReturnItemsState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.started_thinking > 60_000 {
            let owner = self.bundle.borrow().owner();
            cx.tell(&owner, "Something went wrong... I told my owner about it.");
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
        }
    }
}

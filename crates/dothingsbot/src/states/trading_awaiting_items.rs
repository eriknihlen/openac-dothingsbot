//! `BotTrading_AwaitingItemsState` (`BotTrading_AwaitingItemsState.cs`,
//! §3.4): the customer adds items; each one without identify data is
//! appraised and checked into the job; the customer's accept is answered
//! once every appraisal is in and the job checks out.
//!
//! Kept from the original: an item that already has identify data when it
//! is added is never put into the job (§9 14); an invalid item resets the
//! trade and the state starts over a second later.

use crate::bot::Ctx;
use crate::bundle::{self, BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, GameObject, LongKey, ObjectChange, ObjectClass, ObjectId};
use crate::states::trading_finished::BotTradingFinishedState;
use crate::states::trading_trade_cancelled::BotTradingTradeCancelledState;
use crate::util;

/// When the customer is warned (`BotTrading_AwaitingItemsState.cs:349`).
pub const WARNING_MS: i64 = 90_000;
/// When the trade is given up (`:354`).
pub const TIMEOUT_MS: i64 = 120_000;
/// The wait before starting over after an invalid item (`:310`).
pub const RESTART_DELAY_MS: i64 = 1000;

/// `BotTrading_AwaitingItemsState`.
#[derive(Debug)]
pub struct BotTradingAwaitingItemsState {
    bundle: BundleRef,
    /// Items that came with identify data (never used, §9 14).
    trade_items: Vec<GameObject>,
    trade_items_awaiting_identity: Vec<ObjectId>,
    trade_accepted: bool,
    self_reset_trade: bool,
    started_thinking: i64,
    has_sent_timeout_warning: bool,
}

impl BotTradingAwaitingItemsState {
    /// `new BotTrading_AwaitingItemsState(itemBundle)`: the timeouts count
    /// from now.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            trade_items: Vec::new(),
            trade_items_awaiting_identity: Vec::new(),
            trade_accepted: false,
            self_reset_trade: false,
            started_thinking: cx.now,
            has_sent_timeout_warning: false,
        }
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }

    fn cancel(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotTradingTradeCancelledState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }

    /// `WorldFilter_AddTradeItem`.
    fn on_item_added(&mut self, cx: &mut Ctx<'_>, item: ObjectId) {
        match cx.game.object(item) {
            Some(object) if object.has_id_data => self.trade_items.push(object),
            _ => {
                if !self.trade_items_awaiting_identity.contains(&item) {
                    self.trade_items_awaiting_identity.push(item);
                    cx.game.request_id(item);
                }
            }
        }
    }

    /// `WorldFilter_ChangeObject` with `IdentReceived`.
    fn on_ident_received(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, id: ObjectId) {
        let Some(at) = self
            .trade_items_awaiting_identity
            .iter()
            .position(|i| *i == id)
        else {
            return;
        };
        let object = cx.game.object(id);
        self.trade_items_awaiting_identity.remove(at);
        // A vanished object threw inside `AddWorldObject`, which answered
        // false.
        let added = object
            .as_ref()
            .is_some_and(|o| self.bundle.borrow_mut().add_world_object(cx, o, false));
        if let (true, Some(object)) = (added, object) {
            let owner = self.owner();
            cx.debug(&format!(
                "{owner} showed me: ({}){}",
                object.id,
                util::full_loot_name(&object)
            ));
            let mode = self.bundle.borrow().craft_mode();
            if matches!(mode, CraftMode::InfiniteLeather | CraftMode::InfiniteDye) {
                return;
            }
            if matches!(
                object.object_class,
                ObjectClass::Armor | ObjectClass::Clothing | ObjectClass::Jewelry
            ) || bundle::is_wand_or_weapon(&object)
            {
                self.bundle.borrow_mut().tinker_count =
                    object.long(LongKey::NumberTimesTinkered, 0);
            }
            return;
        }
        let owner = self.owner();
        let reason = self.bundle.borrow().invalid_reason();
        match reason {
            Some(reason) => cx.tell(&owner, &reason),
            None => cx.tell(&owner, "Something went wrong!  Please start over."),
        }
        self.self_reset_trade = true;
        cx.game.trade_reset();
        self.bundle.borrow_mut().clear_items(cx);
        let bundle = self.bundle.clone();
        machine.change_state_after(
            cx.now,
            RESTART_DELAY_MS,
            Box::new(move |cx| Box::new(BotTradingAwaitingItemsState::new(cx, bundle))),
        );
    }
}

impl State for BotTradingAwaitingItemsState {
    fn name(&self) -> &'static str {
        "BotTrading_AwaitingItemsState"
    }

    /// The original's `GetItemBundle` answered null.
    fn bundle(&self) -> Option<BundleRef> {
        None
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.owner();
        cx.tell(
            &owner,
            "Add your items to the trade window, and hit Accept Trade.",
        );
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        match event {
            BotEvent::TradeItemAdded { item, .. } => self.on_item_added(cx, *item),
            BotEvent::TradeAccepted { .. } => self.trade_accepted = true,
            BotEvent::TradeEnded { .. } => {
                cx.debug(&format!(
                    "Got EndTrade: tradeAccepted? {}",
                    if self.trade_accepted { "True" } else { "False" }
                ));
                if self.trade_accepted {
                    return;
                }
                let owner = self.owner();
                cx.tell(
                    &owner,
                    "The trade was cancelled, you will need to send me a command to start again.",
                );
                self.cancel(machine, cx);
            }
            BotEvent::TradeReset { .. } => {
                if self.trade_accepted {
                    return;
                }
                if !self.self_reset_trade {
                    cx.echo("I am ending the trade.");
                    cx.game.trade_end();
                }
            }
            BotEvent::ObjectChanged {
                id,
                change: ObjectChange::IdentReceived,
            } => self.on_ident_received(machine, cx, *id),
            _ => {}
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let elapsed = cx.now - self.started_thinking;
        if !self.has_sent_timeout_warning && elapsed > WARNING_MS {
            self.has_sent_timeout_warning = true;
            let owner = self.owner();
            cx.tell(
                &owner,
                "This bot session will timeout in 30 seconds unless you complete the trade.",
            );
        }
        if elapsed > TIMEOUT_MS {
            let owner = self.owner();
            cx.tell(&owner, "This bot session has timed out.");
            cx.game.trade_end();
            self.cancel(machine, cx);
            return;
        }
        if !self.trade_items_awaiting_identity.is_empty() || !self.trade_accepted {
            return;
        }
        let valid = self.bundle.borrow_mut().check_is_valid_final(cx);
        if valid {
            self.trade_accepted = true;
            cx.game.trade_accept();
            let names = self.bundle.borrow().item_names(cx);
            cx.echo(&format!("ItemBundle is valid: {names}"));
            // The original's constructor threw (and the state was retried
            // next tick) when the salvage order named a missing target.
            match BotTradingFinishedState::try_new(cx, self.bundle.clone()) {
                Ok(next) => machine.change_state(cx, Box::new(next)),
                Err(e) => cx.exception("BotTrading_FinishedState..ctor", &e),
            }
        } else {
            let reason = self.bundle.borrow().invalid_reason().unwrap_or_default();
            cx.echo(&format!("ItemBundle is invalid: {reason}"));
            let owner = self.owner();
            cx.tell(&owner, &reason);
            self.cancel(machine, cx);
        }
    }
}

//! `BotTrading_ReturnItemsState` (`BotTrading_ReturnItemsState.cs`, §3.4):
//! puts every item of the customer's still in the pack (`GetStolenItems`,
//! taken when the state is built) into the trade and accepts.
//!
//! How it learns the trade went through: after a completed trade the server
//! clears the trade in each player's own name, so a reset by the bot itself
//! means the items changed hands (they are taken off the job); a reset by
//! anyone else means the customer reset the trade.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, ObjectId};
use crate::states::trading_finished::BotTradingFinishedState;
use crate::states::trading_trade_cancelled::BotTradingTradeCancelledState;
use crate::util;

/// How often it thinks (`:675`).
const THINK_INTERVAL_MS: i64 = 500;
/// How long the customer has (`:678`).
pub const TIMEOUT_MS: i64 = 20_000;

/// `BotTrading_ReturnItemsState`.
#[derive(Debug)]
pub struct BotTradingReturnItemsState {
    bundle: BundleRef,
    items_to_add_to_trade: Vec<ObjectId>,
    items_being_added_to_trade: Vec<ObjectId>,
    items_ids_added: Vec<ObjectId>,
    last_thought: i64,
    start_time: i64,
    did_finish: bool,
}

impl BotTradingReturnItemsState {
    /// `new BotTrading_ReturnItemsState(itemBundle)`: the items to give are
    /// the customer's stolen items now; the clocks start now.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let items = bundle.borrow().stolen_items(cx);
        cx.debug(&format!("itemsToAddToTrade size is {}", items.len()));
        Self {
            bundle,
            items_to_add_to_trade: items,
            items_being_added_to_trade: Vec::new(),
            items_ids_added: Vec::new(),
            last_thought: cx.now,
            start_time: cx.now,
            did_finish: false,
        }
    }

    fn owner(&self) -> String {
        self.bundle.borrow().owner()
    }

    fn finished(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotTradingFinishedState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }

    fn cancelled(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotTradingTradeCancelledState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }

    /// `WorldFilter_AddTradeItem` (either side's item).
    fn on_item_added(&mut self, cx: &mut Ctx<'_>, item: ObjectId) {
        if let Some(o) = cx.game.object(item) {
            cx.debug(&format!("Added item {} to the trade.", o.name));
        }
        if let Some(at) = self
            .items_being_added_to_trade
            .iter()
            .position(|i| *i == item)
        {
            self.items_being_added_to_trade.remove(at);
        }
        if !self.items_ids_added.contains(&item) {
            self.items_ids_added.push(item);
        }
        if self.items_being_added_to_trade.is_empty() {
            cx.game.trade_accept();
        }
        cx.debug(&format!(
            "itemsIdsAdded size is now {}",
            self.items_ids_added.len()
        ));
    }

    /// `WorldFilter_ResetTrade`.
    fn on_reset(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, trader: ObjectId) {
        let me = cx.my_id();
        cx.debug(&format!("Got WorldFilter_ResetTrade: {trader} me:{me}"));
        if me != trader {
            cx.debug("Trade was reset. I am ending the trade.");
            cx.game.trade_end();
            let owner = self.owner();
            cx.tell(
                &owner,
                "It looks like you reset or ended the trade.  You will have to tell me 'lostitems' to get your items back.",
            );
        } else {
            cx.debug("Trade was ended, marking all items as given.");
            for id in self.items_ids_added.clone() {
                self.bundle.borrow_mut().remove_item(cx, id);
            }
        }
        self.finished(machine, cx);
    }
}

impl State for BotTradingReturnItemsState {
    fn name(&self) -> &'static str {
        "BotTrading_ReturnItemsState"
    }

    /// The original's `GetItemBundle` answered null.
    fn bundle(&self) -> Option<BundleRef> {
        None
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self.items_to_add_to_trade.is_empty() {
            self.finished(machine, cx);
        }
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        match event {
            BotEvent::TradeItemAdded { item, .. } => self.on_item_added(cx, *item),
            // Decal raised this for both players' accepts; the bot's own is
            // ignored here, so only the partner's (all the host reports)
            // matters.
            BotEvent::TradeAccepted { target } => {
                let me = cx.my_id();
                cx.debug(&format!("Got AcceptTrade: {target} me: {me}"));
                if *target != me {
                    cx.game.trade_accept();
                }
            }
            BotEvent::TradeEnded { reason } => {
                cx.debug(&format!("Got WorldFilter_EndTrade: {reason}"));
                let owner = self.owner();
                cx.tell(
                    &owner,
                    "The trade was cancelled, tell me 'lostitems' and I will attempt to return your items again.",
                );
                self.cancelled(machine, cx);
            }
            BotEvent::TradeReset { trader } => self.on_reset(machine, cx, *trader),
            _ => {}
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= THINK_INTERVAL_MS {
            return;
        }
        self.last_thought = cx.now;
        if cx.now - self.start_time > TIMEOUT_MS {
            cx.debug("Trade timed out in ReturnItemsState::Think");
            let owner = self.owner();
            cx.tell(
                &owner,
                "The trade has timed out.  Tell me 'lostitems' to check for any items of yours that I still have.",
            );
            self.cancelled(machine, cx);
            return;
        }
        if !self.items_being_added_to_trade.is_empty() {
            return;
        }
        if !self.items_to_add_to_trade.is_empty() {
            cx.debug(&format!(
                "Attempting to add {} items to the trade window",
                self.items_to_add_to_trade.len()
            ));
            for item in std::mem::take(&mut self.items_to_add_to_trade) {
                if let Some(o) = cx.game.object(item) {
                    cx.debug(&format!(
                        "Attempting to add {} to the trade window",
                        util::item_short_name(Some(&o))
                    ));
                    cx.game.trade_add(item);
                    self.items_being_added_to_trade.push(item);
                }
            }
            return;
        }
        if !self.did_finish {
            self.did_finish = true;
            cx.debug(&format!(
                "Finishing: itemsIdsAdded.Count:{} ",
                self.items_ids_added.len()
            ));
            cx.game.trade_accept();
            if self.items_ids_added.is_empty() {
                cx.debug("Unable to confirm... Accepting trade.");
                let owner = self.owner();
                cx.tell(
                    &owner,
                    "I was unable to confirm I gave you your items back.  Tell me 'lostitems' to check for any items of yours that I still have.",
                );
            } else {
                cx.debug("Everything went OK? Accepting trade.");
            }
        }
    }
}

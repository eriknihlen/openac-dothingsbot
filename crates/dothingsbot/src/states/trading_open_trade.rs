//! `BotTrading_OpenTradeState` (`BotTrading_OpenTradeState.cs`, §3.4): asks
//! the customer to come close and opens a trade with them every 5 s, up to
//! three tries; moves on when the trade opens.
//!
//! The original opened a trade by using the player (`UseItem(player, 0)`);
//! the port asks for it with [`crate::game::Game::trade_open`].

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::trading_awaiting_items::BotTradingAwaitingItemsState;
use crate::states::trading_return_items::BotTradingReturnItemsState;
use crate::states::trading_trade_cancelled::BotTradingTradeCancelledState;
use crate::util;

/// Seconds between tries (`RETRY_DELAY`).
pub const RETRY_DELAY: i64 = 5;

/// The farthest the customer may stand, metres.
const MAX_TRADE_DISTANCE: f64 = 2.0;

/// `BotTrading_OpenTradeState`.
#[derive(Debug)]
pub struct BotTradingOpenTradeState {
    bundle: BundleRef,
    last_open_trade_try: Option<i64>,
    open_trade_count: i32,
}

impl BotTradingOpenTradeState {
    /// `new BotTrading_OpenTradeState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self {
            bundle,
            last_open_trade_try: None,
            open_trade_count: 0,
        }
    }

    fn cancel(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotTradingTradeCancelledState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }

    /// `TryToOpenTrade`.
    fn try_to_open_trade(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.bundle.borrow().owner();
        let player = util::find_player_by_name(cx.game, &owner);
        let me = cx.my_id();
        // An object the client cannot place is never close enough.
        let distance = player
            .as_ref()
            .map(|p| cx.game.distance(me, p.id).unwrap_or(f64::INFINITY));
        let Some(player) = player.filter(|_| distance.is_some_and(|d| d <= MAX_TRADE_DISTANCE))
        else {
            self.open_trade_count += 1;
            if self.open_trade_count > 1 {
                cx.tell(
                    &owner,
                    "I was unable to open a trade with you. You'll have to start over.",
                );
                self.cancel(machine, cx);
            } else {
                cx.tell(
                    &owner,
                    &format!(
                        "Please get closer to me, I'm unable to open a trade window.  I will retry in {RETRY_DELAY} seconds."
                    ),
                );
            }
            return;
        };
        if cx.bot.has_trade_open && cx.bot.trade_partner_id == player.id {
            let next: Box<dyn State> =
                if self.bundle.borrow().craft_mode() == CraftMode::GiveBackItems {
                    Box::new(BotTradingReturnItemsState::new(cx, self.bundle.clone()))
                } else {
                    Box::new(BotTradingAwaitingItemsState::new(cx, self.bundle.clone()))
                };
            machine.change_state(cx, next);
            return;
        } else if cx.bot.has_trade_open && cx.bot.trade_partner_id != player.id {
            cx.game.trade_end();
            return;
        }
        if self.open_trade_count > 2 {
            cx.tell(
                &owner,
                "I was unable to open a trade with you. You'll have to start over.",
            );
            self.cancel(machine, cx);
        }
        // The original goes on to try once more after giving up (§9).
        self.open_trade_count += 1;
        cx.game.trade_open(player.id);
    }
}

impl State for BotTradingOpenTradeState {
    fn name(&self) -> &'static str {
        "BotTrading_OpenTradeState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        if !cx.bot.has_trade_open {
            let owner = self.bundle.borrow().owner();
            cx.tell(
                &owner,
                "I'm attempting to open a trade window with you, please stand close to me.",
            );
        }
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if !matches!(event, BotEvent::TradeOpened { .. }) {
            return;
        }
        let mode = self.bundle.borrow().craft_mode();
        let next: Box<dyn State> = match mode {
            CraftMode::GiveBackItems => {
                Box::new(BotTradingReturnItemsState::new(cx, self.bundle.clone()))
            }
            CraftMode::InfiniteRations => {
                self.bundle
                    .borrow_mut()
                    .set_craft_mode(CraftMode::GiveBackItems);
                Box::new(BotTradingReturnItemsState::new(cx, self.bundle.clone()))
            }
            _ => Box::new(BotTradingAwaitingItemsState::new(cx, self.bundle.clone())),
        };
        machine.change_state(cx, next);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self
            .last_open_trade_try
            .is_none_or(|t| cx.now - t > RETRY_DELAY * 1000)
        {
            self.try_to_open_trade(machine, cx);
            self.last_open_trade_try = Some(cx.now);
        }
    }
}

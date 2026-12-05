//! `BotTradingState` (`FSM/States/BotTradingState.cs`, §3.4): the trade
//! wrapper. It owns a child machine that starts in
//! `BotTrading_OpenTradeState`, listens for `cancel`, gives up after 180 s
//! and, once the child reaches `BotTrading_FinishedState` or
//! `BotTrading_TradeCancelledState`, moves the job on.
//!
//! The child states listened to the trade events themselves (Decal's
//! `WorldFilter`); here the parent forwards every event to the child after
//! handling its own. When this state exits, the original only stopped the
//! child machine: the child's current state never ran its `Exit` and so
//! kept its trade and object listeners until the plugin unloaded. The port
//! keeps that: on exit the child machine is handed to
//! [`crate::bot::Shared::orphaned_machines`], which still hears every
//! event (see [`orphan`]).

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::equip::BotEquipItemsState;
use crate::states::finish::BotFinishState;
use crate::states::infinites_apply_dye::BotInfinitesApplyDyeState;
use crate::states::infinites_leather::BotInfinitesLeatherState;
use crate::states::tinkering::BotTinkeringState;
use crate::states::trading_open_trade::BotTradingOpenTradeState;

/// How long the whole trade may take (`BotTradingState.cs:121`).
pub const TRADE_TIMEOUT_MS: i64 = 180_000;

/// `BotTradingState`.
#[derive(Debug)]
pub struct BotTradingState {
    bundle: BundleRef,
    child: Machine,
    is_running: bool,
    first_thought: i64,
    did_fail: bool,
    did_cancel: bool,
}

impl BotTradingState {
    /// `new BotTradingState(itemBundle)`: a new child machine; the 180 s
    /// clock starts now.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            child: Machine::new(),
            is_running: false,
            first_thought: cx.now,
            did_fail: false,
            did_cancel: false,
        }
    }

    /// The child machine (`_machine`).
    #[must_use]
    pub fn child(&self) -> &Machine {
        &self.child
    }

    fn finish(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotFinishState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

/// Hands a stopped child machine to the bot's orphans when its current
/// state still listens (the original never unsubscribed it).
pub fn orphan(cx: &mut Ctx<'_>, child: Machine) {
    if child.current_name().is_some_and(|name| {
        matches!(
            name,
            "BotTrading_OpenTradeState"
                | "BotTrading_AwaitingItemsState"
                | "BotTrading_ReturnItemsState"
        )
    }) {
        cx.bot.orphaned_machines.push(child);
    }
}

impl State for BotTradingState {
    fn name(&self) -> &'static str {
        "BotTradingState"
    }

    /// The original's `GetItemBundle` answered null.
    fn bundle(&self) -> Option<BundleRef> {
        None
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.is_running = true;
        self.child.set_parent_state("BotTradingState");
        let open = BotTradingOpenTradeState::new(cx, self.bundle.clone());
        self.child.change_state(cx, Box::new(open));
        self.child.start();
    }

    fn exit(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.is_running = false;
        self.child.stop();
        orphan(cx, std::mem::take(&mut self.child));
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if let BotEvent::Command(command) = event
            && command.command == "cancel"
        {
            self.did_cancel = true;
            cx.game.trade_decline();
            self.finish(machine, cx);
        }
        self.child.deliver(cx, event);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self.did_cancel {
            return;
        }
        if cx.now - self.first_thought > TRADE_TIMEOUT_MS {
            if !self.did_fail {
                self.did_fail = true;
                let owner = self.bundle.borrow().owner();
                cx.tell(
                    &owner,
                    "The trade request timed out, probably because something went wrong.  Tell me 'lostitems' if you think I have something of yours.",
                );
                self.finish(machine, cx);
            }
            return;
        }
        let mode = self.bundle.borrow().craft_mode();
        let cancelled = self.child.is_in_state("BotTrading_TradeCancelledState");
        let finished = self.child.is_in_state("BotTrading_FinishedState");
        if mode == CraftMode::GiveBackItems {
            if cancelled || finished {
                self.finish(machine, cx);
                return;
            }
        } else if cancelled {
            self.finish(machine, cx);
            return;
        } else if finished {
            let bundle = self.bundle.clone();
            if mode == CraftMode::WeaponTinkering && bundle.borrow().has_only_buff_items(cx) {
                let next = BotTinkeringState::new(cx, bundle);
                machine.change_state(cx, Box::new(next));
                return;
            }
            match mode {
                CraftMode::Crafting => {
                    bundle.borrow_mut().set_equip_mode(EquipMode::Craft);
                    let next = BotEquipItemsState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                CraftMode::InfiniteLeather => {
                    let next = BotInfinitesLeatherState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                CraftMode::InfiniteDye => {
                    let next = BotInfinitesApplyDyeState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
                _ => {
                    bundle.borrow_mut().set_equip_mode(EquipMode::Tinker);
                    let next = BotEquipItemsState::new(cx, bundle);
                    machine.change_state(cx, Box::new(next));
                }
            }
            return;
        }
        if self.is_running {
            self.child.think(cx);
        }
    }
}

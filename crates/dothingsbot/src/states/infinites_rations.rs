//! `BotInfinites_RationsState` (§4.5.1): makes field rations with the
//! bot's Cooking Pot and its infinite rations, then trades them over.
//!
//! Kept as the original: its name is `BotTrading_ReturnItemsState`, it
//! carries no job for the machine (`GetItemBundle` answered null), its
//! handler for the craft question is never subscribed (the next pass
//! accepts the question instead), and its 20 s timeout moves the top-level
//! machine to `BotTrading_TradeCancelledState`, which never leaves: the
//! bot is stuck until restarted.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::ObjectId;
use crate::recipes;
use crate::states::finish::BotFinishState;
use crate::states::trading::BotTradingState;
use crate::states::trading_trade_cancelled::BotTradingTradeCancelledState;
use crate::util;

/// `BotInfinites_RationsState`.
#[derive(Debug)]
pub struct BotInfinitesRationsState {
    bundle: BundleRef,
    tool_id: ObjectId,
    last_thought: i64,
    start_time: i64,
    should_click_yes: bool,
}

impl BotInfinitesRationsState {
    /// `new BotInfinites_RationsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            tool_id: 0,
            last_thought: cx.now,
            start_time: cx.now,
            should_click_yes: false,
        }
    }

    fn finish(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let next = BotFinishState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

impl State for BotInfinitesRationsState {
    fn name(&self) -> &'static str {
        "BotTrading_ReturnItemsState"
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.bundle.borrow().owner();
        let me = cx.my_id();
        let near = util::find_player_by_name(cx.game, &owner)
            .and_then(|p| cx.game.distance(me, p.id))
            .is_some_and(|d| d <= 2.0);
        if !near {
            cx.tell(&owner, "Please stand closer to me and try again.");
            self.finish(machine, cx);
            return;
        }
        let Some(tool) = util::get_inventory_item_by_name(cx.game, "Cooking Pot") else {
            let location = recipes::tool_location(cx, Some("Cooking Pot"));
            cx.tell(
                &owner,
                &format!("I'm missing a Cooking Pot.  It {location}"),
            );
            self.finish(machine, cx);
            return;
        };
        self.tool_id = tool.id;
        cx.tell(&owner, "Ok, Making you some rations.");
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= 500 {
            return;
        }
        self.last_thought = cx.now;
        let owner = self.bundle.borrow().owner();
        if cx.now - self.start_time > 20_000 {
            cx.tell(&owner, "Timed out. I was unable to craft rations.");
            let next = BotTradingTradeCancelledState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return;
        }
        let elaborate = util::get_inventory_item_by_name(cx.game, "Elaborate Field Rations");
        let simple = util::get_inventory_item_by_name(cx.game, "Simple Field Rations");
        if let Some(found) = elaborate
            .map(|o| ("elaborate", o))
            .or(simple.map(|o| ("simple", o)))
        {
            let (kind, rations) = found;
            cx.debug(&format!(
                "Found {kind} rations: {}({:08X})",
                rations.name, rations.id
            ));
            self.bundle
                .borrow_mut()
                .add_world_object(cx, &rations, true);
            let next = BotTradingState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return;
        }
        if self.should_click_yes {
            self.should_click_yes = false;
            cx.click_yes();
            return;
        }
        let rations = util::get_inventory_item_by_name(cx.game, "Infinite Elaborate Dried Rations")
            .or_else(|| util::get_inventory_item_by_name(cx.game, "Infinite Simple Dried Rations"));
        let Some(rations) = rations else {
            cx.tell(
                &owner,
                "Something went wrong, unable to find infinite rations.",
            );
            self.finish(machine, cx);
            return;
        };
        let Some(tool) = cx.game.object(self.tool_id) else {
            cx.exception(
                "BotInfinites_RationsState.Think",
                "Object reference not set to an instance of an object.",
            );
            return;
        };
        cx.debug(&format!(
            "Making rations. Tool: {}({:08X}) Rations: {}({})",
            tool.name, self.tool_id, rations.name, rations.id
        ));
        cx.game.apply_item(self.tool_id, rations.id);
        self.should_click_yes = true;
    }
}

//! `BotInfinites_ApplyDye` (§4.5.3): applies the chosen Perennial dye to
//! each traded item, then gives them back; the same loop as leather.
//! Without a chosen dye it takes the first configured infinite item whose
//! name contains `Dye`.
//!
//! As the original, it carries no job for the machine (`GetItemBundle`
//! answered null).

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode};
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, ObjectId};
use crate::states::finish::BotFinishState;
use crate::states::trading::BotTradingState;
use crate::util;

/// The leather and dye states' shared loop: one infinite tool applied to
/// every item of the job in turn.
#[derive(Debug)]
pub struct Applier {
    bundle: BundleRef,
    tool_id: ObjectId,
    last_thought: i64,
    start_time: i64,
    last_action: i64,
    finished_items: Vec<ObjectId>,
    is_applying: bool,
    /// Subscribed to chat (only when the tool was found).
    pub listening: bool,
}

impl Applier {
    /// The state's fields at construction.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            tool_id: 0,
            last_thought: cx.now,
            start_time: cx.now,
            last_action: cx.now,
            finished_items: Vec::new(),
            is_applying: false,
            listening: false,
        }
    }

    /// `Enter`: find the tool (none: no name, nothing found) (else tell `missing` and finish), tell `ok`,
    /// listen to chat.
    pub fn enter(
        &mut self,
        machine: &mut Machine,
        cx: &mut Ctx<'_>,
        tool: Option<&str>,
        missing: &str,
        ok: &str,
    ) {
        let owner = self.bundle.borrow().owner();
        let Some(tool) = tool.and_then(|t| util::get_inventory_item_by_name(cx.game, t)) else {
            cx.tell(&owner, missing);
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return;
        };
        self.tool_id = tool.id;
        cx.tell(&owner, ok);
        self.listening = true;
    }

    /// A chat line starting `You apply` ends the application.
    pub fn on_event(&mut self, cx: &mut Ctx<'_>, event: &BotEvent) {
        if !self.listening {
            return;
        }
        if let BotEvent::Chat { text, .. } = event
            && text.starts_with("You apply")
        {
            self.is_applying = false;
            self.last_action = cx.now;
        }
    }

    /// `Think`, every 500 ms.
    pub fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, timed_out: &str) {
        if cx.now - self.last_thought <= 500 {
            return;
        }
        self.last_thought = cx.now;
        if cx.now - self.last_action > 5000 || cx.now - self.start_time > 60_000 {
            let owner = self.bundle.borrow().owner();
            cx.tell(&owner, timed_out);
            self.give_back(machine, cx);
            return;
        }
        if cx.game.is_busy() || self.is_applying {
            return;
        }
        let items = self.bundle.borrow().items();
        if let Some(item) = items.into_iter().find(|i| !self.finished_items.contains(i)) {
            self.finished_items.push(item);
            cx.game.apply_item(self.tool_id, item);
            self.is_applying = true;
            return;
        }
        self.give_back(machine, cx);
    }

    fn give_back(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.bundle
            .borrow_mut()
            .set_craft_mode(CraftMode::GiveBackItems);
        let next = BotTradingState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

/// `BotInfinites_ApplyDye`.
#[derive(Debug)]
pub struct BotInfinitesApplyDyeState {
    applier: Applier,
}

impl BotInfinitesApplyDyeState {
    /// `new BotInfinites_ApplyDye(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            applier: Applier::new(cx, bundle),
        }
    }
}

impl State for BotInfinitesApplyDyeState {
    fn name(&self) -> &'static str {
        "BotInfinites_ApplyDye"
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let bundle = self.applier.bundle.clone();
        let chosen = bundle.borrow().infinite_dye.clone().unwrap_or_default();
        if chosen.is_empty() {
            let ids = cx.bot.config.infinite_ids().to_vec();
            let first = ids
                .into_iter()
                .filter_map(|id| cx.game.object(id))
                .map(|o| o.name)
                .find(|name| name.contains("Dye"));
            bundle.borrow_mut().infinite_dye = first;
        }
        let chosen = bundle.borrow().infinite_dye.clone();
        let dye = chosen.clone().unwrap_or_default();
        self.applier.enter(
            machine,
            cx,
            chosen.as_deref(),
            &format!("Error: Unable to find {dye}."),
            &format!("Ok, applying {dye}."),
        );
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.applier.listening = false;
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        self.applier.on_event(cx, event);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.applier
            .think(machine, cx, "Timed out. I was unable to apply the dye.");
    }
}

//! `BotTinkering_UseBuffItemsState` (§4.2.4): uses the customer's buff
//! items (pearls, crystals, ales, cakes) on the bot one by one, then goes
//! on to the salvage.
//!
//! A rare used while the character's "confirm volatile rare use" option is
//! on raises a yes/no question; the next pass accepts it. A use counts as
//! done when a chat line of colour 7 starts with the item's name. While an
//! item is in use every chat line is echoed, as the original did.

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, GameObject, option};
use crate::states::tinkering_finished::BotTinkeringFinishedState;
use crate::states::tinkering_try_success::BotTinkeringTrySuccessState;
use crate::util;

/// `BotTinkering_UseBuffItemsState`.
#[derive(Debug)]
pub struct BotTinkeringUseBuffItemsState {
    bundle: BundleRef,
    last_thought: i64,
    first_thought: i64,
    did_use_rare_and_needs_confirmation: bool,
    waiting_on_use_confirmation: bool,
    using_item: Option<GameObject>,
    /// Subscribed to chat (only when there were buff items at `enter`).
    listening: bool,
}

impl BotTinkeringUseBuffItemsState {
    /// `new BotTinkering_UseBuffItemsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            last_thought: cx.now,
            first_thought: cx.now,
            did_use_rare_and_needs_confirmation: false,
            waiting_on_use_confirmation: false,
            using_item: None,
            listening: false,
        }
    }
}

impl State for BotTinkeringUseBuffItemsState {
    fn name(&self) -> &'static str {
        "BotTinkering_UseBuffItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let has_buff_items = self.bundle.borrow().has_buff_items(cx);
        if has_buff_items {
            self.listening = true;
        } else {
            let next = BotTinkeringTrySuccessState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.listening = false;
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if !self.listening {
            return;
        }
        let BotEvent::Chat { text, color } = event else {
            return;
        };
        let Some(item) = self.using_item.clone() else {
            return;
        };
        // The bot's own echoes are not the game's lines (in Decal an echo
        // raised no chat event; here it may come back as one).
        if text.starts_with(&format!("[{}] ", util::PLUGIN_NAME)) {
            return;
        }
        cx.echo(text);
        if *color == 7 && text.starts_with(&item.name) {
            self.waiting_on_use_confirmation = false;
            self.bundle.borrow_mut().remove_item(cx, item.id);
            cx.debug(&format!("Used: {} ({})", item.name, item.id));
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= 1000 {
            return;
        }
        self.last_thought = cx.now;
        let owner = self.bundle.borrow().owner();
        if cx.now - self.first_thought > 15_000 {
            let next = BotTinkeringFinishedState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            cx.tell(&owner, "Something went wrong using the buff items.");
            return;
        }
        if self.did_use_rare_and_needs_confirmation {
            cx.click_yes();
            self.did_use_rare_and_needs_confirmation = false;
            cx.debug("Clicking yes to confirm rare usage.");
            return;
        }
        if cx.game.is_busy() || self.waiting_on_use_confirmation {
            return;
        }
        let item_id = self.bundle.borrow().buff_item(cx);
        if item_id != 0 {
            let object = cx.game.object(item_id);
            if util::is_rare(object.as_ref())
                && cx
                    .game
                    .character_option(option::CONFIRM_VOLATILE_RARE_USE)
                    .unwrap_or(false)
            {
                self.did_use_rare_and_needs_confirmation = true;
            }
            if let Some(o) = object {
                cx.debug(&format!("Using buff item: {}", o.name));
                self.using_item = Some(o);
            }
            cx.game.use_item(item_id);
            self.waiting_on_use_confirmation = true;
            return;
        }
        let has_items = self.bundle.borrow().has_items();
        if has_items {
            let next = BotTinkeringTrySuccessState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        } else {
            let next = BotTinkeringFinishedState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            cx.tell(&owner, "Thanks for the buffs!");
        }
    }
}

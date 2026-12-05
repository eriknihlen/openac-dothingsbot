//! `BotEquipItemsState` (class `EquipItemsState`, §3.4): unwields
//! everything not in the wanted set, then wields the set item by item, then
//! goes where the job's equip mode says.
//!
//! Kept as the original: once a command is more than 5 s old the index
//! moves on every tick until the next command; an empty set skips the
//! unwielding entirely.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, LongKey, ObjectChange, ObjectId};
use crate::states::buffing::BotBuffingState;
use crate::states::check_skills::BotCheckSkillsState;
use crate::states::crafting::BotCraftingState;
use crate::states::idle::BotIdleState;
use crate::states::summon_portal::BotSummonPortalState;
use crate::states::tinkering::BotTinkeringState;

const EQUIP_ITEM_DELAY_MS: i64 = 300;
const DEQUIP_ITEM_DELAY_MS: i64 = 300;

/// The equip state.
#[derive(Debug)]
pub struct BotEquipItemsState {
    bundle: BundleRef,
    equipment: Vec<ObjectId>,
    current_equip_index: usize,
    moved_items: Vec<ObjectId>,
    equip_try_count: i32,
    last_equipped_item: ObjectId,
    has_dequipped_all_items: bool,
    last_thought: Option<i64>,
    last_equip_item_command: Option<i64>,
    requested_item_ids: Vec<ObjectId>,
}

/// The wanted set for an equip mode.
fn equipment_for(cx: &Ctx<'_>, mode: EquipMode) -> Vec<ObjectId> {
    let e = &cx.bot.config.v.equipment;
    match mode {
        EquipMode::Buff | EquipMode::SummonPortal => e.buffing.get().clone(),
        EquipMode::Tinker => e.tinkering.get().clone(),
        EquipMode::Craft => e.crafting.get().clone(),
        EquipMode::Idle | EquipMode::None => e.idle.get().clone(),
    }
}

impl BotEquipItemsState {
    /// `new BotEquipItemsState(itemBundle)`: the wanted set read now.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let mode = bundle.borrow().equip_mode();
        let equipment = equipment_for(cx, mode);
        Self {
            bundle,
            equipment,
            current_equip_index: 0,
            moved_items: Vec::new(),
            equip_try_count: 0,
            last_equipped_item: 0,
            has_dequipped_all_items: false,
            last_thought: None,
            last_equip_item_command: None,
            requested_item_ids: Vec::new(),
        }
    }

    fn get_equipment(&self, cx: &Ctx<'_>) -> Vec<ObjectId> {
        equipment_for(cx, self.bundle.borrow().equip_mode())
    }

    fn go_to_next_state(&self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let (craft, equip) = {
            let b = self.bundle.borrow();
            (b.craft_mode(), b.equip_mode())
        };
        let bundle = self.bundle.clone();
        let next: Box<dyn State> = if craft == CraftMode::CheckSkills {
            Box::new(BotCheckSkillsState::new(cx, bundle))
        } else {
            match equip {
                EquipMode::Buff => Box::new(BotBuffingState::new(cx, bundle)),
                EquipMode::SummonPortal => Box::new(BotSummonPortalState::new(cx, bundle)),
                EquipMode::Tinker => Box::new(BotTinkeringState::new(cx, bundle)),
                EquipMode::Craft => Box::new(BotCraftingState::new(cx, bundle)),
                EquipMode::Idle | EquipMode::None => Box::new(BotIdleState::new(cx)),
            }
        };
        machine.change_state(cx, next);
    }
}

impl State for BotEquipItemsState {
    fn name(&self) -> &'static str {
        "EquipItemsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let mode = self.bundle.borrow().equip_mode();
        cx.debug(&format!("Equipment mode is: {mode:?}"));
        let names: String = self.equipment.iter().map(|id| format!("{id}, ")).collect();
        cx.debug(&format!("Items to Equip: {names}"));
        if self.equipment.is_empty() {
            self.go_to_next_state(machine, cx);
            return;
        }
        self.current_equip_index = 0;
    }

    fn on_event(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        // Subscribed only when the set is not empty.
        if self.equipment.is_empty() {
            return;
        }
        let BotEvent::ObjectChanged {
            id,
            change: ObjectChange::StorageChange,
        } = event
        else {
            return;
        };
        let slot = cx
            .game
            .object(*id)
            .map_or(-1, |o| o.long(LongKey::Slot, -1));
        if !self.has_dequipped_all_items {
            if slot != -1 {
                self.moved_items.push(*id);
                self.equip_try_count = 0;
            }
        } else if !self.moved_items.contains(id) {
            self.moved_items.push(*id);
            self.last_equip_item_command = Some(cx.now - 100);
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if self.last_thought.is_some_and(|t| cx.now - t <= 50) {
            return;
        }
        self.last_thought = Some(cx.now);
        if self
            .last_equip_item_command
            .is_some_and(|t| cx.now - t > 5000)
        {
            self.current_equip_index += 1;
        }
        if cx.game.is_busy() {
            return;
        }
        if self.current_equip_index >= self.equipment.len() {
            self.go_to_next_state(machine, cx);
            return;
        }
        let me = cx.my_id();
        if !self.has_dequipped_all_items {
            let wanted = self.get_equipment(cx);
            for item in cx.game.inventory() {
                if wanted.contains(&item.id) {
                    if !self.moved_items.contains(&item.id) && item.long(LongKey::Slot, -1) == -1 {
                        self.moved_items.push(item.id);
                    }
                    continue;
                }
                if self.moved_items.contains(&item.id) {
                    continue;
                }
                let since = self
                    .last_equip_item_command
                    .map_or(i64::MAX, |t| cx.now - t);
                if self.last_equipped_item != item.id || since > DEQUIP_ITEM_DELAY_MS {
                    if item.long(LongKey::Slot, -1) == -1 {
                        if self.equip_try_count > 15 {
                            self.moved_items.push(item.id);
                        }
                        self.equip_try_count += 1;
                        self.last_equip_item_command = Some(cx.now);
                        self.last_equipped_item = item.id;
                        cx.game.move_item(item.id, me, 0, 0);
                        if !self.requested_item_ids.contains(&item.id) {
                            self.requested_item_ids.push(item.id);
                            cx.game.request_id(item.id);
                        }
                        return;
                    }
                } else {
                    return;
                }
            }
            self.has_dequipped_all_items = true;
        }
        let wanted = self.get_equipment(cx);
        let Some(item_id) = wanted.get(self.current_equip_index).copied() else {
            // The set shrank under the index (the original indexed out of
            // range and logged the exception).
            cx.exception("BotEquipItemsState.Think", "Index was out of range.");
            self.current_equip_index += 1;
            return;
        };
        let Some(object) = cx.game.object(item_id) else {
            cx.debug(&format!(
                "Could not find item with id ({item_id}), SKIPPING"
            ));
            self.current_equip_index += 1;
            return;
        };
        if self.moved_items.contains(&object.id) || object.long(LongKey::Slot, -1) == -1 {
            self.equip_try_count = 0;
            self.current_equip_index += 1;
        } else if self
            .last_equip_item_command
            .is_none_or(|t| cx.now - t > EQUIP_ITEM_DELAY_MS)
        {
            self.last_equip_item_command = Some(cx.now);
            self.last_equipped_item = object.id;
            self.equip_try_count += 1;
            cx.game.use_item(object.id);
            if !self.requested_item_ids.contains(&object.id) {
                self.requested_item_ids.push(object.id);
                cx.game.request_id(object.id);
            }
        }
    }
}

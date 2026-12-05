//! `BotCheckSkillsState` (§3.4, §4.10): tells the owner the bot's buffed
//! tinkering skills, then re-equips the idle set.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::fsm::{Machine, State};
use crate::game::skill;
use crate::states::equip::BotEquipItemsState;

/// The skills report.
#[derive(Debug)]
pub struct BotCheckSkillsState {
    bundle: BundleRef,
}

impl BotCheckSkillsState {
    /// `new BotCheckSkillsState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotCheckSkillsState {
    fn name(&self) -> &'static str {
        "BotCheckSkillsState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let weapon = cx.game.effective_skill(skill::WEAPON_TINKERING);
        let magic_item = cx.game.effective_skill(skill::MAGIC_ITEM_TINKERING);
        let armor = cx.game.effective_skill(skill::ARMOR_TINKERING);
        let item = cx.game.effective_skill(skill::ITEM_TINKERING);
        let owner = self.bundle.borrow().owner();
        cx.tell(
            &owner,
            &format!(
                "My current (buffed) tinkering skills: Weapon: {weapon}, MagicItem: {magic_item}, Armor: {armor}, Item: {item}"
            ),
        );
        {
            let mut b = self.bundle.borrow_mut();
            b.set_craft_mode(CraftMode::None);
            b.set_equip_mode(EquipMode::Idle);
        }
        let next = BotEquipItemsState::new(cx, self.bundle.clone());
        machine.change_state(cx, Box::new(next));
    }
}

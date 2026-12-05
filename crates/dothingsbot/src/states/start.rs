//! `BotStartState` (§3.4): routes a new job, all in `enter`.

use crate::bot::Ctx;
use crate::buffs;
use crate::bundle::{BundleRef, CraftMode, EquipMode};
use crate::fsm::{Machine, State};
use crate::spells;
use crate::states::equip::BotEquipItemsState;
use crate::states::infinites_choose_dye::BotInfinitesChooseDyeState;
use crate::states::infinites_rations::BotInfinitesRationsState;
use crate::states::summon_portal::BotSummonPortalState;
use crate::states::trading::BotTradingState;

/// The start state.
#[derive(Debug)]
pub struct BotStartState {
    bundle: BundleRef,
}

impl BotStartState {
    /// `new BotStartState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let _ = cx;
        Self { bundle }
    }
}

impl State for BotStartState {
    fn name(&self) -> &'static str {
        "BotStartState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let bundle = self.bundle.clone();
        let equip = |machine: &mut Machine, cx: &mut Ctx<'_>| {
            let next = BotEquipItemsState::new(cx, bundle.clone());
            machine.change_state(cx, Box::new(next));
        };
        if bundle.borrow().force_buff_mode() {
            {
                let mut b = bundle.borrow_mut();
                b.set_equip_mode(EquipMode::Buff);
                b.set_craft_mode(CraftMode::None);
            }
            equip(machine, cx);
            return;
        }
        if !bundle.borrow().has_owner() {
            {
                let mut b = bundle.borrow_mut();
                b.set_equip_mode(EquipMode::Buff);
                b.set_craft_mode(CraftMode::None);
            }
            equip(machine, cx);
            return;
        }
        bundle.borrow_mut().mark_as_active(cx);
        let (owner, mode, was_paused, portal) = {
            let b = bundle.borrow();
            (
                b.owner(),
                b.craft_mode(),
                b.was_paused,
                b.is_portal_craft_mode(),
            )
        };
        cx.bot.ui.show_character_stats = Some(owner.clone());
        if portal {
            if mode == CraftMode::PortalGem {
                let next = BotSummonPortalState::new(cx, bundle.clone());
                machine.change_state(cx, Box::new(next));
            } else {
                equip(machine, cx);
            }
            return;
        }
        let needs_buffs = |cx: &mut Ctx<'_>, profile: &str| {
            let families = buffs::bot_profile_families(cx, profile);
            spells::does_any_spell_need_refresh(cx, &families)
        };
        let buff_first = match mode {
            CraftMode::WeaponTinkering => needs_buffs(cx, "tinker"),
            CraftMode::Crafting => needs_buffs(cx, "crafting"),
            CraftMode::Buff => needs_buffs(cx, "buff"),
            _ => false,
        };
        if buff_first {
            if !was_paused {
                cx.tell(&owner, "One moment please, I need to buff.");
            }
            bundle.borrow_mut().set_equip_mode(EquipMode::Buff);
            equip(machine, cx);
            return;
        }
        match mode {
            CraftMode::InfiniteRations => {
                let next = BotInfinitesRationsState::new(cx, bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            CraftMode::InfiniteLeather => {
                let next = BotTradingState::new(cx, bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            CraftMode::InfiniteDye => {
                let next = BotInfinitesChooseDyeState::new(cx, bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            CraftMode::CheckSkills => {
                bundle.borrow_mut().set_equip_mode(EquipMode::Tinker);
                equip(machine, cx);
            }
            CraftMode::Buff => {
                bundle.borrow_mut().set_equip_mode(EquipMode::Buff);
                equip(machine, cx);
            }
            _ if was_paused => equip(machine, cx),
            _ => {
                bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
                let next = BotTradingState::new(cx, bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
        }
    }
}

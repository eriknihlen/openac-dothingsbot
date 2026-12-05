//! `BotIdleState` (§3.4): waits for jobs; re-equips the idle set after a
//! job (once the keep-equipment delay passes), walks back to the sticky
//! spot, faces the default heading, and every 60 s refreshes the idle
//! self-buffs.

use openac_plugin_compat::number;

use crate::bot::Ctx;
use crate::buffs;
use crate::bundle::{CraftMode, EquipMode, ItemBundle};
use crate::fsm::{Machine, State};
use crate::spells;
use crate::states::equip::BotEquipItemsState;
use crate::states::sticky::{self, BotStickyState};
use crate::util;

/// The idle state.
#[derive(Debug)]
pub struct BotIdleState {
    first_thought: i64,
    last_thought: Option<i64>,
    needs_to_equip: bool,
}

impl BotIdleState {
    /// `new BotIdleState()`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>) -> Self {
        Self {
            first_thought: cx.now,
            last_thought: None,
            needs_to_equip: false,
        }
    }
}

fn idle_equip(cx: &mut Ctx<'_>, equip: EquipMode) -> BotEquipItemsState {
    let mut bundle = ItemBundle::new();
    bundle.set_craft_mode(CraftMode::None);
    bundle.set_equip_mode(equip);
    BotEquipItemsState::new(cx, bundle.into_ref())
}

impl State for BotIdleState {
    fn name(&self) -> &'static str {
        "BotIdleState"
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        if *cx.bot.config.v.tinkering.keep_equipment_on_delay.get() > 0 {
            self.needs_to_equip = true;
        }
        let heading = f64::from(*cx.bot.config.v.bot.default_heading.get());
        cx.game.face_heading(heading);
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        // The tinker delay is used even after a craft job (as the original).
        let delay = i64::from(*cx.bot.config.v.tinkering.keep_equipment_on_delay.get()) * 1000;
        if cx.bot.needs_equipment_check
            && self.needs_to_equip
            && cx.now - self.first_thought > delay
        {
            self.needs_to_equip = false;
            cx.bot.needs_equipment_check = false;
            let next = idle_equip(cx, EquipMode::Idle);
            machine.change_state(cx, Box::new(next));
            return;
        }
        if self.last_thought.is_none_or(|t| cx.now - t > 5000) {
            self.last_thought = Some(cx.now);
            let distance = sticky::distance_to_sticky_spot(cx);
            let max = *cx.bot.config.v.bot.sticky_spot_max_distance.get();
            if *cx.bot.config.v.bot.enable_sticky_spot.get()
                && f64::from(distance) > max
                && distance < 100.0
            {
                let shown =
                    util::in_culture(number::format_f32(distance, "G7").unwrap_or_default());
                cx.echo(&format!(
                    "Bot has wandered {shown} (max {}). Switching to BotStickyState",
                    util::double_g(max)
                ));
                let next = BotStickyState::new(cx);
                machine.change_state(cx, Box::new(next));
                return;
            }
            let heading = f64::from(*cx.bot.config.v.bot.default_heading.get());
            cx.game.face_heading(heading);
            if machine
                .time("lastBuffCheck")
                .is_none_or(|t| cx.now - t > 60_000)
            {
                machine.set_time("lastBuffCheck", cx.now);
                let families = buffs::bot_profile_families(cx, "idle");
                if spells::does_any_spell_need_refresh(cx, &families) {
                    let next = idle_equip(cx, EquipMode::Buff);
                    machine.change_state(cx, Box::new(next));
                }
            }
        }
    }
}

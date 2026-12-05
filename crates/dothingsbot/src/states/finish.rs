//! `BotFinishState` (§3.4): closes a job. Its constructor saves and
//! unpauses the owner's data, saves the global stats, forgets the job,
//! asks for the idle re-equip, declines any open question and ends the
//! trade; `enter` warns about low components and goes idle (keeping the
//! job's equipment when a keep delay is set) or re-equips the idle set.

use crate::bot::Ctx;
use crate::bundle::{BundleRef, EquipMode};
use crate::components;
use crate::fsm::{Machine, State};
use crate::states::equip::BotEquipItemsState;
use crate::states::idle::BotIdleState;
use crate::stats;

/// The finish state.
#[derive(Debug)]
pub struct BotFinishState {
    bundle: BundleRef,
}

impl BotFinishState {
    /// `new BotFinishState(itemBundle)`, with the constructor's work.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        let (owned, paused) = {
            let b = bundle.borrow();
            (b.has_owner(), b.is_paused)
        };
        if owned {
            bundle.borrow_mut().save_player_data(cx);
        }
        if owned && !paused {
            bundle.borrow_mut().unpause(cx);
        }
        stats::save_global(cx);
        cx.bot.current_bundle = None;
        cx.bot.needs_equipment_check = true;
        cx.click_no();
        cx.game.trade_end();
        Self { bundle }
    }
}

impl State for BotFinishState {
    fn name(&self) -> &'static str {
        "BotFinishState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let after_job = *cx.bot.config.v.bot.announce_low_components_after_job.get();
        if components::is_low_on_comps(cx) && after_job {
            let warning = components::low_component_announcement(cx);
            cx.bot.chat.add_spam_to_chat_box(&format!("/s {warning}"));
        }
        let low = components::is_low_on_comps(cx);
        let shown = |b: bool| if b { "True" } else { "False" };
        cx.echo(&format!(
            "IsLowOnComps? {} and afterJob {}",
            shown(low),
            shown(after_job)
        ));
        let message = components::low_component_announcement(cx);
        cx.echo(&format!("LowMessage: {message}"));
        let (has_data, job_type) = {
            let b = self.bundle.borrow();
            (b.player_data.is_some(), b.job_type())
        };
        let tinker_keep = *cx.bot.config.v.tinkering.keep_equipment_on_delay.get();
        let craft_keep = *cx.bot.config.v.craft_bot.keep_equipment_on_delay.get();
        if (has_data && job_type == "tinker" && tinker_keep > 0)
            || (has_data && job_type == "craft" && craft_keep > 0)
        {
            let next = BotIdleState::new(cx);
            machine.change_state(cx, Box::new(next));
        } else {
            self.bundle.borrow_mut().set_equip_mode(EquipMode::Idle);
            let next = BotEquipItemsState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }
}

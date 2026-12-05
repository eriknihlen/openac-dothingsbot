//! `BotTinkering_ConfirmedState` (§4.2.4): accepts the craft question and
//! reads the result from chat:
//!
//! - `{me} successfully applies the {salvage} Salvage (workmanship {w})
//!   to the {item}.`: stats, the bag is gone; more salvage → after 200 ms
//!   try the next, else `Wooo! We did it!`.
//! - `{me} fails to apply … The target is destroyed.`: stats, `Ouch!`,
//!   bag and target gone, finished.
//!
//! Five seconds without either line cancels. The bot's name goes into the
//! patterns as it is, as the original built them.

use openac_plugin_compat::regex::{DotNetRegex, RegexOptions};

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::tinkering_cancelled::BotTinkeringCancelledState;
use crate::states::tinkering_finished::BotTinkeringFinishedState;
use crate::states::tinkering_try_success::{BotTinkeringTrySuccessState, MAX_IMBUE_CHANCE};
use crate::{stats, util};

/// `BotTinkering_ConfirmedState`.
#[derive(Debug)]
pub struct BotTinkeringConfirmedState {
    bundle: BundleRef,
    first_thought: i64,
    did_fail: bool,
    /// `CraftSuccess` and `CraftFailure` for the bot's name (subscribed
    /// from `enter`).
    patterns: Option<(Option<DotNetRegex>, Option<DotNetRegex>)>,
}

impl BotTinkeringConfirmedState {
    /// `new BotTinkering_ConfirmedState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            first_thought: cx.now,
            did_fail: false,
            patterns: None,
        }
    }

    fn on_chat(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, text: &str) {
        let Some((success, failure)) = &self.patterns else {
            return;
        };
        let full = self.bundle.borrow().success_chance_full_string.clone();
        cx.debug(&full);
        cx.debug(text);
        let line = text.trim();
        let found = |re: &Option<DotNetRegex>| {
            re.as_ref()
                .and_then(|r| r.find(line).ok().flatten())
                .map(|m| {
                    (
                        m.group("salvage").value.to_owned(),
                        m.group("workmanship").value.to_owned(),
                        m.group("item").value.to_owned(),
                    )
                })
        };
        let success = found(success);
        let failure = if success.is_none() {
            found(failure)
        } else {
            None
        };
        let (owner, chance, is_imbue) = {
            let b = self.bundle.borrow();
            (b.owner(), b.success_chance, b.is_imbue)
        };
        if let Some((salvage, workmanship, item)) = success {
            self.bundle.borrow_mut().tinker_count += 1;
            let imbues = self.bundle.borrow().imbue_salvages(cx).len();
            if chance >= MAX_IMBUE_CHANCE && is_imbue {
                stats::add_player_imbues_landed(cx, &owner, &salvage, 1);
            } else if imbues == 0 {
                stats::record_tinker_success(
                    cx,
                    &owner,
                    &format!("{salvage}(wk{workmanship})"),
                    chance,
                    &item,
                );
            }
            stats::add_player_salvage_bag_applied(cx, &owner, &salvage, 1);
            cx.debug(text);
            let used = self.bundle.borrow_mut().use_item_target(cx);
            self.bundle.borrow_mut().set_item_destroyed(cx, used);
            let left = self.bundle.borrow().has_items_left_to_work_on(cx);
            if left {
                let bundle = self.bundle.clone();
                machine.change_state_after(
                    cx.now,
                    200,
                    Box::new(move |cx| Box::new(BotTinkeringTrySuccessState::new(cx, bundle))),
                );
            } else {
                cx.tell(&owner, "Wooo! We did it!");
                let next = BotTinkeringFinishedState::new(cx, self.bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            return;
        }
        if let Some((salvage, workmanship, item)) = failure {
            let imbues = self.bundle.borrow().imbue_salvages(cx).len();
            cx.echo(&format!(
                "Failed. is: {}, max: {}, c: {imbues}",
                util::double_g(chance),
                util::double_g(MAX_IMBUE_CHANCE)
            ));
            if chance >= MAX_IMBUE_CHANCE && is_imbue {
                stats::add_player_imbues_failed(cx, &owner, &salvage, 1);
            } else if imbues == 0 {
                stats::record_tinker_failure(
                    cx,
                    &owner,
                    &format!("{salvage}(wk{workmanship})"),
                    chance,
                    &item,
                );
            }
            stats::add_player_salvage_bag_applied(cx, &owner, &salvage, 1);
            cx.tell(&owner, "Ouch!  Maybe next time we'll have better luck.");
            let used = self.bundle.borrow_mut().use_item_target(cx);
            self.bundle.borrow_mut().set_item_destroyed(cx, used);
            let target = self.bundle.borrow().use_item_on_target();
            self.bundle.borrow_mut().set_item_destroyed(cx, target);
            let next = BotTinkeringFinishedState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }
}

impl State for BotTinkeringConfirmedState {
    fn name(&self) -> &'static str {
        "BotTinkering_ConfirmedState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        let me = cx.my_name();
        let success = format!(
            r"^{me} successfully applies the (?<salvage>[\w\s\-]+) Salvage(\s?\(100\))?\s\(workmanship (?<workmanship>\d+\.\d+)\) to the (?<item>[\w\s\-]+)\.$"
        );
        let failure = format!(
            r"^{me} fails to apply the (?<salvage>[\w\s\-]+) Salvage(\s?\(100\))?\s\(workmanship (?<workmanship>\d+\.\d+)\) to the (?<item>[\w\s\-]+).\s?The target is destroyed\.$"
        );
        self.patterns = Some((
            DotNetRegex::new(&success, RegexOptions::NONE).ok(),
            DotNetRegex::new(&failure, RegexOptions::NONE).ok(),
        ));
        cx.click_yes();
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.patterns = None;
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if let BotEvent::Chat { text, .. } = event {
            self.on_chat(machine, cx, text);
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.first_thought > 5000 && !self.did_fail {
            self.did_fail = true;
            let owner = self.bundle.borrow().owner();
            cx.tell(
                &owner,
                "The tinkering request timed out, probably because something went wrong.",
            );
            let next = BotTinkeringCancelledState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }
}

//! `BotTinkering_TrySuccessState` (§4.2.4): applies the next salvage to
//! the target and reads the success chance from the server's craft
//! question (confirmation type 5). At 100 %, or at 38 % or more for a lone
//! imbue, it goes on without asking the customer; otherwise it asks.
//!
//! Kept as the original: the salvage is applied again every 2 s until the
//! question arrives; the maximum imbue chance is 38 with or without
//! Charmed Smith; the tinker tab's "skip at 100 %" setting is not read
//! (100 % always goes on).

use std::sync::LazyLock;

use openac_plugin_compat::number::{NumberStyles, parse_f64};
use openac_plugin_compat::regex::{DotNetRegex, RegexOptions};

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::{BotEvent, ObjectId};
use crate::states::tinkering_await_command::BotTinkeringAwaitCommandState;
use crate::states::tinkering_cancelled::BotTinkeringCancelledState;
use crate::states::tinkering_confirmed::BotTinkeringConfirmedState;
use crate::util;

/// The craft question's confirmation type (`CraftInteraction`).
pub const CRAFT_CONFIRMATION: i32 = 5;

/// The highest chance an imbue can have (`maxSuccess`, 38 with or without
/// the Charmed Smith augmentation).
pub const MAX_IMBUE_CHANCE: f64 = 38.0;

/// `Globals.PercentConfirmation`.
static PERCENT_CONFIRMATION: LazyLock<Option<DotNetRegex>> = LazyLock::new(|| {
    DotNetRegex::new(
        r"^You (determine that you )?(?<msg>have a (?<percent>.+)(%| percent) .*)",
        RegexOptions::NONE,
    )
    .ok()
});

/// A craft question's text read with `Globals.PercentConfirmation`: its
/// `msg` group and the chance (`double.TryParse` of `percent`, 0 when it
/// does not parse); none when the text does not match.
#[must_use]
pub fn parse_percent_confirmation(text: &str) -> Option<(String, f64)> {
    let re = PERCENT_CONFIRMATION.as_ref()?;
    let m = re.find(text).ok()??;
    let percent = parse_f64(
        m.group("percent").value,
        NumberStyles::FLOAT.union(NumberStyles::ALLOW_THOUSANDS),
    )
    .unwrap_or(0.0);
    Some((m.group("msg").value.to_owned(), percent))
}

/// `BotTinkering_TrySuccessState`.
#[derive(Debug)]
pub struct BotTinkeringTrySuccessState {
    bundle: BundleRef,
    use_item: ObjectId,
    target_item: ObjectId,
    requested_ids: Vec<ObjectId>,
    last_thought: Option<i64>,
    first_thought: i64,
    did_fail: bool,
    did_finish: bool,
}

impl BotTinkeringTrySuccessState {
    /// `new BotTinkering_TrySuccessState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            use_item: 0,
            target_item: 0,
            requested_ids: Vec::new(),
            last_thought: None,
            first_thought: cx.now,
            did_fail: false,
            did_finish: false,
        }
    }

    fn on_confirmation(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, text: &str) {
        let Some((msg, percent)) = parse_percent_confirmation(text) else {
            return;
        };
        let tool = cx.game.object(self.use_item);
        let target = cx.game.object(self.target_item);
        {
            let mut b = self.bundle.borrow_mut();
            b.success_chance_full_string = msg;
            b.success_chance = percent;
            if let (Some(tool), Some(target)) = (&tool, &target) {
                b.success_chance_full_string = format!(
                    "I have a {}% chance of using {} on {} (tink {})",
                    util::double_g(percent),
                    util::item_name(tool),
                    util::item_name(target),
                    b.tinker_count.wrapping_add(1)
                );
            }
        }
        let (imbues, salvages) = {
            let b = self.bundle.borrow();
            (b.imbue_salvages(cx).len(), b.salvages(cx).len())
        };
        self.did_finish = true;
        let bundle = self.bundle.clone();
        if percent >= 100.0 || (percent >= MAX_IMBUE_CHANCE && imbues == 1 && salvages == imbues) {
            let next = BotTinkeringConfirmedState::new(cx, bundle);
            machine.change_state(cx, Box::new(next));
        } else {
            let next = BotTinkeringAwaitCommandState::new(cx, bundle);
            machine.change_state(cx, Box::new(next));
        }
    }
}

impl State for BotTinkeringTrySuccessState {
    fn name(&self) -> &'static str {
        "BotTinkering_TrySuccessState"
    }

    fn bundle(&self) -> Option<BundleRef> {
        Some(self.bundle.clone())
    }

    fn enter(&mut self, _machine: &mut Machine, cx: &mut Ctx<'_>) {
        cx.click_no();
        let mut b = self.bundle.borrow_mut();
        b.set_item_targets(cx);
        self.use_item = b.use_item_target(cx);
        self.target_item = b.use_item_on_target();
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if self.did_finish {
            return;
        }
        if let BotEvent::ServerConfirmation(c) = event
            && c.kind == CRAFT_CONFIRMATION
        {
            self.on_confirmation(machine, cx, &c.text);
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.first_thought > 10_000 {
            if !self.did_fail {
                self.did_fail = true;
                let owner = self.bundle.borrow().owner();
                cx.tell(
                    &owner,
                    "The tinkering request timed out, probably because something went wrong.",
                );
                let next = BotTinkeringCancelledState::new(cx, self.bundle.clone());
                machine.change_state(cx, Box::new(next));
            }
            return;
        }
        if self.last_thought.is_some_and(|t| cx.now - t <= 2000) {
            return;
        }
        self.last_thought = Some(cx.now);
        let mut items_need_ids = false;
        let items = self.bundle.borrow().items();
        for id in items {
            let Some(o) = cx.game.object(id) else {
                // The original dereferenced the missing object.
                cx.exception(
                    "BotTinkering_TrySuccessState.Think",
                    "Object reference not set to an instance of an object.",
                );
                return;
            };
            if !o.has_id_data && !self.requested_ids.contains(&o.id) {
                items_need_ids = true;
                self.requested_ids.push(o.id);
                cx.game.request_id(o.id);
            }
        }
        if items_need_ids || cx.game.is_busy() {
            return;
        }
        // `hasDoneCrafting` is never set: applied again every pass.
        cx.game.apply_item(self.use_item, self.target_item);
    }
}

//! `BotInfinites_ChooseDyeState` (§4.5.3): with one dye, says which and
//! goes to trade; with several, lists them and waits 30 s for a colour
//! word (`argenory`/`white`, …) or `cancel` (from anyone, as the
//! original).
//!
//! Kept as the original: choosing a dye the bot does not have says which
//! it has and then goes ahead with the chosen one anyway; it carries no
//! job for the machine (`GetItemBundle` answered null).

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::finish::BotFinishState;
use crate::states::trading::BotTradingState;
use crate::util;

/// The colour words and the dye each picks (its capitalized colour).
const DYES: [(&[&str], &str); 10] = [
    (&["argenory", "white"], "Argenory"),
    (&["berimphur", "yellow"], "Berimphur"),
    (&["botched"], "Botched"),
    (&["colban", "darkblue"], "Colban"),
    (&["hennacin", "red"], "Hennacin"),
    (&["lapyan", "blue"], "Lapyan"),
    (&["minalim", "green"], "Minalim"),
    (&["relanim", "purple"], "Relanim"),
    (&["thananim", "black"], "Thananim"),
    (&["verdalim", "darkgreen"], "Verdalim"),
];

/// `BotInfinites_ChooseDyeState`.
#[derive(Debug)]
pub struct BotInfinitesChooseDyeState {
    bundle: BundleRef,
    last_thought: i64,
    start_time: i64,
    /// Subscribed to commands (only when there was a choice to make).
    listening: bool,
}

impl BotInfinitesChooseDyeState {
    /// `new BotInfinites_ChooseDyeState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            bundle,
            last_thought: cx.now,
            start_time: cx.now,
            listening: false,
        }
    }

    /// `{color} ({friendly})` for each dye the bot has, joined `, `.
    fn colors(cx: &mut Ctx<'_>) -> String {
        let dyes = cx.bot.config.infinite_dye_colors(cx.game);
        dyes.iter()
            .map(|c| format!("{c} ({})", util::friendly_dye_color(c)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl State for BotInfinitesChooseDyeState {
    fn name(&self) -> &'static str {
        "BotInfinites_ChooseDyeState"
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        let owner = self.bundle.borrow().owner();
        let dyes = cx.bot.config.infinite_dye_colors(cx.game);
        if dyes.len() == 1 {
            cx.tell(
                &owner,
                &format!(
                    "I will dye your items with {} ({})",
                    dyes[0],
                    util::friendly_dye_color(&dyes[0])
                ),
            );
            let next = BotTradingState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
            return;
        }
        let colors = Self::colors(cx);
        cx.tell(
            &owner,
            &format!(
                "I have the following colors available, please /t me with the name of a color: {colors}"
            ),
        );
        self.listening = true;
    }

    fn exit(&mut self, _machine: &mut Machine, _cx: &mut Ctx<'_>) {
        self.listening = false;
    }

    fn on_event(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>, event: &BotEvent) {
        if !self.listening {
            return;
        }
        let BotEvent::Command(command) = event else {
            return;
        };
        let owner = self.bundle.borrow().owner();
        let colors = Self::colors(cx);
        let word = command.command.as_str();
        if let Some((_, color)) = DYES.iter().find(|(words, _)| words.contains(&word)) {
            let name = format!("Perennial {color} Dye");
            if !cx.bot.config.has_infinite_dye(cx.game, &name) {
                cx.tell(
                    &owner,
                    &format!("I only have the following dyes: {colors}."),
                );
            }
            self.bundle.borrow_mut().set_infinite_dye(&name);
            cx.tell(
                &owner,
                &format!(
                    "I will use the {color} ({}) dye.",
                    util::friendly_dye_color(color)
                ),
            );
            let next = BotTradingState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        } else if word == "cancel" {
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        } else {
            cx.tell(
                &owner,
                &format!("Invalid color. I have the following dyes: {colors}."),
            );
        }
    }

    fn think(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        if cx.now - self.last_thought <= 1000 {
            return;
        }
        self.last_thought = cx.now;
        if cx.now - self.start_time > 30_000 {
            let owner = self.bundle.borrow().owner();
            cx.tell(&owner, "Timed out. Please start over.");
            let next = BotFinishState::new(cx, self.bundle.clone());
            machine.change_state(cx, Box::new(next));
        }
    }
}

//! `BotInfinites_LeatherState` (§4.5.2): applies the bot's Infinite
//! Leather to each traded item, then gives them back. A line starting
//! `You apply` ends an application; 5 s without one (or 60 s in all) times
//! out.
//!
//! As the original, it carries no job for the machine (`GetItemBundle`
//! answered null).

use crate::bot::Ctx;
use crate::bundle::BundleRef;
use crate::fsm::{Machine, State};
use crate::game::BotEvent;
use crate::states::infinites_apply_dye::Applier;

/// `BotInfinites_LeatherState`.
#[derive(Debug)]
pub struct BotInfinitesLeatherState {
    applier: Applier,
}

impl BotInfinitesLeatherState {
    /// `new BotInfinites_LeatherState(itemBundle)`.
    #[must_use]
    pub fn new(cx: &mut Ctx<'_>, bundle: BundleRef) -> Self {
        Self {
            applier: Applier::new(cx, bundle),
        }
    }
}

impl State for BotInfinitesLeatherState {
    fn name(&self) -> &'static str {
        "BotInfinites_LeatherState"
    }

    fn enter(&mut self, machine: &mut Machine, cx: &mut Ctx<'_>) {
        self.applier.enter(
            machine,
            cx,
            Some("Infinite Leather"),
            "Error: Unable to find Infinite Leather.",
            "Ok, applying some leather.",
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
            .think(machine, cx, "Timed out. I was unable to apply the leather.");
    }
}

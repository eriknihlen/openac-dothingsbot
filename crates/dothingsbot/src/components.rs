//! The components the bot tracks and the low-component warnings
//! (`Lib/ComponentManager.cs`, §4.9).
//!
//! Slice B1 owns this file; slice A wrote it because the finish state,
//! the announcements and the `comps` command need it.

use crate::bot::Ctx;
use crate::util;

/// A tracked component: name, UI icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Component {
    /// Its item name.
    pub name: &'static str,
    /// Its icon.
    pub icon: i32,
}

impl Component {
    /// Its warning-level setting's key: `{Name without spaces}LowCount`.
    #[must_use]
    pub fn config_key(&self) -> String {
        format!("{}LowCount", self.name.replace(' ', ""))
    }

    /// `LowWarningAmount`.
    #[must_use]
    pub fn low_warning_amount(&self, cx: &Ctx<'_>) -> i32 {
        cx.bot
            .config
            .component_low_warning_level(&self.config_key())
    }

    /// `Count`: the stack sizes of every inventory object so named.
    pub fn count(&self, cx: &mut Ctx<'_>) -> i32 {
        util::get_item_count(cx.game, self.name)
    }

    /// `IsLow`: a warning level that is not 0, and no more than it left.
    pub fn is_low(&self, cx: &mut Ctx<'_>) -> bool {
        let level = self.low_warning_amount(cx);
        level != 0 && self.count(cx) <= level
    }
}

/// The tracked components, in order.
pub const TRACKED: [Component; 9] = [
    Component {
        name: "Prismatic Taper",
        icon: 9770,
    },
    Component {
        name: "Mana Scarab",
        icon: 26533,
    },
    Component {
        name: "Platinum Scarab",
        icon: 8033,
    },
    Component {
        name: "Pyreal Scarab",
        icon: 5096,
    },
    Component {
        name: "Gold Scarab",
        icon: 5093,
    },
    Component {
        name: "Silver Scarab",
        icon: 5097,
    },
    Component {
        name: "Copper Scarab",
        icon: 5092,
    },
    Component {
        name: "Iron Scarab",
        icon: 5094,
    },
    Component {
        name: "Lead Scarab",
        icon: 5095,
    },
];

fn gem_names(cx: &mut Ctx<'_>) -> Vec<String> {
    match cx.bot.config.unique_gem_names() {
        Ok(names) => names,
        Err(e) => {
            cx.exception("Config.Portals.GetUniqueGemNames", &e);
            Vec::new()
        }
    }
}

/// `ComponentManager.IsLowOnComps`: a tracked component low, or a portal
/// gem at or below `PortalGemLowCount` (0 counts: "warn when none").
pub fn is_low_on_comps(cx: &mut Ctx<'_>) -> bool {
    for c in TRACKED {
        if c.is_low(cx) {
            return true;
        }
    }
    let min = *cx.bot.config.v.portals.portal_gem_low_count.get();
    for gem in gem_names(cx) {
        if min >= 0 && util::get_item_count(cx.game, &gem) <= min {
            return true;
        }
    }
    false
}

/// `ComponentManager.LowComponentAnnouncement`.
pub fn low_component_announcement(cx: &mut Ctx<'_>) -> String {
    let mut low = Vec::new();
    let mut empty = Vec::new();
    for c in TRACKED {
        if c.low_warning_amount(cx) == 0 {
            continue;
        }
        if c.count(cx) == 0 {
            empty.push(format!("{}s", c.name));
        } else if c.is_low(cx) {
            low.push(format!("{}s", c.name));
        }
    }
    let min = *cx.bot.config.v.portals.portal_gem_low_count.get();
    for gem in gem_names(cx) {
        if min <= 0 {
            continue;
        }
        let count = util::get_item_count(cx.game, &gem);
        if count == 0 {
            empty.push(format!("{gem}s"));
        } else if count <= min {
            low.push(format!("{gem}s"));
        }
    }
    let low_text = low.join(", ");
    let empty_text = empty.join(", ");
    if !empty.is_empty() && !low.is_empty() {
        format!("I am out of: {empty_text}. I am running low on: {low_text}")
    } else if !empty.is_empty() {
        format!("I am out of: {empty_text}")
    } else if !low.is_empty() {
        format!("I am running low on: {low_text}")
    } else {
        String::new()
    }
}

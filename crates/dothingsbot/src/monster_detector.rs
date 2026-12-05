//! The dangerous-monster logoff (`Lib/DangerousMonsterDetector.cs`,
//! §4.14): every 5 s, the nearest non-pet monster within
//! `DangerousMonsterLogoffDistance` metres and not listed harmless makes
//! the bot say why and log out.
//!
//! Kept from the original: the say is only queued, and the logout comes
//! at once, so it is most likely never sent (§9 27); a distance of 0 only
//! catches a monster at exactly 0 m; nothing 1000 m or farther counts.

use crate::bot::Ctx;
use crate::game::ObjectClass;
use crate::util;

/// How often it looks (`:13`).
const THINK_INTERVAL_MS: i64 = 5000;

/// The check's clock.
#[derive(Debug, Default)]
pub struct MonsterDetector {
    /// When it last looked; set by the first call, as the original's
    /// static field was at its first use.
    last_think: Option<i64>,
}

/// `DangerousMonsterDetector.Think`, every bot tick while running.
pub fn think(cx: &mut Ctx<'_>) {
    let last = *cx.bot.monster_detector.last_think.get_or_insert(cx.now);
    if cx.now - last <= THINK_INTERVAL_MS {
        return;
    }
    cx.bot.monster_detector.last_think = Some(cx.now);
    let max = f64::from(*cx.bot.config.v.bot.dangerous_monster_logoff_distance.get());
    let harmless = cx.bot.config.v.bot.harmless_monster_weenies.get().clone();
    let me = cx.my_id();
    let mut nearest: Option<(String, f64)> = None;
    let mut shortest = 1000.0;
    for o in cx.game.objects() {
        if o.object_class != ObjectClass::Monster || util::is_combat_pet(Some(&o)) {
            continue;
        }
        // An object the client cannot place has no distance.
        let Some(distance) = cx.game.distance(me, o.id) else {
            continue;
        };
        if distance <= max && !harmless.contains(&o.weenie_class_id) && distance < shortest {
            shortest = distance;
            nearest = Some((o.name.clone(), distance));
        }
    }
    if let Some((name, distance)) = nearest {
        cx.say(&format!(
            "I'm logging off because a dangerous {name} is {}m away! -b-",
            util::double_g(util::round_digits(distance, 2))
        ));
        cx.game.logout();
    }
}

//! Stat announcements (`Stats/StatAnnouncements.cs`, §4.11.4): one random
//! brag from the global and session stats, or none before any customer.

use openac_plugin_compat::DotNetRandom;

use crate::bot::Ctx;
use crate::stats;
use crate::util;

/// `StatAnnouncements.GetRandom`: none when `users/` holds no player file.
pub fn random(cx: &mut Ctx<'_>) -> Option<String> {
    let players = stats::total_players_served(cx);
    if players == 0 {
        return None;
    }
    let mut messages = Vec::new();
    let global_uptime = util::friendly_time_secs(cx.bot.stats.global.uptime, false);
    let session = stats::session_uptime(cx);

    if cx.bot.stats.total_burned_components() > 5 {
        let mut lowest = u64::MAX;
        let mut lowest_key: Option<String> = None;
        let burned: Vec<(String, i32)> = cx
            .bot
            .stats
            .burned_components
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        for (component, count) in &burned {
            let per = u64::try_from(*count).ok().filter(|c| *c > 0);
            let average = per.map_or(0, |c| session / c);
            let have = u64::try_from(util::get_item_count(cx.game, component)).unwrap_or(0);
            let predicted = average.wrapping_mul(have);
            if predicted < lowest {
                lowest = predicted;
                lowest_key = Some(component.clone());
            }
        }
        if let Some(key) = lowest_key {
            let have = util::get_item_count(cx.game, &key);
            let burned_count = cx
                .bot
                .stats
                .burned_components
                .get(&key)
                .copied()
                .unwrap_or(0);
            messages.push(format!(
                "I have burned {} {}s (out of {}) in {}. I will run out in {}.",
                burned_count,
                key,
                u64::try_from(have).unwrap_or(0),
                util::friendly_time_secs(session, false),
                util::friendly_time_secs(lowest, false)
            ));
        }
    }

    let g = cx.bot.stats.global.clone();
    messages.push(format!(
        "I have served {} total commands from {} unique characters over {}.",
        g.commands_issued.total(),
        players,
        global_uptime
    ));
    if g.player_buffs_casted > 0 {
        messages.push(format!(
            "I have spent {} casting {} buffs on others.  I fizzled {} times and burned {} components.",
            util::friendly_time_secs(g.time_spent_buffing, false),
            g.player_buffs_casted,
            g.fizzles,
            g.burned_components.total()
        ));
    }
    if g.portals_summoned.total() > 0 {
        messages.push(format!(
            "I have summoned a total of {} portals over {}.",
            g.portals_summoned.total(),
            global_uptime
        ));
    }
    if g.salvage_bags_used.total() > 0 {
        messages.push(format!(
            "I have used {} total bags of salvage, {} of those were imbues. I landed imbues {}% overall.",
            g.salvage_bags_used.total(),
            g.total_imbue_attempts(),
            util::double_g(g.overall_imbue_percentage())
        ));
        if g.highest_failed_tinker_chance > 0.0 {
            messages.push(format!(
                "My highest failed tinker chance was {} when I applied {}",
                util::double_g(g.highest_failed_tinker_chance),
                g.highest_failed_tinker_chance_description
            ));
        }
        if g.lowest_successful_tinker_chance < 100.0 {
            messages.push(format!(
                "My lowest successful tinker chance was {} when I applied {}",
                util::double_g(g.lowest_successful_tinker_chance),
                g.lowest_successful_tinker_chance_description
            ));
        }
    }
    // `new Random()` on every call.
    #[allow(clippy::cast_possible_truncation)]
    let mut rng = DotNetRandom::new(cx.game.random_seed() as i32);
    let count = i32::try_from(messages.len()).unwrap_or(i32::MAX);
    let pick = usize::try_from(rng.next_range(0, count)).unwrap_or(0);
    messages.get(pick).cloned()
}

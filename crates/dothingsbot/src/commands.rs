//! The customer commands (§2.2, §2.3, §2.7), the job queue and `queue.xml`
//! (§3.3, §6.5), `whereto` (§4.4.4) and the operator's `/dtb` commands
//! (§2.5): DoThingsBot's `ProcessCommand`, `AddToQueue`, `SaveQueue`,
//! `LoadQueue`, `RespondToWhereTo`, `PrintHelpMessage` and `PluginCore`'s
//! command-line handler.

use crate::bot::{Ctx, Shared};
use crate::bundle::{CraftMode, EquipMode, ItemBundle};
use crate::components;
use crate::fsm::Machine;
use crate::game::{ChatCommand, ObjectClass, Root};
use crate::recipes;
use crate::states::start::BotStartState;
use crate::states::trading::BotTradingState;
use crate::stats;
use crate::storage;
use crate::util;
use crate::xml::{self, Document};

/// The operator's verb.
pub const VERB: &str = "dtb";

/// The verb's description (the client's command help).
pub const VERB_DESCRIPTION: &str =
    "DoThingsBot: start, stop, forcebuff, buff [name] [with profiles]";

/// One queued job (`DoThingsBot.PlayerCommand`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCommand {
    /// Who asked.
    pub player_name: String,
    /// The command text to replay (`tinker`, `heavy banes`, …).
    pub command: String,
}

impl PlayerCommand {
    /// A queue entry.
    #[must_use]
    pub fn new(player: &str, command: &str) -> Self {
        Self {
            player_name: player.to_owned(),
            command: command.to_owned(),
        }
    }
}

/// The version `about` reports.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `ProcessCommand(e, skipQueue)`. An exception inside the original (a
/// malformed portal gem entry, a null recipe name) ended the handler; here
/// it is logged. Returns whether it did (the queue's dispatch then ends
/// the tick, as the exception ended the original's `Think`).
pub fn process_command(
    machine: &mut Machine,
    cx: &mut Ctx<'_>,
    e: &ChatCommand,
    skip_queue: bool,
) -> bool {
    if let Err(error) = process(machine, cx, e, skip_queue) {
        cx.exception("DoThingsBot.ProcessCommand", &error);
        return true;
    }
    false
}

fn idle_or_replayed(machine: &Machine, skip_queue: bool) -> bool {
    machine.is_or_will_be_in_state("BotIdleState") || skip_queue
}

/// Builds the job, makes it current, counts the command, starts it.
fn start_job(
    machine: &mut Machine,
    cx: &mut Ctx<'_>,
    player: &str,
    command: &str,
    setup: impl FnOnce(&mut ItemBundle),
) {
    let mut bundle = ItemBundle::for_player(cx, player);
    setup(&mut bundle);
    let bundle = bundle.into_ref();
    cx.bot.current_bundle = Some(bundle.clone());
    stats::add_player_command_issued(cx, player, command);
    let start = BotStartState::new(cx, bundle);
    machine.change_state(cx, Box::new(start));
}

#[allow(clippy::too_many_lines)]
fn process(
    machine: &mut Machine,
    cx: &mut Ctx<'_>,
    e: &ChatCommand,
    skip_queue: bool,
) -> Result<(), String> {
    if !machine.is_running() {
        return Ok(());
    }
    let args = e.arguments.clone().unwrap_or_default();
    cx.echo(&format!("cnd:{} p:{} a:{}", e.command, e.player_name, args));
    if cx.bot.current_bundle.is_some() && !cx.bot.queue.is_empty() {
        cx.bot.current_bundle = None;
    }
    if e.command.is_empty() {
        return Ok(());
    }
    let player = e.player_name.as_str();
    let v = &cx.bot.config.v;
    let craft_enabled = *v.craft_bot.enabled.get();
    let portals_enabled = *v.portals.enabled.get();
    match e.command.as_str() {
        "help" => {
            stats::add_player_command_issued(cx, player, &e.command);
            print_help_message(cx, player, e.arguments.as_deref());
        }
        "about" | "version" => {
            stats::add_player_command_issued(cx, player, &e.command);
            cx.tell(
                player,
                &format!(
                    "I'm a Bot running DoThingsBot v{VERSION}. - Download the plugin yourself at https://gitlab.com/trevis/dothingsbot ."
                ),
            );
        }
        "reset" => {
            if !*cx.bot.config.v.bot.enable_reset_command.get() {
                cx.tell(player, "My reset command is disabled, sorry!");
                return Ok(());
            }
            stats::add_player_command_issued(cx, player, &e.command);
            cx.say("I am restarting.");
            crate::bot::stop(machine, cx);
            cx.game.request_close();
        }
        "recipe" => {
            if !craft_enabled {
                cx.tell(
                    player,
                    "My crafting bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            stats::add_player_command_issued(cx, player, &e.command);
            let found = recipes::find_by_name(&cx.bot.recipes, e.arguments.as_deref())?.cloned();
            match found {
                None => cx.tell(
                    player,
                    &format!("Unable to find a recipe with the name '{args}'"),
                ),
                Some(recipe) => {
                    let summary = recipe.summary(cx);
                    cx.tell(player, &summary);
                }
            }
        }
        "tool" => {
            if !craft_enabled {
                cx.tell(
                    player,
                    "My crafting bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            stats::add_player_command_issued(cx, player, &e.command);
            let location = recipes::tool_location(cx, e.arguments.as_deref());
            if location.is_empty() {
                cx.tell(
                    player,
                    &format!("Unable to find a tool with the name '{args}'"),
                );
            } else {
                cx.tell(player, &format!("{args} {location}"));
            }
        }
        "recipes" => {
            if !craft_enabled {
                cx.tell(
                    player,
                    "My crafting bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            stats::add_player_command_issued(cx, player, &e.command);
            let mut names: Vec<String> = cx
                .bot
                .recipes
                .recipes
                .iter()
                .map(|r| r.name.clone())
                .collect();
            let mut message = format!("I can make {} recipes: ", names.len());
            // List<string>.Sort(): the culture's string order.
            names.sort_by(|a, b| openac_plugin_compat::text::collation::compare(a, b));
            for name in &names {
                if utf16_len(&message) + utf16_len(name) + 2 > 230 {
                    cx.tell(player, &message);
                    message.clear();
                }
                message.push_str(&format!("{name}, "));
            }
            if !message.is_empty() {
                cx.tell(player, &message);
            }
            cx.tell(
                player,
                "For more information about a recipe, tell me 'recipe Wedding Cake'",
            );
        }
        "message" => {
            stats::add_player_command_issued(cx, player, &e.command);
        }
        "forcebuff" => {
            if idle_or_replayed(machine, skip_queue) && player == cx.my_name() {
                let mut bundle = ItemBundle::new();
                bundle.set_force_buff_mode(true);
                stats::add_player_command_issued(cx, player, &e.command);
                let start = BotStartState::new(cx, bundle.into_ref());
                machine.change_state(cx, Box::new(start));
            }
        }
        "skills" => {
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_equip_mode(EquipMode::Tinker);
                    b.set_craft_mode(CraftMode::CheckSkills);
                });
            } else {
                add_to_queue(machine, cx, player, "skills", false);
            }
        }
        "whereto" => {
            if !portals_enabled {
                cx.tell(
                    player,
                    "My portal bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            respond_to_where_to_checked(cx, player, &args)?;
        }
        "remove" => {
            stats::add_player_command_issued(cx, player, &e.command);
            remove_from_queue(cx, player);
        }
        "primary" | "secondary" => {
            if !portals_enabled {
                cx.tell(
                    player,
                    "My portal bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            let mode = if e.command == "primary" {
                CraftMode::PrimaryPortal
            } else {
                CraftMode::SecondaryPortal
            };
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_equip_mode(EquipMode::SummonPortal);
                    b.set_craft_mode(mode);
                });
            } else {
                add_to_queue(machine, cx, player, &e.command, false);
            }
        }
        "tinker" => {
            if !*cx.bot.config.v.tinkering.enabled.get() {
                cx.tell(
                    player,
                    "My tinker bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_craft_mode(CraftMode::WeaponTinkering);
                });
            } else {
                add_to_queue(machine, cx, player, "tinker", false);
            }
        }
        "craft" => {
            if !craft_enabled {
                cx.tell(
                    player,
                    "My crafting bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_craft_mode(CraftMode::Crafting);
                });
            } else {
                add_to_queue(machine, cx, player, "craft", false);
            }
        }
        "lostitems" => {
            if idle_or_replayed(machine, skip_queue) {
                let bundle = ItemBundle::for_player(cx, player).into_ref();
                cx.bot.current_bundle = Some(bundle.clone());
                stats::add_player_command_issued(cx, player, &e.command);
                let stolen = bundle.borrow().stolen_items(cx);
                if stolen.is_empty() {
                    let owner = bundle.borrow().owner();
                    cx.tell(
                        &owner,
                        "I don't think I have any of your items.  If you think this is an error, leave me a message.",
                    );
                } else {
                    bundle.borrow_mut().set_craft_mode(CraftMode::GiveBackItems);
                    let trading = BotTradingState::new(cx, bundle);
                    machine.change_state(cx, Box::new(trading));
                }
            } else {
                add_to_queue(machine, cx, player, "lostitems", false);
            }
        }
        "go" | "cancel" => {}
        "stats" => {
            stats::add_player_command_issued(cx, player, &e.command);
            let message = if !args.is_empty() && args.trim() == "global" {
                stats::global_stats_message(cx)
            } else {
                stats::character_stats_message(cx, player)
            };
            cx.tell(player, &message);
        }
        "comps" => {
            let mut parts = Vec::new();
            for c in components::TRACKED {
                let count = c.count(cx);
                parts.push(format!("{}: {}", c.name, count));
            }
            for gem in cx.bot.config.unique_gem_names()? {
                let count = util::get_item_count(cx.game, &gem);
                parts.push(format!("{gem}: {count}"));
            }
            cx.tell(
                player,
                &format!("My component levels: {}", parts.join(", ")),
            );
        }
        "profiles" => {
            if !*cx.bot.config.v.buff_bot.enabled.get() {
                cx.tell(
                    player,
                    "My buff bot functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            stats::add_player_command_issued(cx, player, &e.command);
            let names = cx.bot.buffs.listed_profile_names();
            let mut message = format!("I support these buff profiles: {}.", names.join(", "));
            if *cx.bot.config.v.buff_bot.enable_single_buffs.get() {
                message.push_str(" Singles spells like 'focus warmagic' are also supported.");
            }
            cx.echo(&message);
            cx.tell(player, &message);
            if *cx.bot.config.v.buff_bot.enable_tree_stats_buffs.get() {
                cx.tell(
                    player,
                    "You can tell me 'buff' and I will buff you based on your TreeStats profile.",
                );
            }
        }
        "buff" => {
            if !*cx.bot.config.v.buff_bot.enable_tree_stats_buffs.get() {
                cx.tell(
                    player,
                    "My TreeStats buffing profile functionality is currently disabled, sorry!",
                );
                return Ok(());
            }
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_craft_mode(CraftMode::Buff);
                    b.set_equip_mode(EquipMode::Buff);
                    b.set_buff_profiles("treestats");
                });
            } else {
                add_to_queue(machine, cx, player, "buff", false);
            }
        }
        "rations" | "leather" | "dye" => {
            let (has, refusal, mode) = match e.command.as_str() {
                "rations" => (
                    cx.bot.config.has_infinite_rations(cx.game),
                    "Sorry, I don't have any infinite rations.",
                    CraftMode::InfiniteRations,
                ),
                "leather" => (
                    cx.bot.config.has_infinite_leather(cx.game),
                    "Sorry, I don't have any infinite leather.",
                    CraftMode::InfiniteLeather,
                ),
                // The original answers a missing dye with the leather line.
                _ => (
                    cx.bot.config.has_infinite_dyes(cx.game),
                    "Sorry, I don't have any infinite leather.",
                    CraftMode::InfiniteDye,
                ),
            };
            if !has {
                cx.tell(player, refusal);
                return Ok(());
            }
            if idle_or_replayed(machine, skip_queue) {
                start_job(machine, cx, player, &e.command, |b| {
                    b.set_craft_mode(mode);
                    b.set_equip_mode(EquipMode::Idle);
                });
            } else {
                add_to_queue(machine, cx, player, &e.command, false);
            }
        }
        _ => return process_other(machine, cx, e, skip_queue),
    }
    Ok(())
}

/// The `default:` branch: buff profiles, portal extra commands, portal gem
/// commands, then the unknown-command reply.
fn process_other(
    machine: &mut Machine,
    cx: &mut Ctx<'_>,
    e: &ChatCommand,
    skip_queue: bool,
) -> Result<(), String> {
    let player = e.player_name.as_str();
    let all_profiles = cx.bot.buffs.all_profile_commands();
    if all_profiles.contains(&e.command) {
        if !*cx.bot.config.v.buff_bot.enabled.get() {
            cx.tell(
                player,
                "My Buff Bot functionality is currently disabled, sorry!",
            );
            return Ok(());
        }
        let mut commands = e.command.clone();
        if let Some(a) = e.arguments.as_deref().filter(|a| !a.is_empty()) {
            commands.push(' ');
            commands.push_str(a);
        }
        if idle_or_replayed(machine, skip_queue) {
            let mut bundle = ItemBundle::for_player(cx, player);
            bundle.set_craft_mode(CraftMode::Buff);
            bundle.set_equip_mode(EquipMode::Buff);
            bundle.set_buff_profiles(&commands);
            let bundle = bundle.into_ref();
            cx.bot.current_bundle = Some(bundle.clone());
            for word in commands.split(' ') {
                if all_profiles.iter().any(|p| p == word) {
                    stats::add_player_command_issued(cx, player, word);
                }
            }
            let start = BotStartState::new(cx, bundle);
            machine.change_state(cx, Box::new(start));
        } else {
            add_to_queue(machine, cx, player, &commands, false);
        }
        return Ok(());
    }

    let primary_extra = cx
        .bot
        .config
        .v
        .portals
        .primary_portal_extra_command
        .get()
        .clone();
    let secondary_extra = cx
        .bot
        .config
        .v
        .portals
        .secondary_portal_extra_command
        .get()
        .clone();
    if e.command == primary_extra || e.command == secondary_extra {
        if !*cx.bot.config.v.portals.enabled.get() {
            cx.tell(
                player,
                "My portal bot functionality is currently disabled, sorry!",
            );
            return Ok(());
        }
        if idle_or_replayed(machine, skip_queue) {
            let mode = if e.command == primary_extra {
                CraftMode::PrimaryPortal
            } else {
                CraftMode::SecondaryPortal
            };
            start_job(machine, cx, player, &e.command, |b| {
                b.set_equip_mode(EquipMode::SummonPortal);
                b.set_craft_mode(mode);
            });
        } else {
            add_to_queue(machine, cx, player, &e.command, false);
        }
        return Ok(());
    }

    if cx
        .bot
        .config
        .portal_gem_commands()?
        .iter()
        .any(|(k, _)| *k == e.command)
    {
        if !*cx.bot.config.v.portals.enabled.get() {
            cx.tell(
                player,
                "My Portal Bot functionality is currently disabled, sorry!",
            );
            return Ok(());
        }
        if idle_or_replayed(machine, skip_queue) {
            let command = e.command.clone();
            start_job(machine, cx, player, &e.command, |b| {
                b.set_equip_mode(EquipMode::Idle);
                b.set_craft_mode(CraftMode::PortalGem);
                b.set_portal_command(&command);
            });
        } else {
            add_to_queue(machine, cx, player, &e.command, false);
        }
        return Ok(());
    }

    if *cx.bot.config.v.bot.respond_to_unknown_commands.get() {
        let owns_running_job = cx
            .bot
            .current_bundle
            .as_ref()
            .is_some_and(|b| b.try_borrow().is_ok_and(|b| b.owner() == player));
        if !machine.is_or_will_be_in_state("BotIdleState") && owns_running_job {
            return Ok(());
        }
        cx.tell(
            player,
            "Sorry, I'm a bot and do not understand that command.  Please tell me \"help\" for a list of available commands.",
        );
    }
    Ok(())
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `PrintHelpMessage` (§2.7): the topic matched exactly.
pub fn print_help_message(cx: &mut Ctx<'_>, player: &str, topic: Option<&str>) {
    let me = cx.my_name();
    let reply = match topic.unwrap_or_default() {
        "tinker" => "tinker - Tinkers a loot generated item by adding salvage. Make sure you are standing nearby.".to_owned(),
        "lostitems" => "lostitems - I will check my inventory for any items you may have lost to me. Make sure you are standing nearby.".to_owned(),
        "message" => format!("message - Leave me a message. eg: /tell {me}, message I think your bot is broken."),
        "remove" => "remove - Remove yourself from the queue.".to_owned(),
        "skills" => "skills - I will tell you my current skill levels.".to_owned(),
        "tool" => "tool [tool name] - I will tell where to find a tool.".to_owned(),
        "recipe" => "recipe [recipe name] - I will tell you information about a recipe.".to_owned(),
        "recipes" => "recipes - I will tell you all the recipes I know. Careful, there are a lot of them!".to_owned(),
        "reset" => "I will reset my client, in case I am stuck.".to_owned(),
        "whereto" => "whereto [location] - I will tell you where my portals are currently tied to, and what portal gems I can use.".to_owned(),
        "about" => "about - I will tell you about my software.".to_owned(),
        "stats" => "stats [global] - I will tell you some stats about yourself, or global stats about the bot.".to_owned(),
        "comps" => "comps - I will tell you my current component levels.".to_owned(),
        "buff" => "buff - I will automatically buff you based on your TreeStats profile.".to_owned(),
        "profiles" => "profiles - I will tell you what buff profiles I support.".to_owned(),
        _ => {
            cx.tell(
                player,
                "I'm a DoThingsBot. Tell me 'tinker', 'craft', or 'profiles'. Other commands: buff, lostitems, whereto, message, about, stats, comps, recipes, recipe, tool, reset.  You can also try 'help [command]' to get more information about a specific command.",
            );
            display_infinites(cx, player);
            return;
        }
    };
    cx.tell(player, &reply);
}

/// `DisplayInfinites`: sent even when empty.
fn display_infinites(cx: &mut Ctx<'_>, player: &str) {
    let mut message = String::new();
    if cx.bot.config.has_infinite_leather(cx.game) {
        message.push_str("I have Infinite Leather! Tell me 'leather' and add your item to trade, and i'll add the leather to it. ");
    }
    if cx.bot.config.has_infinite_rations(cx.game) {
        message.push_str("I have infinite rations! Tell me 'rations' and I'll give you some. ");
    }
    if cx.bot.config.has_infinite_dyes(cx.game) {
        let colors = cx.bot.config.infinite_dye_colors(cx.game).join(", ");
        message.push_str(&format!(
            "I have infinite dye ({colors})! Tell me 'dye' and I'll dye your stuff."
        ));
    }
    cx.tell(player, &message);
}

/// `RespondToWhereTo` (§4.4.4); a malformed gem entry is logged.
pub fn respond_to_where_to(cx: &mut Ctx<'_>, player: &str, arguments: &str) {
    if let Err(e) = respond_to_where_to_checked(cx, player, arguments) {
        cx.exception("DoThingsBot.RespondToWhereTo", &e);
    }
}

fn respond_to_where_to_checked(
    cx: &mut Ctx<'_>,
    player: &str,
    arguments: &str,
) -> Result<(), String> {
    stats::add_player_command_issued(cx, player, "whereto");
    let me = cx.my_name();
    let p = &cx.bot.config.v.portals;
    let primary = p.primary_portal_tie_location.get().clone();
    let secondary = p.secondary_portal_tie_location.get().clone();
    let primary_extra = p.primary_portal_extra_command.get().clone();
    let secondary_extra = p.secondary_portal_extra_command.get().clone();
    if arguments.is_empty() {
        cx.tell(
            player,
            &format!(
                "I am currently tied to {primary} and {secondary}. '/t {me}, primary' for {primary}. '/t {me}, secondary' for {secondary}"
            ),
        );
        let commands: Vec<String> = cx
            .bot
            .config
            .portal_gem_commands()?
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        if !commands.is_empty() {
            cx.tell(
                player,
                &format!("I can also summon: {}", commands.join(", ")),
            );
        }
        return Ok(());
    }
    let mut will_summon = String::new();
    if arguments == primary_extra || arguments == secondary_extra {
        // The secondary extra command names the primary location (sic).
        will_summon = primary;
    } else if let Some((_, gem)) = cx
        .bot
        .config
        .portal_gem_commands()?
        .into_iter()
        .find(|(k, _)| k == arguments)
    {
        will_summon = gem.name;
    }
    if will_summon.is_empty() {
        cx.tell(player, &format!("I don't know how to summon '{arguments}'"));
    } else {
        cx.tell(
            player,
            &format!("If you '/t {me}, {arguments}' I will summon {will_summon}"),
        );
    }
    Ok(())
}

/// `RemoveFromQueue`: the original compared a queue entry with the name,
/// which never matches, so it always answers `You aren't in line!` (kept).
pub fn remove_from_queue(cx: &mut Ctx<'_>, player: &str) {
    cx.tell(player, "You aren't in line!");
    save_queue(cx);
}

/// `AddToQueue(player, command, silent)` (§2.2).
pub fn add_to_queue(
    machine: &Machine,
    cx: &mut Ctx<'_>,
    player: &str,
    command: &str,
    silent: bool,
) {
    let helping = cx.bot.current_bundle.as_ref().is_some_and(|b| {
        b.try_borrow()
            .is_ok_and(|b| b.has_owner() && b.owner() == player)
    });
    if helping {
        if !silent {
            cx.tell(
                player,
                "I am already helping you.  Please wait until you are finished before issuing more commands.",
            );
        }
        return;
    }
    if cx.bot.queue.iter().any(|q| q.player_name == player) {
        if !silent {
            cx.tell(player, "You are already in line!");
        }
        return;
    }
    if !silent {
        if machine.is_or_will_be_in_state("BotBuffingState") {
            cx.tell(
                player,
                "I am currently buffing, but you have been added to the queue.",
            );
        } else {
            let ahead = cx.bot.queue.len() + 1;
            cx.tell(
                player,
                &format!(
                    "I am currently helping someone else, but you have been added to the queue.  There are currently {ahead} people ahead of you."
                ),
            );
        }
    }
    cx.bot.queue.push(PlayerCommand::new(player, command));
    save_queue(cx);
}

/// `AddToQueue(command)`: the bot's own entry (operator `forcebuff`).
pub fn add_own_to_queue(cx: &mut Ctx<'_>, command: &str) {
    let me = cx.my_name();
    cx.bot.queue.push(PlayerCommand::new(&me, command));
    save_queue(cx);
}

/// `queue.xml` as `XmlWriter` (indented, attributes on their own lines)
/// wrote it: UTF-8 with a byte order mark, the declaration, CRLF, no final
/// line break (§6.5).
#[must_use]
pub fn queue_xml(queue: &[PlayerCommand]) -> Vec<u8> {
    let mut text = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n");
    if queue.is_empty() {
        text.push_str("<Queue />");
    } else {
        text.push_str("<Queue>");
        for item in queue {
            text.push_str(&format!(
                "\r\n  <Item\r\n    PlayerName=\"{}\"\r\n    Command=\"{}\" />",
                xml::attribute_text(&item.player_name),
                xml::attribute_text(&item.command)
            ));
        }
        text.push_str("\r\n</Queue>");
    }
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

/// The entries of a `queue.xml`: every child element of the root with a
/// non-empty `PlayerName` and `Command`.
///
/// # Errors
/// The file is not XML.
pub fn parse_queue_xml(text: &str) -> Result<Vec<PlayerCommand>, String> {
    let doc = Document::parse(text)?;
    Ok(doc
        .root()
        .map(|root| {
            root.elements()
                .filter_map(|e| {
                    let name = e.attribute("PlayerName").filter(|s| !s.is_empty())?;
                    let command = e.attribute("Command").filter(|s| !s.is_empty())?;
                    Some(PlayerCommand::new(name, command))
                })
                .collect()
        })
        .unwrap_or_default())
}

/// `SaveQueue`: the whole queue rewritten; echoes `Queue count: {n}`.
pub fn save_queue(cx: &mut Ctx<'_>) {
    let key = cx.paths().queue();
    let bytes = queue_xml(&cx.bot.queue);
    match cx.game.storage_write(&key, &bytes) {
        Ok(()) => {
            let count = cx.bot.queue.len();
            cx.echo(&format!("Queue count: {count}"));
        }
        Err(e) => cx.exception("DoThingsBot.SaveQueue", &e),
    }
}

/// `LoadQueue`: each entry re-added silently through `AddToQueue` (so a
/// player's later entries are dropped, and the file is saved per entry).
pub fn load_queue(machine: &Machine, cx: &mut Ctx<'_>) {
    let key = cx.paths().queue();
    let text = match storage::read_text(cx.game, Root::Data, &key) {
        Ok(Some(t)) => t,
        Ok(None) => return,
        Err(e) => {
            cx.exception("DoThingsBot.LoadQueue", &e);
            return;
        }
    };
    match parse_queue_xml(&text) {
        Ok(entries) => {
            for entry in entries {
                add_to_queue(machine, cx, &entry.player_name, &entry.command, true);
            }
        }
        Err(e) => cx.exception("DoThingsBot.LoadQueue", &e),
    }
}

/// `IsBuffingJob`: starts with `buff` or its first word is a profile.
#[must_use]
pub fn is_buffing_job(shared: &Shared, command: &PlayerCommand) -> bool {
    if command.command.starts_with("buff") {
        return true;
    }
    let first = command.command.split(' ').next().unwrap_or_default();
    shared
        .buffs
        .all_profile_commands()
        .iter()
        .any(|p| p == first)
}

/// `HasBuffingJobInQueue`.
#[must_use]
pub fn has_buffing_job_in_queue(shared: &Shared) -> bool {
    shared.queue.iter().any(|q| is_buffing_job(shared, q))
}

/// `HasTinkeringJobInQueue`.
#[must_use]
pub fn has_tinkering_job_in_queue(shared: &Shared) -> bool {
    shared.queue.iter().any(|q| q.command.starts_with("tinker"))
}

/// `HasLostItemsJobInQueue`.
#[must_use]
pub fn has_lost_items_job_in_queue(shared: &Shared) -> bool {
    shared
        .queue
        .iter()
        .any(|q| q.command.starts_with("lostitems"))
}

/// `PluginCore.Current_CommandLineText` (§2.5): `text` is the whole line.
pub fn operator_command(machine: &mut Machine, cx: &mut Ctx<'_>, text: &str) {
    if text == "/dtb start" {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.enabled, true);
    }
    if text == "/dtb stop" {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.enabled, false);
    }
    if text == "/dtb forcebuff" {
        if cx.bot.is_running {
            cx.echo("Adding forcebuff to queue");
            add_own_to_queue(cx, "forcebuff");
        } else {
            cx.echo("Bot is not running, won't forcebuff.");
        }
    }
    if !text.starts_with("/dtb buff") {
        return;
    }
    let _ = machine;
    if !cx.bot.is_running {
        cx.echo("Bot is not running, won't add buffs to queue.");
        return;
    }
    if text == "/dtb buff" {
        if let Some(id) = cx.game.selection()
            && let Some(selected) = cx.game.object(id)
            && selected.object_class == ObjectClass::Player
        {
            cx.echo(&format!(
                "Adding {} to the buff queue using treestats profile buffs",
                selected.name
            ));
            cx.bot
                .queue
                .push(PlayerCommand::new(&selected.name, "buff"));
            return;
        }
        cx.echo("You must have a player selected to use this command.");
        return;
    }
    if text.contains(" with ") {
        let replaced = text.replace("/dtb buff ", "").replace(" with ", "|");
        let parts: Vec<&str> = replaced.split('|').collect();
        if parts.len() == 2 {
            // The original's format string drops the profiles.
            cx.echo(&format!(
                "Adding {} to the buff queue with profiles: ",
                parts[0]
            ));
            cx.bot.queue.push(PlayerCommand::new(parts[0], parts[1]));
        }
    } else {
        let name = text.replace("/dtb buff ", "");
        if !*cx.bot.config.v.buff_bot.enable_tree_stats_buffs.get() {
            cx.echo("My TreeStats buffing profile functionality is currently disabled!");
            return;
        }
        if !name.is_empty() {
            cx.echo(&format!(
                "Adding {name} to the buff queue using treestats profile buffs"
            ));
            cx.bot.queue.push(PlayerCommand::new(&name, "buff"));
        }
    }
}

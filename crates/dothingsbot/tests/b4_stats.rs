//! The stats window (§7.3): three tabs of nine blocks, the lists' order,
//! the echoes, the refresh while the bot runs, the switch to a job's owner.

mod b4_support;
mod common;

use ac_plugin_ui::ActionValue as Av;
use b4_support::{Harness, Win};
use dothingsbot::player_data::PlayerData;
use dothingsbot::util::OrderedMap;
use dothingsbot::window::stats;

fn counts(pairs: &[(&str, i32)]) -> OrderedMap<String, i32> {
    let mut map = OrderedMap::new();
    for (k, n) in pairs {
        map.inc((*k).to_owned(), *n);
    }
    map
}

/// Running, with some session stats, the stats window open.
fn running() -> Harness {
    let mut h = Harness::new(|_| {});
    h.check("BotEnabled", true);
    h.run(120);
    assert!(h.bot.shared.is_running);
    let s = &mut h.bot.shared.stats;
    s.player_commands_issued
        .insert("Quill".into(), counts(&[("buff", 3), ("help", 1)]));
    s.player_commands_issued
        .insert("Bob".into(), counts(&[("buff", 2), ("portal", 5)]));
    s.operating_cost = 345;
    s.operating_revenue = 12_345;
    s.lowest_successful_tinker_chance = 12.5;
    s.lowest_successful_tinker_chance_description = "Steel(wk3) on Sword".into();
    s.player_imbues_landed
        .insert("Quill".into(), counts(&[("Iron", 1)]));
    s.player_imbues_failed
        .insert("Quill".into(), counts(&[("Iron", 2), ("Steel", 1)]));
    h.show(Win::Stats, true);
    h.run(300);
    h.raw_echoes();
    h
}

fn texts(h: &Harness, name: &str) -> Vec<String> {
    h.texts_of(Win::Stats, name)
}

fn text(h: &Harness, name: &str) -> String {
    h.text_of(Win::Stats, name)
}

#[test]
fn the_window_registers_on_the_shelf_closed() {
    let h = Harness::new(|_| {});
    let spec = stats::panel_spec();
    let r = spec.registration();
    assert_eq!(r.window_id, "stats");
    assert_eq!(r.title, "DoThingsBot: Stats");
    assert_eq!(r.icon_surface_id, 100_672_014);
    assert!(r.show_in_side_panel);
    assert!(!r.start_visible);
    assert!(h.host_warnings().is_empty(), "{:?}", h.host_warnings());
}

#[test]
fn the_session_tab_shows_its_blocks() {
    let h = running();
    assert!(h.flag_of(Win::Stats, "StatsSession"));
    assert_eq!(text(&h, "Head0"), "Bot");
    assert_eq!(
        texts(&h, "Keys0"),
        ["Uptime:", "Cost:", "Revenue:", "Profit:", "Unique Users:"]
    );
    let values = texts(&h, "Values0");
    assert_eq!(values[1..], ["345p", "12,345p", "12,000p", "2"]);
    assert_eq!(text(&h, "Head1"), "Buffs (0)");
    assert_eq!(text(&h, "Head2"), "Tinkering");
    assert_eq!(texts(&h, "Values2")[0], "12.5%");
    // Sorted by count, largest first, then by name.
    assert_eq!(text(&h, "Head3"), "Commands Issued (11)");
    assert_eq!(texts(&h, "Keys3"), ["buff:", "portal:", "help:"]);
    assert_eq!(texts(&h, "Values3"), ["5", "5", "1"]);
    // Imbues: attempts and the rate, then per type.
    assert_eq!(text(&h, "Head4"), "Imbues (4) 25%");
    assert_eq!(texts(&h, "Keys4"), ["Iron:", "Steel:"]);
    assert_eq!(texts(&h, "Values4"), ["33.33%", "0%"]);
    assert_eq!(text(&h, "Head5"), "Salvage Used (0)");
    assert_eq!(text(&h, "Head6"), "Portals Summoned (0)");
    assert_eq!(text(&h, "Head7"), "Donations (0)");
    assert_eq!(text(&h, "Head8"), "Components Burned (0)");
}

#[test]
fn a_list_keeps_its_order_until_the_tab_changes() {
    let mut h = running();
    h.bot
        .shared
        .stats
        .player_commands_issued
        .insert("Zed".into(), counts(&[("zeta", 10), ("help", 1)]));
    h.run(1100);
    // New keys go after the rows already shown.
    assert_eq!(texts(&h, "Keys3"), ["buff:", "portal:", "help:", "zeta:"]);
    assert_eq!(texts(&h, "Values3"), ["5", "5", "2", "10"]);
    assert_eq!(text(&h, "Head3"), "Commands Issued (22)");
    h.act_on(Win::Stats, "ShowStatsGlobal", Av::None);
    h.act_on(Win::Stats, "ShowStatsSession", Av::None);
    assert_eq!(texts(&h, "Keys3"), ["zeta:", "buff:", "portal:", "help:"]);
}

#[test]
fn it_redraws_once_a_second_only_while_the_bot_runs() {
    let mut h = running();
    h.bot.shared.stats.operating_cost = 1_000;
    h.run(1100);
    assert_eq!(texts(&h, "Values0")[1], "1,000p");
    h.check("BotEnabled", false);
    h.run(120);
    assert!(!h.bot.shared.is_running);
    h.bot.shared.stats.operating_cost = 2_000;
    h.run(3000);
    assert_eq!(texts(&h, "Values0")[1], "1,000p");
}

#[test]
fn the_echo_button_prints_the_whole_tab_without_the_prefix() {
    let mut h = running();
    h.act_on(Win::Stats, "Echo", Av::None);
    let lines = h.raw_echoes();
    assert_eq!(lines[0], "Session Stats");
    assert_eq!(lines[1], "Bot");
    assert!(lines[2].starts_with("  Uptime: "));
    assert_eq!(lines[3], "  Cost: 345p ");
    assert!(lines.contains(&"  Lowest Success: 12.5% Steel(wk3) on Sword".to_owned()));
    let commands = lines
        .iter()
        .position(|l| l == "Commands Issued (11)")
        .expect("the commands block");
    assert_eq!(
        lines[commands + 1..commands + 4],
        ["  buff: 5", "  portal: 5", "  help: 1"]
    );
    assert!(lines.iter().all(|l| !l.starts_with("[DoThingsBot]")));
    assert_eq!(lines.last().unwrap(), "Components Burned (0)");
}

#[test]
fn a_header_echoes_its_block_and_a_row_itself() {
    let mut h = running();
    h.act_on(Win::Stats, "EchoHead3", Av::None);
    assert_eq!(
        h.raw_echoes(),
        [
            "Commands Issued (11)",
            "  buff: 5",
            "  portal: 5",
            "  help: 1"
        ]
    );
    h.act_on(Win::Stats, "EchoHead2", Av::None);
    let lines = h.raw_echoes();
    // The header's title and extra with a space between, even when blank.
    assert_eq!(lines[0], "Tinkering ");
    assert_eq!(lines[1], "  Lowest Success: 12.5% Steel(wk3) on Sword");
    h.act_on(Win::Stats, "Row0", Av::Int(1));
    assert_eq!(h.raw_echoes(), ["  Cost: 345p "]);
    h.act_on(Win::Stats, "Row3", Av::Int(2));
    assert_eq!(h.raw_echoes(), ["  help: 1"]);
}

#[test]
fn the_global_tab_reads_the_global_stats_and_the_player_files() {
    let mut h = running();
    h.port
        .game
        .data
        .insert("Coldeve/Bot/users/Quill.json".into(), b"{}".to_vec());
    let g = &mut h.bot.shared.stats.global;
    g.uptime = 90_061;
    g.operating_revenue = 5;
    g.operating_cost = 10;
    g.commands_issued = counts(&[("buff", 7)]);
    h.act_on(Win::Stats, "ShowStatsGlobal", Av::None);
    assert!(h.flag_of(Win::Stats, "StatsGlobal"));
    assert_eq!(texts(&h, "Values0"), ["1d 1h 1m", "10p", "5p", "-5p", "1"]);
    assert_eq!(text(&h, "Head3"), "Commands Issued (7)");
    h.act_on(Win::Stats, "Echo", Av::None);
    assert_eq!(h.raw_echoes()[0], "Global Stats");
}

fn quill() -> Vec<u8> {
    let mut d = PlayerData::new("Quill");
    d.balance = -1_500;
    d.total_buffs_cast = 42;
    d.commands_issued = counts(&[("buff", 4)]);
    d.to_json().into_bytes()
}

#[test]
fn the_character_tab_shows_a_chosen_player() {
    let mut h = running();
    h.port
        .game
        .data
        .insert("Coldeve/Bot/users/Quill.json".into(), quill());
    h.act_on(Win::Stats, "ShowStatsCharacter", Av::None);
    assert_eq!(texts(&h, "Characters"), ["", "Quill"]);
    assert_eq!(text(&h, "Character"), "");
    h.act_on(Win::Stats, "SelectCharacter", Av::Text("Quill".into()));
    assert_eq!(text(&h, "Character"), "Quill");
    assert_eq!(text(&h, "Head0"), "Quill");
    assert_eq!(texts(&h, "Keys0"), ["Balance:"]);
    assert_eq!(texts(&h, "Values0"), ["-1,500p"]);
    assert_eq!(texts(&h, "Values1")[0], "42");
    assert_eq!(text(&h, "Head3"), "Commands Issued (4)");
    assert_eq!(
        texts(&h, "Keys2"),
        [
            "Lowest Success:",
            "Highest Failure:",
            "Current Imbued Streak:",
            "Current Failed Streak:",
            "Highest Imbued Streak:",
            "Highest Failed Streak:"
        ]
    );
    h.act_on(Win::Stats, "Echo", Av::None);
    assert_eq!(h.raw_echoes()[0], "Character Stats: Quill");
}

#[test]
fn a_job_starting_switches_a_shown_character_tab_to_its_owner() {
    let mut h = running();
    h.port
        .game
        .data
        .insert("Coldeve/Bot/users/Quill.json".into(), quill());
    // Not on the Character tab: nothing changes.
    h.bot.shared.ui.show_character_stats = Some("Quill".into());
    h.run(60);
    assert_eq!(h.windows.stats.character(), "");
    h.act_on(Win::Stats, "ShowStatsCharacter", Av::None);
    h.bot.shared.ui.show_character_stats = Some("Quill".into());
    h.run(60);
    assert_eq!(h.windows.stats.character(), "Quill");
    h.run(1100);
    assert_eq!(text(&h, "Head0"), "Quill");
    assert_eq!(text(&h, "Character"), "Quill");
}

//! The files the original wrote, byte for byte: `config.xml` (MagTools'
//! SettingsFile), `queue.xml` (XmlWriter), the player files and
//! `stats.json` (Newtonsoft.Json 11). The golden files were written by the
//! original's own code (`tools/golden`).

mod common;

use dothingsbot::bundle::ItemBundle;
use dothingsbot::commands::{PlayerCommand, parse_queue_xml, queue_xml};
use dothingsbot::config::Config;
use dothingsbot::game::fake::FakeGame;
use dothingsbot::player_data::PlayerData;
use dothingsbot::stats::GlobalStats;
use dothingsbot::storage::Paths;
use dothingsbot::util::Log;

use common::{game, golden, golden_text};

const KEY: &str = "Coldeve/Bot/config.xml";

fn log() -> Log {
    let mut log = Log::new();
    log.set_paths(Some(Paths::new("Coldeve", "Bot")));
    log
}

fn debug_lines(game: &mut FakeGame, log: &mut Log) -> Vec<String> {
    log.flush(game, true);
    let text = game
        .data
        .iter()
        .find(|(k, _)| k.contains("/logs/debug."))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned())
        .unwrap_or_default();
    text.lines()
        .map(|l| l.splitn(3, ' ').nth(2).unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn a_fresh_config_is_written_as_the_original_wrote_it() {
    let mut game = game();
    let mut log = log();
    let _config = Config::load(&mut game, &mut log, KEY);
    assert_eq!(
        game.data.get(KEY).cloned().unwrap_or_default(),
        golden("config_fresh.xml")
    );
    let expected: Vec<String> = golden_text("config_fresh_debug.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(debug_lines(&mut game, &mut log), expected);
    // No .new file is left behind.
    assert!(!game.data.contains_key(&format!("{KEY}.new")));
}

#[test]
fn changes_are_validated_echoed_and_written_as_the_original_did() {
    let mut game = game();
    game.data.insert(KEY.to_owned(), golden("config_fresh.xml"));
    let mut log = log();
    let mut config = Config::load(&mut game, &mut log, KEY);
    assert_eq!(game.data[KEY], golden("config_fresh.xml"));
    game.clear_actions();
    let (g, l) = (&mut game, &mut log);
    config.set(g, l, |v| &mut v.bot.enabled, true);
    config.set(g, l, |v| &mut v.bot.enabled, true);
    config.set(g, l, |v| &mut v.bot.infinite_item_ids, vec![-2_147_221_234]);
    config.set(
        g,
        l,
        |v| &mut v.portals.portal_gems,
        vec!["aerlinthe|Aerlinthe Portal Gem|90|10236".to_owned()],
    );
    config.set(
        g,
        l,
        |v| &mut v.bot.location,
        "Bob's \"place\" & <stuff>".to_owned(),
    );
    config.set(g, l, |v| &mut v.bot.sticky_spot_ns, 42.123_456_7);
    config.set(g, l, |v| &mut v.bot.sticky_spot_ew, -33.5);
    config.set(g, l, |v| &mut v.bot.sticky_spot_max_distance, 0.1 + 0.2);
    config.set(g, l, |v| &mut v.bot.recomp_vendor_sell_rate, 0.5);
    config.set(g, l, |v| &mut v.bot.default_heading, -1);
    config.set(g, l, |v| &mut v.bot.default_heading, 400);
    config.set(g, l, |v| &mut v.bot.harmless_monster_weenies, Vec::new());
    config.set(
        g,
        l,
        |v| &mut v.announcements.startup_message,
        String::new(),
    );
    config.set(g, l, |v| &mut v.buff_bot.limit_buff_other_level, 8);
    assert_eq!(
        String::from_utf8_lossy(&game.data[KEY]),
        golden_text("config_changed.xml")
    );
    assert_eq!(game.data[KEY], golden("config_changed.xml"));
    let expected: Vec<String> = golden_text("config_changed_echo.txt")
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(common::echoes(&game), expected);
    // Read back: the values the file holds.
    let mut log = self::log();
    let again = Config::load(&mut game, &mut log, KEY);
    assert!(*again.v.bot.enabled.get());
    assert_eq!(again.v.bot.infinite_item_ids.get(), &vec![-2_147_221_234]);
    assert!(again.v.bot.harmless_monster_weenies.get().is_empty());
    assert_eq!(again.v.announcements.startup_message.get(), "");
    assert_eq!(again.v.bot.location.get(), "Bob's \"place\" & <stuff>");
    assert!((again.v.bot.sticky_spot_max_distance.get() - 0.300_000_000_000_000_04).abs() < 1e-18);
}

#[test]
fn an_existing_file_gains_only_the_last_missing_setting_per_login() {
    let mut game = game();
    game.data
        .insert(KEY.to_owned(), golden("config_missing_input.xml"));
    let mut log = log();
    let config = Config::load(&mut game, &mut log, KEY);
    assert_eq!(game.data[KEY], golden("config_missing_output.xml"));
    // The settings missing from the file read their defaults.
    assert!(!*config.v.bot.fast_cast_self_buffs.get());
    assert_eq!(*config.v.portals.portal_gem_low_count.get(), 5);
}

#[test]
fn a_file_written_with_decimal_commas_keeps_them() {
    let mut game = game();
    game.data
        .insert(KEY.to_owned(), golden("config_comma_fresh.xml"));
    let mut log = log();
    let mut config = Config::load(&mut game, &mut log, KEY);
    assert!((config.v.bot.recomp_vendor_sell_rate.get() - 1.4).abs() < 1e-12);
    assert_eq!(game.data[KEY], golden("config_comma_fresh.xml"));
    config.set(&mut game, &mut log, |v| &mut v.bot.sticky_spot_ns, 42.5);
    assert_eq!(game.data[KEY], golden("config_comma_changed.xml"));
}

#[test]
fn queue_xml_is_written_as_xml_writer_wrote_it_and_reads_back() {
    let two = vec![
        PlayerCommand::new("Bob O'Neil", "heavy banes"),
        PlayerCommand::new("Al", "tinker & <x> \"y\"\t'z'"),
    ];
    assert_eq!(queue_xml(&two), golden("queue_two.xml"));
    assert_eq!(queue_xml(&[]), golden("queue_empty.xml"));
    let text = openac_plugin_compat::text::read_all_text(&golden("queue_two.xml"));
    assert_eq!(parse_queue_xml(&text).expect("parses"), two);
}

fn bob() -> PlayerData {
    let mut bob = PlayerData::new("Bob");
    bob.balance = -1260;
    bob.lowest_successful_tinker_chance = 33.3;
    bob.lowest_successful_tinker_chance_description =
        "Iron(wk7.5) on Steel \"Spear\" \\ x".to_owned();
    bob.highest_failed_tinker_chance = 0.1 + 0.2;
    bob.commands_issued.insert("heavy".to_owned(), 2);
    bob.commands_issued.insert("tinker".to_owned(), 1);
    bob.total_buffs_cast = 41;
    bob.total_buff_profiles_cast = 2;
    bob.fizzles = 1;
    bob.total_time_spent_buffing = 212;
    bob.item_ids.push(-2_147_300_001);
    bob.stolen_item_ids.push(-2_147_300_000);
    bob.item_descriptions
        .insert(-2_147_300_000, "Iron Steel Spear:4500".to_owned());
    bob.burned_components
        .insert("Prismatic Taper".to_owned(), 41);
    bob.donations.insert("Pyreal".to_owned(), 1000);
    bob.recipe = "Wedding Cake".to_owned();
    bob.job_type = "buff".to_owned();
    bob
}

#[test]
fn player_files_are_written_as_newtonsoft_wrote_them_and_read_back() {
    assert_eq!(
        PlayerData::new("Bob").to_json(),
        golden_text("player_fresh.json")
    );
    assert_eq!(bob().to_json(), golden_text("player_bob.json"));
    let read = PlayerData::from_json(&golden_text("player_bob.json")).expect("parses");
    assert_eq!(read, bob());
    assert_eq!(read.to_json(), golden_text("player_bob.json"));
    // A file that is not JSON does not load.
    assert!(PlayerData::from_json("{ nope").is_err());
}

#[test]
fn stats_json_is_written_as_newtonsoft_wrote_it_and_reads_back() {
    assert_eq!(
        GlobalStats::default().to_json(),
        golden_text("stats_fresh.json")
    );
    let mut g = GlobalStats::default();
    g.salvage_bags_used.insert("Iron".to_owned(), 3);
    g.commands_issued.insert("tinker".to_owned(), 4);
    g.commands_issued.insert("heavy".to_owned(), 1);
    g.most_recent_donation = "Bob gave me Prismatic Taper x50".to_owned();
    g.lowest_successful_tinker_chance = 33.3;
    g.lowest_successful_tinker_chance_description =
        "Iron(wk7.50) on Steel Spear for Bob".to_owned();
    g.highest_failed_tinker_chance = 1e21;
    g.uptime = 86400;
    g.starting_uptime = 80000;
    g.operating_cost = u64::MAX;
    assert_eq!(g.to_json(), golden_text("stats_some.json"));
    let read = GlobalStats::from_json(&golden_text("stats_some.json")).expect("parses");
    assert_eq!(read, g);
}

/// A player file edited by hand the ways Newtonsoft.Json 11 still read.
const HAND_EDITED_PLAYER: &str = "// Bob's file, fixed by hand\r\n{\r\n  PlayerName: 'Bob',\r\n  /* he paid */ \"Balance\": 25,\r\n  'lowestSuccessfulTinkerChance': NaN,\r\n  \"highestFailedTinkerChance\": Infinity,\r\n  \"stolenItemIds\": [ -2147300000, ],\r\n  \"donations\": { 'Pyreal': 1000, },\r\n  \"JOBTYPE\": \"buff\",\r\n  \"jobType\": \"tinker\",\r\n}\r\n";

#[test]
fn a_hand_edited_player_file_loads_as_newtonsoft_read_it() {
    let read = PlayerData::from_json(HAND_EDITED_PLAYER).expect("Newtonsoft read it");
    assert_eq!(read.player_name.as_deref(), Some("Bob"));
    assert_eq!(read.balance, 25);
    assert!(read.lowest_successful_tinker_chance.is_nan());
    assert!(read.highest_failed_tinker_chance.is_infinite());
    assert_eq!(read.stolen_item_ids, vec![-2_147_300_000]);
    assert_eq!(read.donations.get(&"Pyreal".to_owned()), Some(&1000));
    // Both members bind to the field; the later one wins.
    assert_eq!(read.job_type, "tinker");
    // Through the bundle: loaded, not deleted.
    let mut game = game();
    let key = Paths::new("Coldeve", "Bot").user("Bob");
    game.data
        .insert(key.clone(), HAND_EDITED_PLAYER.as_bytes().to_vec());
    let mut bot = common::logged_in(&mut game);
    let bundle = bot.with(&mut game, |_, cx| ItemBundle::for_player(cx, "Bob"));
    assert!(bundle.did_load);
    assert_eq!(bundle.player_data.as_ref().map(|d| d.balance), Some(25));
    assert!(game.data.contains_key(&key));
}

#[test]
fn a_player_file_newtonsoft_refused_is_deleted() {
    for bad in [
        "{ \"balance\": NaN }",
        "{ \"balance\": 1 } trailing",
        "{ \"balance\": 1 /* open",
        "[ 1 ]",
    ] {
        let mut game = game();
        let key = Paths::new("Coldeve", "Bot").user("Bob");
        game.data.insert(key.clone(), bad.as_bytes().to_vec());
        let mut bot = common::logged_in(&mut game);
        let bundle = bot.with(&mut game, |_, cx| ItemBundle::for_player(cx, "Bob"));
        assert!(!bundle.did_load, "{bad}");
        assert!(!game.data.contains_key(&key), "{bad}");
    }
}

#[test]
fn a_hand_edited_stats_json_loads_as_newtonsoft_read_it() {
    let text = "{\r\n  // totals\r\n  uptime: 86400,\r\n  'MostRecentDonation': 'Bob gave me Pyreal x1',\r\n  \"commandsIssued\": { \"tinker\": 4, },\r\n}";
    let read = GlobalStats::from_json(text).expect("Newtonsoft read it");
    assert_eq!(read.uptime, 86400);
    assert_eq!(read.most_recent_donation, "Bob gave me Pyreal x1");
    assert_eq!(read.commands_issued.get(&"tinker".to_owned()), Some(&4));
}

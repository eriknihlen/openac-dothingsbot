//! The buff profile manager (§7.2) over the buffing slice's editor: the
//! shipped profiles and a spell table, edited through the client's own UI
//! state.

mod b4_support;
mod common;
#[path = "b1_fixtures.rs"]
mod fixtures;

use ac_plugin_ui::ActionValue as Av;
use b4_support::{Harness, Win};
use dothingsbot::buffs::ProfileKind;
use dothingsbot::buffs::editor::{self, ARROW_DISABLED_ICON, ARROW_DOWN_ICON, ARROW_UP_ICON};
use dothingsbot::window::profiles;

fn manager() -> Harness {
    let mut h = Harness::new(|g| {
        g.spells = fixtures::spell_table();
        fixtures::ship_profiles(g);
    });
    h.click("ManageBuffProfiles");
    h.echoes();
    h
}

fn texts(h: &Harness, name: &str) -> Vec<String> {
    h.texts_of(Win::Profiles, name)
}

fn text(h: &Harness, name: &str) -> String {
    h.text_of(Win::Profiles, name)
}

fn act(h: &mut Harness, handler: &str, value: Av) {
    h.act_on(Win::Profiles, handler, value);
}

/// The row of the left list showing `label` (with or without the marker).
fn available_row(h: &Harness, label: &str) -> i32 {
    let names = texts(h, "AvailableNames");
    let at = names
        .iter()
        .position(|n| n.trim_start_matches("> ") == label)
        .unwrap_or_else(|| panic!("{label} is not available: {names:?}"));
    i32::try_from(at).unwrap()
}

#[test]
fn the_manager_registers_off_the_shelf_and_opens_on_the_first_profile() {
    let mut h = manager();
    let spec = profiles::panel_spec();
    let r = spec.registration();
    assert_eq!(r.title, "DoThingsBot: Buff Profile Manager");
    assert!(!r.show_in_side_panel);
    assert!(!r.start_visible);
    assert!(h.host_warnings().is_empty(), "{:?}", h.host_warnings());
    assert!(h.shown(Win::Profiles));
    assert!(h.flag_of(Win::Profiles, "BuffMode"));
    let names = editor::profile_names(&h.bot.shared.buffs, ProfileKind::Buff);
    assert!(!names.is_empty());
    assert_eq!(texts(&h, "Profiles"), names);
    assert_eq!(text(&h, "Profile"), names[0]);
    // The left list's first row is selected; the button points right.
    assert!(texts(&h, "AvailableNames")[0].starts_with("> "));
    assert_eq!(text(&h, "MoveLabel"), ">>>");

    act(&mut h, "EditProfile", Av::Text("_generic".into()));
    assert_eq!(text(&h, "Profile"), "_generic");
    let rows = texts(&h, "ProfileNames");
    assert_eq!(rows.len(), 27);
    assert_eq!(rows[0], "Strength");
    assert_eq!(rows[13], "xpchain");
    assert_eq!(text(&h, "Aliases"), "");
    let ups = h.uints_of(Win::Profiles, "ProfileUps");
    assert_eq!(ups[0], ARROW_DISABLED_ICON);
    assert_eq!(ups[1], ARROW_UP_ICON);
    let downs = h.uints_of(Win::Profiles, "ProfileDowns");
    assert_eq!(downs[0], ARROW_DOWN_ICON);
    assert_eq!(*downs.last().unwrap(), ARROW_DISABLED_ICON);
    // What the profile has is not offered.
    assert!(
        !texts(&h, "AvailableNames")
            .iter()
            .any(|n| n.ends_with("Strength"))
    );
}

#[test]
fn a_new_profile_is_built_ordered_and_saved() {
    let mut h = manager();
    act(&mut h, "AddNew", Av::None);
    assert_eq!(h.echoes(), ["Profile name cannot be blank."]);
    act(&mut h, "TypeNewName", Av::Text("my buffs".into()));
    act(&mut h, "AddNew", Av::None);
    assert_eq!(h.echoes(), ["Profile name cannot contain spaces."]);
    act(&mut h, "TypeNewName", Av::Text("mine".into()));
    act(&mut h, "AddNew", Av::None);
    assert_eq!(h.echoes(), ["Creating new profile: mine"]);
    assert_eq!(text(&h, "Profile"), "mine");
    assert_eq!(texts(&h, "Profiles").last().unwrap(), "mine");
    assert!(texts(&h, "ProfileNames").is_empty());

    // >>>: the picked row moves right and stays selected there.
    let row = available_row(&h, "Strength");
    act(&mut h, "PickAvailable", Av::Int(row));
    assert!(texts(&h, "AvailableNames")[usize::try_from(row).unwrap()].starts_with("> "));
    act(&mut h, "Move", Av::None);
    assert_eq!(texts(&h, "ProfileNames"), ["> Strength"]);
    assert_eq!(text(&h, "MoveLabel"), "<<<");
    let row = available_row(&h, "xpchain");
    act(&mut h, "PickAvailable", Av::Int(row));
    assert_eq!(text(&h, "MoveLabel"), ">>>");
    act(&mut h, "Move", Av::None);
    assert_eq!(texts(&h, "ProfileNames"), ["Strength", "> xpchain"]);
    assert_eq!(
        h.uints_of(Win::Profiles, "ProfileIcons")[1],
        editor::PROFILE_ICON
    );
    // The up arrow moves the row.
    act(&mut h, "MoveUp", Av::Int(1));
    assert_eq!(texts(&h, "ProfileNames"), ["> xpchain", "Strength"]);

    act(&mut h, "TypeAliases", Av::Text("me".into()));
    act(&mut h, "Save", Av::None);
    assert_eq!(
        h.port
            .game
            .data_text("Resources/BuffProfiles/mine.xml")
            .unwrap(),
        "<profile name=\"mine\" aliases=\"me\">\n <spell profile=\"xpchain\" />\n <spell family=\"STRENGTH\" />\n</profile>"
    );
    assert!(h.echoes().contains(&"Saved profile: mine".to_owned()));
    assert!(h.bot.shared.buffs.is_valid_profile("me"));

    // <<<: a profile row goes back left, selected there.
    act(&mut h, "PickProfile", Av::Int(1));
    assert_eq!(texts(&h, "ProfileNames"), ["xpchain", "> Strength"]);
    act(&mut h, "Move", Av::None);
    assert_eq!(texts(&h, "ProfileNames"), ["xpchain"]);
    let row = available_row(&h, "Strength");
    assert!(texts(&h, "AvailableNames")[usize::try_from(row).unwrap()].starts_with("> "));
    assert_eq!(text(&h, "MoveLabel"), ">>>");
}

#[test]
fn the_filters_hide_profiles_and_schools() {
    let mut h = manager();
    act(&mut h, "TypeNewName", Av::Text("mine".into()));
    act(&mut h, "AddNew", Av::None);
    let has = |h: &Harness, label: &str| {
        texts(h, "AvailableNames")
            .iter()
            .any(|n| n.trim_start_matches("> ") == label)
    };
    assert!(has(&h, "heavy"));
    assert!(has(&h, "Strength"));
    act(&mut h, "SetShowProfiles", Av::Bool(false));
    assert!(!h.flag_of(Win::Profiles, "ShowProfiles"));
    assert!(!has(&h, "heavy"));
    act(&mut h, "SetShowCreature", Av::Bool(false));
    assert!(!has(&h, "Strength"));
    act(&mut h, "SetShowCreature", Av::Bool(true));
    assert!(has(&h, "Strength"));
}

#[test]
fn bot_mode_edits_the_bots_own_profiles() {
    let mut h = manager();
    h.click("ManageBotProfiles");
    assert!(!h.flag_of(Win::Profiles, "BuffMode"));
    assert_eq!(texts(&h, "Profiles"), ["buff", "idle", "tinker"]);
    assert_eq!(text(&h, "Profile"), "buff");
    assert!(!texts(&h, "ProfileNames").is_empty());
    // No profiles are offered in bot mode.
    assert!(
        !texts(&h, "AvailableNames")
            .iter()
            .any(|n| n.ends_with("heavy"))
    );
    act(&mut h, "Save", Av::None);
    assert!(
        h.port
            .game
            .data_text("Resources/BotProfiles/buff.xml")
            .is_some()
    );
    assert!(h.echoes().contains(&"Saved profile: buff".to_owned()));
}

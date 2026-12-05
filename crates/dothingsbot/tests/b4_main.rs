//! The main window (§7.1) and its confirm popup: registered through the
//! client's own UI state, every control driving the settings as the
//! original's pages did.

mod b4_support;
mod common;

use ac_plugin_ui::ActionValue as Av;
use b4_support::{Harness, Win, item};
use dothingsbot::bot::Shared;
use dothingsbot::game::{LongKey, Position};
use dothingsbot::lost_items::LostItemRow;
use dothingsbot::window::main::bindings;
use dothingsbot::window::main::{self as main_window, DELETE_ICON, MAIN_TABS};
use openac_plugin::ui::{TypedBindingKind, TypedValue};

#[test]
fn the_window_registers_on_the_shelf_with_every_binding_pushed() {
    let h = Harness::new(|_| {});
    let spec = main_window::panel_spec();
    let r = spec.registration();
    assert_eq!(r.window_id, "main");
    assert_eq!(r.title, "DoThingsBot");
    assert!(r.show_in_side_panel);
    assert_eq!(r.icon_surface_id, 0x0600_0000 + 5000);
    assert!(!r.start_visible);
    assert!(h.host_warnings().is_empty(), "{:?}", h.host_warnings());
    for (name, kind) in bindings() {
        let handler = matches!(
            kind,
            TypedBindingKind::Action
                | TypedBindingKind::IntAction
                | TypedBindingKind::TextAction
                | TypedBindingKind::BoolAction
                | TypedBindingKind::FloatAction
        );
        if !handler {
            assert!(
                h.port
                    .host
                    .panel_typed_value(h.panel(Win::Main), &name)
                    .is_some(),
                "{name} has no value"
            );
        }
    }
    let confirm = main_window::confirm_panel_spec();
    assert!(!confirm.registration().show_in_side_panel);
    assert!(h.flag("TabMain"));
    assert!(h.flag("EqIdle"));
    assert!(h.flag("BotBuff"));
    assert!(h.flag("LogMessages"));
}

#[test]
fn the_tabs_and_sub_tabs_switch_the_pages() {
    let mut h = Harness::new(|_| {});
    for (i, tab) in MAIN_TABS.iter().enumerate() {
        h.click(&format!("ShowTab{tab}"));
        assert_eq!(h.windows.main.tab(), i);
        for other in MAIN_TABS {
            assert_eq!(
                h.flag(&format!("Tab{other}")),
                other == *tab,
                "{tab}: {other}"
            );
        }
    }
    h.click("ShowBotInfinites");
    assert!(h.flag("BotInfinites"));
    assert!(!h.flag("BotBuff"));
    h.click("ShowLogLostItems");
    assert!(h.flag("LogLostItems"));
    assert!(!h.flag("LogTextShown"));
    h.click("ShowLogGifts");
    assert!(h.flag("LogTextShown"));
    h.click("ShowEqTinkering");
    assert!(h.flag("EqTinkering"));
}

#[test]
fn checkboxes_set_their_settings_and_follow_them() {
    let mut h = Harness::new(|_| {});
    assert!(!h.flag("BuffBotEnabled"));
    h.check("BuffBotEnabled", true);
    assert!(*h.bot.shared.config.v.buff_bot.enabled.get());
    assert!(h.flag("BuffBotEnabled"));
    assert!(h.saved_config().contains("<Enabled>True</Enabled>"));
    assert_eq!(h.echoes(), ["Config/BuffBot/Enabled = True"]);
    h.check("RespondUnknown", false);
    assert!(!*h.bot.shared.config.v.bot.respond_to_unknown_commands.get());
    h.check("FastCast", true);
    assert!(*h.bot.shared.config.v.bot.fast_cast_self_buffs.get());
    // A change from elsewhere (a /dtb command) shows.
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.tinkering.enabled, true);
    });
    h.run(300);
    assert!(h.flag("TinkerBotEnabled"));
}

#[test]
fn the_craft_bot_checkbox_follows_the_portal_setting_as_the_original_did() {
    let mut h = Harness::new(|_| {});
    h.check("CraftBotEnabled", true);
    assert!(h.flag("CraftBotEnabled"));
    // The original bound the craft box to the portal setting's changes.
    h.check("PortalBotEnabled", true);
    h.check("PortalBotEnabled", false);
    assert!(!h.flag("CraftBotEnabled"));
    assert!(*h.bot.shared.config.v.craft_bot.enabled.get());
}

#[test]
fn text_boxes_commit_when_left_and_keep_a_bad_number() {
    let mut h = Harness::new(|_| {});
    h.click("ShowTabBot");
    assert_eq!(h.text("LimitBuffLevel"), "7");
    // Typing shows; nothing is set until the box is left.
    h.act("TypeLimitBuffLevel", Av::Text("5".into()));
    assert_eq!(
        *h.bot.shared.config.v.buff_bot.limit_buff_other_level.get(),
        7
    );
    h.act("CommitLimitBuffLevel", Av::Text("5".into()));
    assert_eq!(
        *h.bot.shared.config.v.buff_bot.limit_buff_other_level.get(),
        5
    );
    assert_eq!(h.text("LimitBuffLevel"), "5");
    assert_eq!(h.echoes(), ["Config/BuffBot/LimitBuffLevel = 5"]);
    // A bad number re-submits the setting's value: no change, the box
    // keeps what was typed until the setting moves.
    h.type_and_leave("LimitBuffLevel", "abc");
    assert_eq!(
        *h.bot.shared.config.v.buff_bot.limit_buff_other_level.get(),
        5
    );
    assert_eq!(h.text("LimitBuffLevel"), "abc");
    assert!(h.echoes().is_empty());
    // The validator refuses 9 with its echo.
    h.type_and_leave("LimitBuffLevel", "9");
    assert_eq!(
        *h.bot.shared.config.v.buff_bot.limit_buff_other_level.get(),
        5
    );
    assert_eq!(
        h.echoes(),
        ["Cannot set Config/BuffBot/LimitBuffLevel to 9: Should not be greater than 8"]
    );
    h.type_and_leave("LimitBuffLevel", " 3 ");
    assert_eq!(
        *h.bot.shared.config.v.buff_bot.limit_buff_other_level.get(),
        3
    );
    assert_eq!(h.text("LimitBuffLevel"), "3");

    // Text settings take the text as typed.
    h.click("ShowBotPortal");
    h.type_and_leave("PrimaryLocation", "Holtburg");
    assert_eq!(
        h.bot
            .shared
            .config
            .v
            .portals
            .primary_portal_tie_location
            .get(),
        "Holtburg"
    );
    h.type_and_leave("SecondaryHeading", "270");
    assert_eq!(
        *h.bot.shared.config.v.portals.secondary_portal_heading.get(),
        270
    );
}

#[test]
fn the_sticky_distance_reverts_a_bad_number() {
    let mut h = Harness::new(|_| {});
    h.click("ShowTabNav");
    let before = h.text("StickyMaxDistance");
    h.act("TypeStickyMaxDistance", Av::Text("far".into()));
    assert_eq!(h.text("StickyMaxDistance"), "far");
    h.act("CommitStickyMaxDistance", Av::Text("far".into()));
    assert_eq!(h.text("StickyMaxDistance"), before);
    h.type_and_leave("StickyMaxDistance", "2.5");
    assert!((h.bot.shared.config.v.bot.sticky_spot_max_distance.get() - 2.5).abs() < 1e-9);
    assert_eq!(h.text("StickyMaxDistance"), "2.5");
}

#[test]
fn the_sliders_set_mana_and_stamina_with_their_labels() {
    let mut h = Harness::new(|_| {});
    h.click("ShowTabBot");
    assert_eq!(h.text("ManaAtText"), "50%");
    h.act("SetManaAt", Av::Float(42.4));
    assert_eq!(*h.bot.shared.config.v.buff_bot.get_mana_at.get(), 42);
    assert_eq!(h.text("ManaAtText"), "42%");
    assert_eq!(h.value("ManaAt"), TypedValue::Float(42.0));
    h.act("SetStaminaAt", Av::Float(80.0));
    assert_eq!(*h.bot.shared.config.v.buff_bot.get_stamina_at.get(), 80);
    assert_eq!(h.text("StaminaAtText"), "80%");
}

const SWORD: i32 = 0x7000_0001;
const ROBE: i32 = 0x7000_0002;
const RING: i32 = 0x7000_0003;
const GEM: i32 = 0x7000_0004;
const LEATHER: i32 = 0x7000_0005;

fn equipped() -> impl FnOnce(&mut dothingsbot::game::fake::FakeGame) {
    |g| {
        g.add_object(item(SWORD, "Sword").with_long(LongKey::Slot, -1));
        g.add_object(item(ROBE, "Robe").with_long(LongKey::Slot, -1));
        g.add_object(item(RING, "Ring").with_long(LongKey::Slot, 3));
        g.add_object(item(GEM, "Portal Gem").with_long(LongKey::Slot, 4));
        g.add_object(item(LEATHER, "Infinite Leather").with_long(LongKey::Slot, 5));
    }
}

#[test]
fn equipment_lists_add_the_selection_or_what_is_wielded_and_remove_a_clicked_row() {
    let mut h = Harness::new(equipped());
    h.click("ShowTabEquipment");
    h.click("ShowEqBuffing");
    h.port.game.selection = Some(RING);
    h.click("AddSelectedEquip");
    assert_eq!(h.bot.shared.config.v.equipment.buffing.get(), &[RING]);
    assert_eq!(h.texts("EquipNames"), ["Ring"]);
    assert_eq!(h.texts("EquipIds"), [RING.to_string()]);
    assert_eq!(
        h.uints_of(Win::Main, "EquipIcons"),
        [dothingsbot::game::to_sdk_id(RING)]
    );
    // Add Equipped replaces the list with what is wielded.
    h.echoes();
    h.click("AddEquippedEquip");
    assert_eq!(
        h.bot.shared.config.v.equipment.buffing.get(),
        &[SWORD, ROBE]
    );
    assert_eq!(h.echoes(), ["Adding: Sword", "Adding: Robe"]);
    assert_eq!(h.texts("EquipNames"), ["Sword", "Robe"]);
    // A click removes the row.
    h.row("RemoveEquip", 0);
    assert_eq!(h.bot.shared.config.v.equipment.buffing.get(), &[ROBE]);
    // The other tabs' lists are their own.
    h.click("ShowEqIdle");
    assert!(h.texts("EquipNames").is_empty());
    // Nothing selected: logged, nothing added.
    h.port.game.selection = None;
    h.click("AddSelectedEquip");
    assert!(h.bot.shared.config.v.equipment.idle.get().is_empty());
}

#[test]
fn unknown_items_are_dropped_from_the_lists_with_the_original_echoes() {
    let mut h = Harness::new(equipped());
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(
            cx.game,
            log,
            |v| &mut v.equipment.crafting,
            vec![111, SWORD, 222],
        );
    });
    h.run(60);
    // The Crafting page says "buffing", as the original.
    assert_eq!(
        h.echoes(),
        [
            "Removing unknown item from buffing equipment list: 111",
            "Removing unknown item from buffing equipment list: 222"
        ]
    );
    assert_eq!(h.bot.shared.config.v.equipment.crafting.get(), &[SWORD]);
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.infinite_item_ids, vec![333]);
    });
    h.run(60);
    assert_eq!(
        h.echoes(),
        ["Removing unknown item from idle equipment list: 333"]
    );
}

#[test]
fn the_infinites_page_takes_only_the_supported_items() {
    let mut h = Harness::new(equipped());
    h.click("ShowTabBot");
    h.click("ShowBotInfinites");
    h.port.game.selection = Some(RING);
    h.click("AddInfinite");
    assert_eq!(
        h.echoes(),
        [
            "Error: Invalid item. Supported items are: Infinite Leather, Infinite Elaborate Dried Rations, Infinite Simple Dried Rations, Perennial Argenory Dye, Perennial Berimphur Dye, Perennial Botched Dye, Perennial Colban Dye, Perennial Hennacin Dye, Perennial Lapyan Dye, Perennial Minalim Dye, Perennial Relanim Dye, Perennial Thananim Dye, Perennial Verdalim Dye"
        ]
    );
    h.port.game.selection = Some(LEATHER);
    h.click("AddInfinite");
    assert_eq!(
        h.bot.shared.config.v.bot.infinite_item_ids.get(),
        &[LEATHER]
    );
    assert_eq!(h.texts("InfiniteNames"), ["Infinite Leather"]);
    h.row("RemoveInfinite", 0);
    assert!(h.bot.shared.config.v.bot.infinite_item_ids.get().is_empty());
}

#[test]
fn portal_gems_are_checked_in_order_added_listed_and_deleted() {
    let mut h = Harness::new(equipped());
    h.click("ShowTabBot");
    h.click("ShowBotPortal");
    h.act("TypeGemHeading", Av::Text("400".into()));
    h.click("AddGem");
    assert_eq!(h.echoes(), ["Invalid heading, must be between 0 and 360"]);
    h.act("TypeGemHeading", Av::Text("90".into()));
    h.click("AddGem");
    assert_eq!(
        h.echoes(),
        [
            "You must enter something in the command textbox. This is what the user needs to tell you in order for you to use the gem you want to add."
        ]
    );
    h.act("TypeGemCommand", Av::Text("hub town".into()));
    h.click("AddGem");
    assert_eq!(h.echoes(), ["Commands must not contain spaces"]);
    h.act("TypeGemCommand", Av::Text(" h|ub ".into()));
    h.port.game.selection = None;
    h.click("AddGem");
    assert_eq!(h.echoes(), ["No item is currently selected."]);
    h.port.game.selection = Some(0x7000_0999);
    h.click("AddGem");
    assert_eq!(
        h.echoes(),
        ["Something went wrong, couldn't find selected item."]
    );
    h.port.game.selection = Some(GEM);
    h.click("AddGem");
    let gems = h.bot.shared.config.v.portals.portal_gems.get().clone();
    assert_eq!(
        gems.last().unwrap(),
        &format!("hub|Portal Gem|90|{}", 0x1234)
    );
    // The boxes are cleared.
    assert_eq!(h.text("GemCommand"), "");
    assert_eq!(h.text("GemHeading"), "0");
    let n = gems.len();
    assert_eq!(h.texts("GemCommands").last().unwrap(), "hub");
    assert_eq!(h.texts("GemNames").last().unwrap(), "Portal Gem");
    assert_eq!(h.texts("GemHeadings").last().unwrap(), "90");
    assert_eq!(
        *h.uints_of(Win::Main, "GemIcons").last().unwrap(),
        0x0600_0000 + 0x1234
    );
    assert_eq!(h.uints_of(Win::Main, "GemDeletes"), vec![DELETE_ICON; n]);
    // The delete icon removes the row's entry; a click elsewhere does not.
    h.row("GemClicked", i32::try_from(n - 1).unwrap());
    assert_eq!(h.bot.shared.config.v.portals.portal_gems.get().len(), n);
    h.row("RemoveGem", i32::try_from(n - 1).unwrap());
    assert_eq!(h.bot.shared.config.v.portals.portal_gems.get().len(), n - 1);
}

#[test]
fn the_nav_page_sets_the_sticky_point_from_the_characters_position() {
    let mut h = Harness::new(|g| {
        g.position = Some(Position {
            north_south: -12.345,
            east_west: 45.678,
            ..Position::default()
        });
    });
    h.click("ShowTabNav");
    // Navigation is on by default and there was no spot: the page took the
    // current one when it was built. (Math.Round(12.345, 2) is 12.34: the
    // double is a little under 12.345.)
    assert!(h.flag("EnableNav"));
    assert!((h.bot.shared.config.v.bot.sticky_spot_ns.get() + 12.345).abs() < 1e-9);
    assert_eq!(h.text("StickyPoint"), "12.34S, 45.68E");
    // Turning navigation on with no spot takes the current one.
    h.check("EnableNav", false);
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ns, 0.0);
        config.set(cx.game, log, |v| &mut v.bot.sticky_spot_ew, 0.0);
    });
    h.run(300);
    assert_eq!(h.text("StickyPoint"), "0S, 0W");
    h.port.game.position = Some(Position {
        north_south: 3.0,
        east_west: 4.5,
        ..Position::default()
    });
    h.check("EnableNav", true);
    assert_eq!(h.text("StickyPoint"), "3N, 4.5E");
    h.port.game.position = Some(Position {
        north_south: 1.0,
        east_west: -2.0,
        ..Position::default()
    });
    h.click("SetStickyPoint");
    assert_eq!(h.text("StickyPoint"), "1N, 2W");
}

#[test]
fn announcements_are_added_and_removed() {
    let mut h = Harness::new(|_| {});
    h.click("ShowTabAnnouncements");
    let before = h.bot.shared.config.v.announcements.messages.get().clone();
    assert_eq!(h.text("NewAnnouncement"), "/s ");
    h.act("TypeNewAnnouncement", Av::Text(String::new()));
    h.click("AddAnnouncement");
    assert_eq!(h.echoes(), ["Announcement message cannot be blank"]);
    assert_eq!(h.text("NewAnnouncement"), "/s ");
    h.act("TypeNewAnnouncement", Av::Text("/s Buffs here!".into()));
    h.click("AddAnnouncement");
    let after = h.bot.shared.config.v.announcements.messages.get().clone();
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after.last().unwrap(), "/s Buffs here!");
    assert_eq!(h.texts("Announcements"), after);
    assert_eq!(h.text("NewAnnouncement"), "/s ");
    h.row("RemoveAnnouncement", 0);
    assert_eq!(
        h.bot.shared.config.v.announcements.messages.get(),
        &after[1..]
    );
    h.check("AnnouncementsEnabled", true);
    assert!(*h.bot.shared.config.v.announcements.enabled.get());
    h.type_and_leave("AnnounceInterval", "30");
    assert_eq!(*h.bot.shared.config.v.announcements.spam_interval.get(), 30);
}

#[test]
fn the_log_pages_list_newest_first_and_clear_through_the_confirm_popup() {
    let mut h = Harness::new(|g| {
        g.data.insert(
            "Coldeve/Bot/messages.txt".into(),
            b"24/01/02 3:04|Horan|hello\r\n24/01/02 3:05|Horan|again\r\nbroken line\r\n".to_vec(),
        );
        g.data_root_description = Some("C:/Data".into());
    });
    h.click("ShowTabLogs");
    assert_eq!(h.texts("LogTexts"), ["again", "hello"]);
    assert_eq!(h.texts("LogNames"), ["Horan", "Horan"]);
    assert_eq!(h.texts("LogTimes"), ["24/01/02 3:05", "24/01/02 3:04"]);
    h.click("ShowLogGifts");
    assert_eq!(h.texts("LogTexts"), ["No gifts received"]);
    assert_eq!(h.texts("LogNames"), [""]);

    // Open copies the file's path.
    h.click("OpenLog");
    assert_eq!(h.clipboard(), ["C:/Data/Coldeve/Bot/gifts.txt"]);
    assert_eq!(
        h.echoes(),
        ["Copied to the clipboard: C:/Data/Coldeve/Bot/gifts.txt"]
    );

    // Clear asks first; Cancel keeps the file.
    h.click("ShowLogMessages");
    h.click("ClearLog");
    assert!(h.shown(Win::Confirm));
    assert_eq!(
        h.text_of(Win::Confirm, "ConfirmText"),
        "Are you sure you want to clear the messages log file?  This action cannot be undone."
    );
    h.act_on(Win::Confirm, "Cancel", Av::None);
    assert!(!h.shown(Win::Confirm));
    assert_eq!(h.texts("LogTexts").len(), 2);
    h.click("ClearLog");
    h.act_on(Win::Confirm, "Confirm", Av::None);
    assert!(!h.shown(Win::Confirm));
    assert_eq!(
        h.port.game.data_text("Coldeve/Bot/messages.txt").unwrap(),
        ""
    );
    assert_eq!(h.texts("LogTexts"), ["No messages received"]);
    assert_eq!(h.echoes(), ["Messages log file has been cleared."]);
}

#[test]
fn a_new_message_shows_in_the_log_page() {
    let mut h = Harness::new(|_| {});
    common::send_tell(&mut h.bot, &mut h.port.game, "Horan", "message hi there");
    // The bot is not running, so the message page does not log it.
    h.run(300);
    h.click("ShowTabLogs");
    assert_eq!(h.texts("LogTexts"), ["No messages received"]);
    h.check("BotEnabled", true);
    common::send_tell(&mut h.bot, &mut h.port.game, "Horan", "message hi there");
    h.run(300);
    assert_eq!(h.texts("LogTexts"), ["hi there"]);
}

#[test]
fn the_main_page_link_copies_the_issues_address() {
    let mut h = Harness::new(|_| {});
    h.click("OpenIssues");
    assert_eq!(
        h.clipboard(),
        ["https://gitlab.com/trevis/dothingsbot/issues"]
    );
    assert_eq!(
        h.echoes(),
        ["Copied to the clipboard: https://gitlab.com/trevis/dothingsbot/issues"]
    );
}

#[test]
fn the_low_component_boxes_check_their_numbers() {
    let mut h = Harness::new(|_| {});
    h.click("ShowTabConfig");
    assert_eq!(h.text("CompName0"), "Prismatic");
    assert_eq!(h.text("CompName1"), "Mana");
    assert_eq!(h.text("CompName8"), "Lead");
    assert_eq!(h.value("CompIcon0"), TypedValue::Uint(0x0600_0000 + 9770));
    let level = h.text("Comp0");
    h.act("TypeComp0", Av::Text("lots".into()));
    h.act("CommitComp0", Av::Text("lots".into()));
    assert_eq!(h.echoes(), ["Invalid number for Prismatic Taper"]);
    assert_eq!(h.text("Comp0"), level);
    h.act("TypeComp1", Av::Text("25".into()));
    h.act("CommitComp1", Av::Text("25".into()));
    assert_eq!(*h.bot.shared.config.v.bot.mana_scarab_low_count.get(), 25);
    assert_eq!(h.text("Comp1"), "25");
    h.type_and_leave("DefaultHeading", "90");
    assert_eq!(*h.bot.shared.config.v.bot.default_heading.get(), 90);
    h.type_and_leave("MonsterDistance", "40");
    assert_eq!(
        *h.bot
            .shared
            .config
            .v
            .bot
            .dangerous_monster_logoff_distance
            .get(),
        40
    );
    h.check("ResetCommand", true);
    assert!(*h.bot.shared.config.v.bot.enable_reset_command.get());
}

#[test]
fn the_lost_items_page_shows_the_scans_rows_and_starts_a_scan() {
    let mut h = Harness::new(equipped());
    h.click("ShowTabLogs");
    h.click("ShowLogLostItems");
    assert!(h.texts("LostOwners").is_empty());
    // A scan's rows show when it finds them.
    let s = &mut h.bot.shared.lost_items;
    s.rows.push(LostItemRow {
        player: "Horan".into(),
        icon: 0x0600_1234,
        name: "Sword".into(),
    });
    s.revision += 1;
    h.run(300);
    assert_eq!(h.texts("LostOwners"), ["Horan"]);
    assert_eq!(h.texts("LostNames"), ["Sword"]);
    assert_eq!(h.uints_of(Win::Main, "LostIcons"), [0x0600_1234]);
    // The button scans every player file.
    h.port
        .game
        .data
        .insert("Coldeve/Bot/users/Horan.json".into(), b"{}".to_vec());
    h.click("ScanLostItems");
    assert!(h.texts("LostOwners").is_empty());
    assert_eq!(
        h.echoes(),
        ["Scanning 1 player data files for lost items, this will take about 0s"]
    );
}
#[test]
fn the_profile_buttons_open_the_manager_in_their_mode() {
    let mut h = Harness::new(|_| {});
    assert!(!h.shown(Win::Profiles));
    h.click("ManageBotProfiles");
    assert!(h.shown(Win::Profiles));
    assert!(!h.flag_of(Win::Profiles, "BuffMode"));
    assert_eq!(
        h.texts_of(Win::Profiles, "Profiles"),
        ["buff", "idle", "tinker"]
    );
    h.click("ManageBuffProfiles");
    assert!(h.flag_of(Win::Profiles, "BuffMode"));
}

#[test]
fn a_closed_window_is_redrawn_when_it_opens() {
    let mut h = Harness::new(|_| {});
    h.show(Win::Main, false);
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(cx.game, log, |v| &mut v.portals.enabled, true);
    });
    h.run(600);
    assert!(!h.flag("PortalBotEnabled"));
    h.show(Win::Main, true);
    h.run(300);
    assert!(h.flag("PortalBotEnabled"));
}

/// The comma golden `config.xml` whose only decimal is the sticky spot's
/// north/south (any decimal value shows the machine's separator).
fn comma_config() -> Vec<u8> {
    common::golden_text("config_comma_fresh.xml")
        .replace(
            "<RecompVendorSellRate>1,4</RecompVendorSellRate>",
            "<RecompVendorSellRate>2</RecompVendorSellRate>",
        )
        .replace(
            "<StickySpotNS>0</StickySpotNS>",
            "<StickySpotNS>-12,5</StickySpotNS>",
        )
        .into_bytes()
}

#[test]
fn a_decimal_comma_culture_reads_the_nav_box_and_echoes_with_commas() {
    let mut h = Harness::new(|g| {
        g.data
            .insert("Coldeve/Bot/config.xml".to_owned(), comma_config());
    });
    h.click("ShowTabNav");
    h.echoes();
    // `.` groups thousands, `,` is the decimal separator.
    h.type_and_leave("StickyMaxDistance", "1.234,5");
    assert!((h.bot.shared.config.v.bot.sticky_spot_max_distance.get() - 1234.5).abs() < 1e-9);
    assert!(
        h.echoes()
            .contains(&"Config/Bot/StickySpotMaxDistance = 1234,5".to_owned())
    );
    assert!(
        h.saved_config()
            .contains("<StickySpotMaxDistance>1234,5</StickySpotMaxDistance>")
    );
    // The box shows the value invariantly; read back in the culture, its
    // `.` is a thousands separator (the original's quirk).
    assert_eq!(h.text("StickyMaxDistance"), "1234.5");
    h.type_and_leave("StickyMaxDistance", "2.5");
    assert!((h.bot.shared.config.v.bot.sticky_spot_max_distance.get() - 25.0).abs() < 1e-9);
}

#[test]
fn with_no_decimal_in_config_xml_the_separator_is_a_point() {
    let mut h = Harness::new(|g| {
        let text = common::golden_text("config_comma_fresh.xml").replace(
            "<RecompVendorSellRate>1,4</RecompVendorSellRate>",
            "<RecompVendorSellRate>2</RecompVendorSellRate>",
        );
        g.data
            .insert("Coldeve/Bot/config.xml".to_owned(), text.into_bytes());
    });
    h.click("ShowTabNav");
    h.echoes();
    h.type_and_leave("StickyMaxDistance", "2,5");
    assert!((h.bot.shared.config.v.bot.sticky_spot_max_distance.get() - 25.0).abs() < 1e-9);
    h.type_and_leave("StickyMaxDistance", "2.5");
    assert!(
        h.echoes()
            .contains(&"Config/Bot/StickySpotMaxDistance = 2.5".to_owned())
    );
    assert!(
        h.saved_config()
            .contains("<StickySpotMaxDistance>2.5</StickySpotMaxDistance>")
    );
}

#[test]
fn a_log_with_lines_but_no_rows_shows_nothing_and_breaks_split_as_read_line_did() {
    let mut h = Harness::new(|g| {
        g.data.insert(
            "Coldeve/Bot/messages.txt".into(),
            b"broken line\r\nalso|broken\r\n".to_vec(),
        );
        g.data.insert(
            "Coldeve/Bot/gifts.txt".into(),
            b"t1|Horan|Pyreal\rt2|Horan|Taper\nnot|a|row|here".to_vec(),
        );
    });
    h.click("ShowTabLogs");
    // Lines, none of three parts: no rows, and no "No messages received".
    assert!(h.texts("LogTexts").is_empty());
    h.click("ShowLogGifts");
    assert_eq!(h.texts("LogTexts"), ["Taper", "Pyreal"]);
}

#[test]
fn an_unknown_item_first_in_a_list_shows_the_rest_with_the_last_twice() {
    let mut h = Harness::new(equipped());
    h.bot.with(&mut h.port.game, |_, cx| {
        let Shared { config, log, .. } = &mut *cx.bot;
        config.set(
            cx.game,
            log,
            |v| &mut v.equipment.crafting,
            vec![111, SWORD, ROBE],
        );
        config.set(
            cx.game,
            log,
            |v| &mut v.bot.infinite_item_ids,
            vec![333, LEATHER],
        );
    });
    h.run(60);
    h.click("ShowTabEquipment");
    h.click("ShowEqCrafting");
    // The removal's refresh ran inside the first: Sword, Robe, then the
    // outer refresh's Robe again.
    assert_eq!(
        h.bot.shared.config.v.equipment.crafting.get(),
        &[SWORD, ROBE]
    );
    assert_eq!(h.texts("EquipNames"), ["Sword", "Robe", "Robe"]);
    assert_eq!(
        h.texts("EquipIds"),
        [SWORD.to_string(), ROBE.to_string(), ROBE.to_string()]
    );
    // Clicking the third row removes nothing (the list has two).
    h.row("RemoveEquip", 2);
    assert_eq!(
        h.bot.shared.config.v.equipment.crafting.get(),
        &[SWORD, ROBE]
    );
    // A lone item after the unknown one is listed once (the outer run
    // ends).
    h.click("ShowTabBot");
    h.click("ShowBotInfinites");
    assert_eq!(h.texts("InfiniteNames"), ["Infinite Leather"]);
}

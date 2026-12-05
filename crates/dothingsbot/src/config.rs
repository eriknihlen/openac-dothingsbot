//! Every setting of DoThingsBot's `Config` class (§6.3): its path in
//! `config.xml`, its description (the comment written before it), its
//! default and its validators; and MagTools' `Setting<T>` behaviour when one
//! changes (validate, skip when equal, echo `{path} = {value}`, write).

use crate::game::{Game, ObjectId};
use crate::settings_file::{self, SettingsFile};
use crate::util::{self, Log};

/// The root element of `config.xml`.
pub const ROOT: &str = "DoThingsBot";

/// A validator (`Config.Validate*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validator {
    /// `ValidatePositiveNumber`: not below 0.
    Positive,
    /// `ValidateHeading`: 0 to 360.
    Heading,
    /// `ValidateSpellLevel`: 1 to 8.
    SpellLevel,
    /// `ValidateVendorRate`: 1 to 2.
    VendorRate,
    /// `ValidatePercentage`: 0 to 100.
    Percentage,
}

impl Validator {
    /// The reason it refuses `value`, none when it accepts it. Each later
    /// check overrides an earlier reason, as `Invalidate` did.
    fn check(self, value: f64) -> Option<&'static str> {
        let mut reason = None;
        let (low, high, low_reason, high_reason) = match self {
            Self::Positive => (0.0, f64::INFINITY, "Should not be less than 0", ""),
            Self::Heading => (
                0.0,
                360.0,
                "Should not be less than 0",
                "Should not be greater than 360",
            ),
            Self::SpellLevel => (
                1.0,
                8.0,
                "Should not be less than 1",
                "Should not be greater than 8",
            ),
            Self::VendorRate => (
                1.0,
                2.0,
                "Should not be less than 1",
                "Should not be greater than 2",
            ),
            Self::Percentage => (
                0.0,
                100.0,
                "Should not be less than 0",
                "Should not be greater than 100",
            ),
        };
        if value < low {
            reason = Some(low_reason);
        }
        if value > high {
            reason = Some(high_reason);
        }
        reason
    }
}

/// A value a setting holds.
pub trait SettingValue: Clone + PartialEq + std::fmt::Debug {
    /// Reads it (`GetSetting<T>`), inserting the default when missing.
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self;
    /// Writes it (`PutSetting<T>`).
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    );
    /// The echo text (`value.ToString()`); none for lists (not echoed, and
    /// always written even when unchanged).
    fn display(&self) -> Option<String>;
    /// The number a validator checks.
    fn number(&self) -> Option<f64> {
        None
    }
}

impl SettingValue for bool {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        file.get_scalar(
            game,
            log,
            path,
            *default,
            help,
            settings_file::parse_bool,
            |v| settings_file::bool_text(*v),
        )
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        file.put_scalar(
            game,
            log,
            path,
            &settings_file::bool_text(*self),
            help,
            save,
        );
    }
    fn display(&self) -> Option<String> {
        Some(settings_file::bool_text(*self))
    }
}

impl SettingValue for i32 {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        file.get_scalar(
            game,
            log,
            path,
            *default,
            help,
            settings_file::parse_int,
            ToString::to_string,
        )
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        file.put_scalar(game, log, path, &self.to_string(), help, save);
    }
    fn display(&self) -> Option<String> {
        Some(self.to_string())
    }
    fn number(&self) -> Option<f64> {
        Some(f64::from(*self))
    }
}

impl SettingValue for f64 {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        // A file written under a comma culture keeps its commas.
        if let Some(text) = file.scalar_text(path)
            && text.contains(',')
            && !text.contains('.')
            && settings_file::parse_double(&text).is_ok()
        {
            file.decimal_comma = true;
        }
        let comma = file.decimal_comma;
        file.get_scalar(
            game,
            log,
            path,
            *default,
            help,
            settings_file::parse_double,
            move |v| settings_file::double_text(*v, comma),
        )
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        let text = settings_file::double_text(*self, file.decimal_comma);
        file.put_scalar(game, log, path, &text, help, save);
    }
    fn display(&self) -> Option<String> {
        Some(util::double_g(*self))
    }
    fn number(&self) -> Option<f64> {
        Some(*self)
    }
}

impl SettingValue for String {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        file.get_scalar(
            game,
            log,
            path,
            default.clone(),
            help,
            |t| Ok(t.to_owned()),
            Clone::clone,
        )
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        file.put_scalar(game, log, path, self, help, save);
    }
    fn display(&self) -> Option<String> {
        Some(self.clone())
    }
}

impl SettingValue for Vec<i32> {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        file.get_int_list(game, log, path, default, help)
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        let texts: Vec<String> = self.iter().map(ToString::to_string).collect();
        file.put_list(game, log, path, &texts, help, save);
    }
    fn display(&self) -> Option<String> {
        None
    }
}

impl SettingValue for Vec<String> {
    fn read(
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &Self,
        help: &str,
    ) -> Self {
        file.get_string_list(game, log, path, default, help)
    }
    fn store(
        &self,
        file: &mut SettingsFile,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
        save: bool,
    ) {
        file.put_list(game, log, path, self, help, save);
    }
    fn display(&self) -> Option<String> {
        None
    }
}

/// One setting (`Setting<T>`).
#[derive(Debug, Clone)]
pub struct Setting<T> {
    /// Its path (`Config/Bot/Enabled`).
    pub path: &'static str,
    /// Its description (the comment's text).
    pub description: &'static str,
    /// Its default.
    pub default: T,
    /// Its validators.
    pub validators: &'static [Validator],
    value: T,
}

impl<T: SettingValue> Setting<T> {
    fn new(
        path: &'static str,
        description: &'static str,
        default: T,
        validators: &'static [Validator],
    ) -> Self {
        Self {
            path,
            description,
            value: default.clone(),
            default,
            validators,
        }
    }

    /// Its value.
    pub fn get(&self) -> &T {
        &self.value
    }

    fn load(mut self, file: &mut SettingsFile, game: &mut dyn Game, log: &mut Log) -> Self {
        self.value = T::read(file, game, log, self.path, &self.default, self.description);
        self
    }
}

/// The `Config.Bot` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct BotSettings {
    pub enabled: Setting<bool>,
    pub default_heading: Setting<i32>,
    pub location: Setting<String>,
    pub respond_to_unknown_commands: Setting<bool>,
    pub dont_resend_duplicate_messages_window: Setting<i32>,
    pub buff_refresh_time: Setting<i32>,
    pub recomp_vendor_sell_rate: Setting<f64>,
    pub fast_cast_self_buffs: Setting<bool>,
    pub announce_low_components: Setting<bool>,
    pub announce_low_components_after_job: Setting<bool>,
    pub enable_reset_command: Setting<bool>,
    pub enable_sticky_spot: Setting<bool>,
    pub sticky_spot_max_distance: Setting<f64>,
    pub sticky_spot_ns: Setting<f64>,
    pub sticky_spot_ew: Setting<f64>,
    pub prismatic_taper_low_count: Setting<i32>,
    pub lead_scarab_low_count: Setting<i32>,
    pub iron_scarab_low_count: Setting<i32>,
    pub copper_scarab_low_count: Setting<i32>,
    pub silver_scarab_low_count: Setting<i32>,
    pub gold_scarab_low_count: Setting<i32>,
    pub pyreal_scarab_low_count: Setting<i32>,
    pub platinum_scarab_low_count: Setting<i32>,
    pub mana_scarab_low_count: Setting<i32>,
    pub dangerous_monster_logoff_distance: Setting<i32>,
    pub harmless_monster_weenies: Setting<Vec<i32>>,
    pub infinite_item_ids: Setting<Vec<i32>>,
}

/// The `Config.Announcements` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct AnnouncementSettings {
    pub enabled: Setting<bool>,
    pub enable_stat_spam: Setting<bool>,
    pub startup_message: Setting<String>,
    pub spam_interval: Setting<i32>,
    pub messages: Setting<Vec<String>>,
}

/// The `Config.Portals` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct PortalSettings {
    pub enabled: Setting<bool>,
    pub primary_portal_tie_location: Setting<String>,
    pub primary_portal_heading: Setting<i32>,
    pub primary_portal_extra_command: Setting<String>,
    pub secondary_portal_tie_location: Setting<String>,
    pub secondary_portal_heading: Setting<i32>,
    pub secondary_portal_extra_command: Setting<String>,
    pub portal_gems: Setting<Vec<String>>,
    pub portal_gem_low_count: Setting<i32>,
}

/// The `Config.Tinkering` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct TinkeringSettings {
    pub enabled: Setting<bool>,
    pub keep_equipment_on_delay: Setting<i32>,
    pub skip_max_success_confirmation: Setting<bool>,
}

/// The `Config.Equipment` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct EquipmentSettings {
    pub idle: Setting<Vec<i32>>,
    pub buffing: Setting<Vec<i32>>,
    pub tinkering: Setting<Vec<i32>>,
    pub crafting: Setting<Vec<i32>>,
}

/// The `Config.BuffBot` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct BuffBotSettings {
    pub enabled: Setting<bool>,
    pub enable_tree_stats_buffs: Setting<bool>,
    pub enable_single_buffs: Setting<bool>,
    pub always_enable_banes: Setting<bool>,
    /// `LimitBuffOtherLevel` (path `Config/BuffBot/LimitBuffLevel`).
    pub limit_buff_other_level: Setting<i32>,
    pub get_mana_at: Setting<i32>,
    pub get_stamina_at: Setting<i32>,
}

/// The `Config.CraftBot` settings.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct CraftBotSettings {
    pub enabled: Setting<bool>,
    pub pause_session_for_other_jobs: Setting<bool>,
    pub limit_crafting_sessions_to_seconds: Setting<i32>,
    pub skip_max_success_confirmation: Setting<bool>,
    pub keep_equipment_on_delay: Setting<i32>,
}

/// Every setting.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct Values {
    pub bot: BotSettings,
    pub announcements: AnnouncementSettings,
    pub portals: PortalSettings,
    pub tinkering: TinkeringSettings,
    pub equipment: EquipmentSettings,
    pub buff_bot: BuffBotSettings,
    pub craft_bot: CraftBotSettings,
}

use Validator::{Heading, Percentage, Positive, SpellLevel, VendorRate};

/// The default harmless monster weenies (`Config.cs:85-151`), in order.
pub const DEFAULT_HARMLESS_WEENIES: [i32; 65] = [
    10950, 11508, 11509, 11510, 11511, 12698, 12704, 14, 1617, 1618, 19256, 19257, 19258, 19259,
    19260, 19261, 19262, 19263, 19288, 19291, 19294, 19297, 19436, 205, 206, 21162, 21166, 220,
    24284, 24286, 24937, 25283, 2566, 2567, 25709, 25756, 26676, 26677, 28662, 29332, 29333, 29489,
    29490, 29491, 29504, 35273, 4125, 4126, 4131, 4132, 5, 5429, 5687, 5705, 5760, 5761, 618, 6382,
    70056, 7100, 7101, 7401, 8591, 8595, 949,
];

/// The default announcements (`Config.cs:356-363`), in order.
pub const DEFAULT_ANNOUNCEMENTS: [&str; 6] = [
    "I'm a DoThingsBot. I can tinker/buff/summon portals. Tell me 'help' to get started.",
    "I can buff you! Tell me 'profiles' to see what I can do.",
    "I can tinker your items, just stand nearby and tell me 'tinker'.",
    "I can summon portals! Tell me 'whereto' to see the details.",
    "Is your character on treestats? Just tell me 'buff' and I'll know what to buff you with.",
    "Tell me 'stats' to see bot stats about your character.",
];

impl Values {
    /// Every setting at its default (before `config.xml` is read).
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn defaults() -> Self {
        let heading_help =
            "Default heading while the bot is idle. 0-359. (0=North, 90=East, 180=South, 270=West)";
        Self {
            bot: BotSettings {
                enabled: Setting::new("Config/Bot/Enabled", "Enable the bot", false, &[]),
                default_heading: Setting::new("Config/Bot/DefaultHeading", heading_help, 0, &[Heading, Positive]),
                location: Setting::new(
                    "Config/Bot/Location",
                    "Where in Auberean is your bot? (eg: Holtburg, just east of the lifestone)",
                    "Somewhere in Auberean".to_owned(),
                    &[],
                ),
                respond_to_unknown_commands: Setting::new("Config/Bot/RespondToUnknownCommands", "Respond to unknown commands", true, &[]),
                dont_resend_duplicate_messages_window: Setting::new(
                    "Config/Bot/DontResendDuplicateMessagesWindow",
                    "Don't send repeat messages if they fall within this time window (in seconds)",
                    2,
                    &[],
                ),
                buff_refresh_time: Setting::new(
                    "Config/Bot/BuffRefreshTime",
                    "Refresh buffs if time left falls below this amount before a job request. (in minutes)",
                    5,
                    &[Positive],
                ),
                recomp_vendor_sell_rate: Setting::new(
                    "Config/Bot/RecompVendorSellRate",
                    "The sell rate of the vendor you buy components from (eg treetop is 140% so this should be set to '1.4')",
                    1.4,
                    &[VendorRate, Positive],
                ),
                fast_cast_self_buffs: Setting::new("Config/Bot/FastCastSelfBuffs", "Enable fast casting of self buffs", false, &[]),
                announce_low_components: Setting::new(
                    "Config/Bot/AnnounceLowComponents",
                    "Replace announcements with low component warnings when you are low",
                    true,
                    &[],
                ),
                announce_low_components_after_job: Setting::new(
                    "Config/Bot/AnnounceLowComponentsAfterJob",
                    "Announce low components after a job is finished and you are low",
                    true,
                    &[],
                ),
                enable_reset_command: Setting::new(
                    "Config/Bot/EnableResetCommand",
                    "Allow users to tell the bot 'reset' to force close the client (in case of being stuck)",
                    false,
                    &[],
                ),
                enable_sticky_spot: Setting::new(
                    "Config/Bot/EnableStickySpot",
                    "When enabled, the bot will attempt to stay within StickySpotMaxDistance of the bot starting position",
                    true,
                    &[],
                ),
                sticky_spot_max_distance: Setting::new(
                    "Config/Bot/StickySpotMaxDistance",
                    "Max distance in meters away from the bot starting position until it will attempt to navigate back to its starting position.",
                    1.0,
                    &[],
                ),
                sticky_spot_ns: Setting::new("Config/Bot/StickySpotNS", "NorthSouth coordinates for sticky spot.", 0.0, &[]),
                sticky_spot_ew: Setting::new("Config/Bot/StickySpotEW", "EastWest coordinates for sticky spot.", 0.0, &[]),
                prismatic_taper_low_count: Setting::new(
                    "Config/Bot/PrismaticTaperLowCount",
                    "Warn when Pristmatic Tapers fall below this amount (0 disables)",
                    100,
                    &[Positive],
                ),
                lead_scarab_low_count: Setting::new(
                    "Config/Bot/LeadScarabLowCount",
                    "Warn when Lead Scarabs fall below this amount (0 disables)",
                    0,
                    &[Positive],
                ),
                iron_scarab_low_count: Setting::new(
                    "Config/Bot/IronScarabLowCount",
                    "Warn when Iron Scarabs fall below this amount (0 disables)",
                    0,
                    &[Positive],
                ),
                copper_scarab_low_count: Setting::new(
                    "Config/Bot/CopperScarabLowCount",
                    "Warn when Copper Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                silver_scarab_low_count: Setting::new(
                    "Config/Bot/SilverScarabLowCount",
                    "Warn when Silver Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                gold_scarab_low_count: Setting::new(
                    "Config/Bot/GoldScarabLowCount",
                    "Warn when Gold Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                pyreal_scarab_low_count: Setting::new(
                    "Config/Bot/PyrealScarabLowCount",
                    "Warn when Pyreal Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                platinum_scarab_low_count: Setting::new(
                    "Config/Bot/PlatinumScarabLowCount",
                    "Warn when Platinum Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                mana_scarab_low_count: Setting::new(
                    "Config/Bot/ManaScarabLowCount",
                    "Warn when Mana Scarabs fall below this amount (0 disables)",
                    10,
                    &[Positive],
                ),
                dangerous_monster_logoff_distance: Setting::new(
                    "Config/Bot/DangerousMonsterLogoffDistance",
                    "Log off when dangerous monsters are within this distance in meters (0 disables)",
                    20,
                    &[Positive],
                ),
                harmless_monster_weenies: Setting::new(
                    "Config/Bot/HarmlessMonsterWeenies/wcid",
                    "These monster wcids will be ignored by the dangerous monster logoff functionality",
                    DEFAULT_HARMLESS_WEENIES.to_vec(),
                    &[],
                ),
                infinite_item_ids: Setting::new(
                    "Config/Bot/Infinites/Item",
                    "These item ids (of infinite rares) will be available for use to players",
                    Vec::new(),
                    &[],
                ),
            },
            announcements: AnnouncementSettings {
                enabled: Setting::new("Config/Announcements/Enabled", "Enable startup / periodic announcements", true, &[]),
                enable_stat_spam: Setting::new("Config/Announcements/EnableStatSpam", "Enable stat spam in local chat", true, &[]),
                startup_message: Setting::new(
                    "Config/Announcements/StartupMessage",
                    "Puts a message/command into the chatbox when the bot starts (leave blank for none)",
                    "DoThingsBot Online. I can tinker/buff/summon portals. Tell me 'help' to get started.".to_owned(),
                    &[],
                ),
                spam_interval: Setting::new(
                    "Config/Announcements/SpamInterval",
                    "The interval in minutes that announcements are sent out.",
                    15,
                    &[],
                ),
                messages: Setting::new(
                    "Config/Announcements/Spam/Message",
                    "Announcements go here. It will spam every `Config/Announcements/SpamInterval` seconds.",
                    DEFAULT_ANNOUNCEMENTS.iter().map(|s| (*s).to_owned()).collect(),
                    &[],
                ),
            },
            portals: PortalSettings {
                enabled: Setting::new("Config/Portals/Enabled", "Enable portal bot functionality", false, &[]),
                primary_portal_tie_location: Setting::new(
                    "Config/Portals/PrimaryPortalTieLocation",
                    "Your primary portal tie location (eg: Temple of Enlightenment)",
                    "Somewhere".to_owned(),
                    &[],
                ),
                primary_portal_heading: Setting::new(
                    "Config/Portals/PrimaryPortalHeading",
                    "Heading while summoning your primary portal tie. 0-359. (0=North, 90=East, 180=South, 270=West)",
                    315,
                    &[Heading],
                ),
                primary_portal_extra_command: Setting::new(
                    "Config/Portals/PrimaryPortalExtraCommand",
                    "Bot will also respond to this command to summon primary portal (eg: tn)",
                    String::new(),
                    &[],
                ),
                secondary_portal_tie_location: Setting::new(
                    "Config/Portals/SecondaryPortalTieLocation",
                    "Your secondary portal tie location (eg: Temple of Forgetfulness)",
                    "Somewhere else".to_owned(),
                    &[],
                ),
                secondary_portal_heading: Setting::new(
                    "Config/Portals/SecondaryPortalHeading",
                    "Heading while summoning your secondary portal tie. 0-359. (0=North, 90=East, 180=South, 270=West)",
                    45,
                    &[Heading],
                ),
                secondary_portal_extra_command: Setting::new(
                    "Config/Portals/SecondaryPortalExtraCommand",
                    "Bot will also respond to this command to summon primary portal (eg: tn)",
                    String::new(),
                    &[],
                ),
                portal_gems: Setting::new("Config/Portals/PortalGems/Gem", "Portal Gem summoning commands", Vec::new(), &[]),
                portal_gem_low_count: Setting::new(
                    "Config/Portals/PortalGemLowCount",
                    "Portal Gem low count, 0 disables. Will spam when low.",
                    5,
                    &[],
                ),
            },
            tinkering: TinkeringSettings {
                enabled: Setting::new("Config/Tinkering/Enabled", "Enable tinker bot functionality", true, &[]),
                keep_equipment_on_delay: Setting::new(
                    "Config/Tinkering/KeepEquipmentOnDelay",
                    "How long to keep tinkering equipment equipped after a job is finished (in seconds)",
                    30,
                    &[Positive],
                ),
                skip_max_success_confirmation: Setting::new(
                    "Config/Tinkering/SkipMaxSuccessConfirmation",
                    "Skip user confirmation prompt if success chance is max.",
                    true,
                    &[],
                ),
            },
            equipment: EquipmentSettings {
                idle: Setting::new(
                    "Config/Equipment/Idle/Item",
                    "These item ids will be equipped when you are idle. (everything else will be unequipped)",
                    Vec::new(),
                    &[],
                ),
                buffing: Setting::new(
                    "Config/Equipment/Buffing/Item",
                    "These item ids will be equipped when you are buffing. (everything else will be unequipped)",
                    Vec::new(),
                    &[],
                ),
                tinkering: Setting::new(
                    "Config/Equipment/Tinkering/Item",
                    "These item ids will be equipped when you are tinkering. (everything else will be unequipped)",
                    Vec::new(),
                    &[],
                ),
                crafting: Setting::new(
                    "Config/Equipment/Crafting/Item",
                    "These item ids will be equipped when you are crafting. (everything else will be unequipped)",
                    Vec::new(),
                    &[],
                ),
            },
            buff_bot: BuffBotSettings {
                enabled: Setting::new("Config/BuffBot/Enabled", "Enable buff bot functionality", false, &[]),
                enable_tree_stats_buffs: Setting::new(
                    "Config/BuffBot/EnableTreeStatsBuffs",
                    "Enable treestats buffs when someone tells you 'buffs'",
                    true,
                    &[],
                ),
                enable_single_buffs: Setting::new(
                    "Config/BuffBot/EnableSingleBuffs",
                    "Enable single buffs (strength, focus, war magic, etc)",
                    true,
                    &[],
                ),
                always_enable_banes: Setting::new(
                    "Config/BuffBot/AlwaysEnableBanes",
                    "Enable banes even when target doesn't have a shield equipped. (keep off on GDLE)",
                    false,
                    &[],
                ),
                limit_buff_other_level: Setting::new(
                    "Config/BuffBot/LimitBuffLevel",
                    "Limit buff spell levels to this value",
                    7,
                    &[SpellLevel],
                ),
                get_mana_at: Setting::new(
                    "Config/BuffBot/GetManaAt",
                    "Restore mana when it reaches this percentage",
                    50,
                    &[Percentage],
                ),
                get_stamina_at: Setting::new(
                    "Config/BuffBot/GetStaminaAt",
                    "Restore stamina when it reaches this percentage",
                    50,
                    &[Percentage],
                ),
            },
            craft_bot: CraftBotSettings {
                enabled: Setting::new("Config/CraftBot/Enabled", "Enable craft bot functionality", false, &[]),
                pause_session_for_other_jobs: Setting::new(
                    "Config/CraftBot/PauseSessionForOtherJobs",
                    "If enabled, bot will pause crafting for tinkering/buffbot jobs and resume afterwards.",
                    false,
                    &[],
                ),
                limit_crafting_sessions_to_seconds: Setting::new(
                    "Config/CraftBot/LimitCraftingSessionsToSeconds",
                    "Limit each crafting session to this many seconds.",
                    300,
                    &[Positive],
                ),
                skip_max_success_confirmation: Setting::new(
                    "Config/CraftBot/SkipMaxSuccessConfirmation",
                    "Skip user confirmation prompt if success chance is max.",
                    true,
                    &[],
                ),
                keep_equipment_on_delay: Setting::new(
                    "Config/CraftBot/KeepEquipmentOnDelay",
                    "How long to keep crafting equipment equipped after a job is finished (in seconds)",
                    0,
                    &[Positive],
                ),
            },
        }
    }

    /// `Config.Init`: every setting read in creation order (Bot,
    /// Announcements, Portals, Tinkering, Equipment, BuffBot, CraftBot),
    /// missing ones inserted with their defaults.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn load(file: &mut SettingsFile, game: &mut dyn Game, log: &mut Log) -> Self {
        let d = Self::defaults();
        macro_rules! l {
            ($s:expr) => {
                $s.load(file, game, log)
            };
        }
        let bot = BotSettings {
            enabled: l!(d.bot.enabled),
            default_heading: l!(d.bot.default_heading),
            location: l!(d.bot.location),
            respond_to_unknown_commands: l!(d.bot.respond_to_unknown_commands),
            dont_resend_duplicate_messages_window: l!(d.bot.dont_resend_duplicate_messages_window),
            buff_refresh_time: l!(d.bot.buff_refresh_time),
            recomp_vendor_sell_rate: l!(d.bot.recomp_vendor_sell_rate),
            fast_cast_self_buffs: l!(d.bot.fast_cast_self_buffs),
            announce_low_components: l!(d.bot.announce_low_components),
            announce_low_components_after_job: l!(d.bot.announce_low_components_after_job),
            enable_reset_command: l!(d.bot.enable_reset_command),
            enable_sticky_spot: l!(d.bot.enable_sticky_spot),
            sticky_spot_max_distance: l!(d.bot.sticky_spot_max_distance),
            sticky_spot_ns: l!(d.bot.sticky_spot_ns),
            sticky_spot_ew: l!(d.bot.sticky_spot_ew),
            prismatic_taper_low_count: l!(d.bot.prismatic_taper_low_count),
            lead_scarab_low_count: l!(d.bot.lead_scarab_low_count),
            iron_scarab_low_count: l!(d.bot.iron_scarab_low_count),
            copper_scarab_low_count: l!(d.bot.copper_scarab_low_count),
            silver_scarab_low_count: l!(d.bot.silver_scarab_low_count),
            gold_scarab_low_count: l!(d.bot.gold_scarab_low_count),
            pyreal_scarab_low_count: l!(d.bot.pyreal_scarab_low_count),
            platinum_scarab_low_count: l!(d.bot.platinum_scarab_low_count),
            mana_scarab_low_count: l!(d.bot.mana_scarab_low_count),
            dangerous_monster_logoff_distance: l!(d.bot.dangerous_monster_logoff_distance),
            harmless_monster_weenies: l!(d.bot.harmless_monster_weenies),
            infinite_item_ids: l!(d.bot.infinite_item_ids),
        };
        let announcements = AnnouncementSettings {
            enabled: l!(d.announcements.enabled),
            enable_stat_spam: l!(d.announcements.enable_stat_spam),
            startup_message: l!(d.announcements.startup_message),
            spam_interval: l!(d.announcements.spam_interval),
            messages: l!(d.announcements.messages),
        };
        let portals = PortalSettings {
            enabled: l!(d.portals.enabled),
            primary_portal_tie_location: l!(d.portals.primary_portal_tie_location),
            primary_portal_heading: l!(d.portals.primary_portal_heading),
            primary_portal_extra_command: l!(d.portals.primary_portal_extra_command),
            secondary_portal_tie_location: l!(d.portals.secondary_portal_tie_location),
            secondary_portal_heading: l!(d.portals.secondary_portal_heading),
            secondary_portal_extra_command: l!(d.portals.secondary_portal_extra_command),
            portal_gems: l!(d.portals.portal_gems),
            portal_gem_low_count: l!(d.portals.portal_gem_low_count),
        };
        let tinkering = TinkeringSettings {
            enabled: l!(d.tinkering.enabled),
            keep_equipment_on_delay: l!(d.tinkering.keep_equipment_on_delay),
            skip_max_success_confirmation: l!(d.tinkering.skip_max_success_confirmation),
        };
        let equipment = EquipmentSettings {
            idle: l!(d.equipment.idle),
            buffing: l!(d.equipment.buffing),
            tinkering: l!(d.equipment.tinkering),
            crafting: l!(d.equipment.crafting),
        };
        let buff_bot = BuffBotSettings {
            enabled: l!(d.buff_bot.enabled),
            enable_tree_stats_buffs: l!(d.buff_bot.enable_tree_stats_buffs),
            enable_single_buffs: l!(d.buff_bot.enable_single_buffs),
            always_enable_banes: l!(d.buff_bot.always_enable_banes),
            limit_buff_other_level: l!(d.buff_bot.limit_buff_other_level),
            get_mana_at: l!(d.buff_bot.get_mana_at),
            get_stamina_at: l!(d.buff_bot.get_stamina_at),
        };
        let craft_bot = CraftBotSettings {
            enabled: l!(d.craft_bot.enabled),
            pause_session_for_other_jobs: l!(d.craft_bot.pause_session_for_other_jobs),
            limit_crafting_sessions_to_seconds: l!(d.craft_bot.limit_crafting_sessions_to_seconds),
            skip_max_success_confirmation: l!(d.craft_bot.skip_max_success_confirmation),
            keep_equipment_on_delay: l!(d.craft_bot.keep_equipment_on_delay),
        };
        Self {
            bot,
            announcements,
            portals,
            tinkering,
            equipment,
            buff_bot,
            craft_bot,
        }
    }
}

/// A portal gem entry (`Lib/PortalGem.cs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortalGem {
    /// The gem's item name.
    pub name: String,
    /// The heading to face, degrees.
    pub heading: i32,
    /// Its icon.
    pub icon: i32,
}

/// The settings and their file (`Config` and `SettingsFile`).
#[derive(Debug)]
pub struct Config {
    /// The file.
    pub file: SettingsFile,
    /// The values.
    pub v: Values,
    /// Counts changes (the settings' `Changed` events): a window refreshes
    /// when it moves.
    pub revision: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            file: SettingsFile::default(),
            v: Values::defaults(),
            revision: 0,
        }
    }
}

impl Config {
    /// The login sequence: `SettingsFile.Init(path, "DoThingsBot")`,
    /// `Config.Init()`, `SettingsFile.SaveXmlDocument()`.
    pub fn load(game: &mut dyn Game, log: &mut Log, key: &str) -> Self {
        let mut file = SettingsFile::init(game, log, key, ROOT);
        let v = Values::load(&mut file, game, log);
        file.save(game, log);
        Self {
            file,
            v,
            revision: 0,
        }
    }

    /// `setting.Value = value`: validate (echo why not), skip when equal
    /// (scalars), echo `{path} = {value}` (scalars), write and save, count
    /// the change. Returns whether the value was taken.
    pub fn set<T: SettingValue>(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        select: impl FnOnce(&mut Values) -> &mut Setting<T>,
        value: T,
    ) -> bool {
        let setting = select(&mut self.v);
        let display = value.display();
        if display.is_some() && setting.value == value {
            return false;
        }
        if let Some(n) = value.number() {
            let mut reason = None;
            for v in setting.validators {
                if let Some(r) = v.check(n) {
                    reason = Some(r);
                }
            }
            if let Some(reason) = reason {
                let shown = display.clone().unwrap_or_default();
                log.echo(
                    game,
                    &format!("Cannot set {} to {}: {}", setting.path, shown, reason),
                );
                return false;
            }
        }
        setting.value = value;
        if let Some(text) = display {
            log.echo(game, &format!("{} = {}", setting.path, text));
        }
        let (path, help) = (setting.path, setting.description);
        setting
            .value
            .clone()
            .store(&mut self.file, game, log, path, help, true);
        self.revision += 1;
        true
    }

    // ---- Shorthands the bot reads everywhere. ----

    /// `Config.Bot.Enabled`.
    #[must_use]
    pub fn enabled(&self) -> bool {
        *self.v.bot.enabled.get()
    }

    /// `Config.Portals.GetUniqueGemNames`: the second field of each entry,
    /// each once. An entry without a `|` throws in the original
    /// (`IndexOutOfRangeException`): `Err`.
    ///
    /// # Errors
    /// An entry has no second field.
    pub fn unique_gem_names(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = Vec::new();
        for gem in self.v.portals.portal_gems.get() {
            let name = gem
                .split('|')
                .nth(1)
                .ok_or_else(|| "Index was outside the bounds of the array.".to_owned())?;
            if !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
        }
        Ok(names)
    }

    /// `Config.Portals.PortalGemCommands`: lower-cased command → gem, from
    /// entries of exactly four fields whose heading and icon are ints. The
    /// original checked for a duplicate by the exact text but added the
    /// lower-cased key, so a command differing only in case throws.
    ///
    /// # Errors
    /// Two commands differ only in case (`ArgumentException`).
    pub fn portal_gem_commands(&self) -> Result<Vec<(String, PortalGem)>, String> {
        let mut commands: Vec<(String, PortalGem)> = Vec::new();
        for entry in self.v.portals.portal_gems.get() {
            let parts: Vec<&str> = entry.split('|').collect();
            if parts.len() != 4 {
                continue;
            }
            if commands.iter().any(|(k, _)| k == parts[0]) {
                continue;
            }
            let (Ok(heading), Ok(icon)) = (parse_int_strict(parts[2]), parse_int_strict(parts[3]))
            else {
                continue;
            };
            let key = parts[0].to_lowercase();
            if commands.iter().any(|(k, _)| *k == key) {
                return Err("An item with the same key has already been added.".to_owned());
            }
            commands.push((
                key,
                PortalGem {
                    name: parts[1].to_owned(),
                    heading,
                    icon,
                },
            ));
        }
        Ok(commands)
    }

    /// `Config.Bot.GetComponentLowWarningLevel(configKey)`.
    #[must_use]
    pub fn component_low_warning_level(&self, config_key: &str) -> i32 {
        let b = &self.v.bot;
        *match config_key {
            "PrismaticTaperLowCount" => b.prismatic_taper_low_count.get(),
            "LeadScarabLowCount" => b.lead_scarab_low_count.get(),
            "IronScarabLowCount" => b.iron_scarab_low_count.get(),
            "CopperScarabLowCount" => b.copper_scarab_low_count.get(),
            "SilverScarabLowCount" => b.silver_scarab_low_count.get(),
            "GoldScarabLowCount" => b.gold_scarab_low_count.get(),
            "PyrealScarabLowCount" => b.pyreal_scarab_low_count.get(),
            "PlatinumScarabLowCount" => b.platinum_scarab_low_count.get(),
            "ManaScarabLowCount" => b.mana_scarab_low_count.get(),
            _ => &0,
        }
    }

    /// `Config.Bot.SetComponentLowWarningLevel(configKey, value)`.
    pub fn set_component_low_warning_level(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        config_key: &str,
        value: i32,
    ) {
        let select: fn(&mut Values) -> &mut Setting<i32> = match config_key {
            "PrismaticTaperLowCount" => |v| &mut v.bot.prismatic_taper_low_count,
            "LeadScarabLowCount" => |v| &mut v.bot.lead_scarab_low_count,
            "IronScarabLowCount" => |v| &mut v.bot.iron_scarab_low_count,
            "CopperScarabLowCount" => |v| &mut v.bot.copper_scarab_low_count,
            "SilverScarabLowCount" => |v| &mut v.bot.silver_scarab_low_count,
            "GoldScarabLowCount" => |v| &mut v.bot.gold_scarab_low_count,
            "PyrealScarabLowCount" => |v| &mut v.bot.pyreal_scarab_low_count,
            "PlatinumScarabLowCount" => |v| &mut v.bot.platinum_scarab_low_count,
            "ManaScarabLowCount" => |v| &mut v.bot.mana_scarab_low_count,
            _ => return,
        };
        self.set(game, log, select, value);
    }

    /// The infinite item objects that are known (`InfiniteItemIds` filtered
    /// by `WorldFilter[i] != null`), in list order.
    pub fn infinite_objects(&self, game: &mut dyn Game) -> Vec<crate::game::GameObject> {
        self.v
            .bot
            .infinite_item_ids
            .get()
            .iter()
            .filter_map(|id| game.object(*id))
            .collect()
    }

    /// `Config.Bot.HasInfiniteLeather`.
    pub fn has_infinite_leather(&self, game: &mut dyn Game) -> bool {
        self.infinite_objects(game)
            .iter()
            .any(|o| o.name == "Infinite Leather")
    }

    /// `Config.Bot.HasInfiniteRations`.
    pub fn has_infinite_rations(&self, game: &mut dyn Game) -> bool {
        self.infinite_objects(game).iter().any(|o| {
            o.name == "Infinite Elaborate Dried Rations"
                || o.name == "Infinite Simple Dried Rations"
        })
    }

    /// `Config.Bot.HasInfiniteDyes`.
    pub fn has_infinite_dyes(&self, game: &mut dyn Game) -> bool {
        !self.infinite_dye_colors(game).is_empty()
    }

    /// `Config.Bot.HasInfiniteDye(name)`.
    pub fn has_infinite_dye(&self, game: &mut dyn Game, name: &str) -> bool {
        self.infinite_objects(game).iter().any(|o| o.name == name)
    }

    /// `Config.Bot.InfiniteDyeColors`: `^Perennial (\w+) Dye$` lower-cased,
    /// in list order.
    pub fn infinite_dye_colors(&self, game: &mut dyn Game) -> Vec<String> {
        self.infinite_objects(game)
            .iter()
            .filter_map(|o| dye_color(&o.name))
            .map(|c| c.to_lowercase())
            .collect()
    }

    /// The id of an infinite item object (for the equipment of an id list).
    #[must_use]
    pub fn infinite_ids(&self) -> &[ObjectId] {
        self.v.bot.infinite_item_ids.get()
    }
}

/// `^Perennial (?<color>\w+) Dye$`: the colour word.
#[must_use]
pub fn dye_color(name: &str) -> Option<&str> {
    let color = name.strip_prefix("Perennial ")?.strip_suffix(" Dye")?;
    (!color.is_empty() && color.chars().all(|c| c.is_alphanumeric() || c == '_')).then_some(color)
}

/// `Int32.TryParse(text)` (integer style, current culture).
fn parse_int_strict(text: &str) -> Result<i32, ()> {
    openac_plugin_compat::number::parse_i32(
        text,
        openac_plugin_compat::number::NumberStyles::INTEGER,
    )
    .ok_or(())
}

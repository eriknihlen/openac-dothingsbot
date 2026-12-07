//! Everything the bot observes or does in the game, behind one trait.
//!
//! DoThingsBot reached the game through Decal (`CoreManager`, its filters
//! and `Actions`). The port reaches it through [`Game`], implemented over
//! the OpenAC plugin SDK by [`HostGame`] and by [`fake::FakeGame`] in the
//! tests. Pure logic never names the SDK; it takes a `&mut dyn Game`.
//!
//! Conventions the rest of the crate relies on:
//!
//! - Object ids are [`ObjectId`] (`i32`), as Decal had them: the files
//!   (`config.xml`, the player files) store them signed, e.g.
//!   `-2147221234`. The host implementation converts at the boundary.
//! - A [`GameObject`] is Decal's `WorldObject` as DoThingsBot read it: the
//!   few `LongValueKey`/`DoubleValueKey`/`BoolValueKey`/`StringValueKey`
//!   values it uses, each read with the same default the C# passed
//!   ([`GameObject::long`]).
//! - Times are UTC milliseconds since the Unix epoch ([`Game::now_ms`]), as
//!   `DateTime.UtcNow`.
//! - Events reach the bot as [`BotEvent`]s; [`HostGame::translate`] turns
//!   an SDK event into them.
//! - The trade's full event set, opening a trade, an enchantment's granted
//!   duration and caster, and the open question need plugin

use openac_plugin::character::Training;
use openac_plugin::items::{InventoryItem, ItemStatus};
use openac_plugin::navigation::NavigationStatus;
use openac_plugin::storage::{StoragePlace, StorageRoot};
use openac_plugin::trade::{TradeEvent, TradeStatus};
use openac_plugin::world::{ObjectChangeKind, ObjectClass as SdkClass, WorldObject};
use openac_plugin::{Event, Host};

pub use openac_plugin::combat::CombatMode;
pub use openac_plugin::navigation::GoToState;
pub use openac_plugin::world::ObjectClass;

/// An object id as Decal had it (signed).
pub type ObjectId = i32;

/// Decal's `LongValueKey`s the bot reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LongKey {
    /// `Value` (pyreals).
    Value,
    /// `Material` (salvage material id).
    Material,
    /// `Workmanship` (the appraised integer workmanship).
    Workmanship,
    /// `StackCount`.
    StackCount,
    /// `StackMax`.
    StackMax,
    /// `Slot`: the place in its container, `-1` when wielded or worn.
    Slot,
    /// `EquippedSlots`: where it is worn or wielded.
    EquippedSlots,
    /// `NumberTimesTinkered`.
    NumberTimesTinkered,
    /// `Imbued`: the imbue bits.
    Imbued,
    /// `IconUnderlay` (short icon id; a rare's backdrop is 23308).
    IconUnderlay,
    /// `Behavior`: the object's description flags (combat pet `0x04000000`).
    Behavior,
    /// `UsesRemaining`.
    UsesRemaining,
}

/// Decal's `DoubleValueKey`s the bot reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DoubleKey {
    /// `SalvageWorkmanship`: a salvage bag's (average) workmanship.
    SalvageWorkmanship,
}

/// Decal's `BoolValueKey`s the bot reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoolKey {
    /// `Dyeable`.
    Dyeable,
}

/// Decal's `StringValueKey`s the bot reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StringKey {
    /// `SecondaryName`: the plural name.
    SecondaryName,
}

/// Map coordinates (Decal's `CoordsObject`): map units north and east,
/// south and west negative.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Coordinates {
    /// North/south.
    pub north_south: f64,
    /// East/west.
    pub east_west: f64,
}

/// One object as the bot sees it (Decal's `WorldObject`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameObject {
    /// Its id.
    pub id: ObjectId,
    /// Its name.
    pub name: String,
    /// Its class. A combat pet reads [`ObjectClass::Monster`] with the
    /// combat-pet bit in [`LongKey::Behavior`], as Decal had it.
    pub object_class: ObjectClass,
    /// Decal's `Container`: the pack holding it, or the creature wielding
    /// it; 0 for neither.
    pub container: ObjectId,
    /// Decal's `Type`: the weenie class id.
    pub weenie_class_id: i32,
    /// Its icon (short id, as Decal's `Icon`).
    pub icon: i32,
    /// Decal's `HasIdData`: an appraisal of it has arrived.
    pub has_id_data: bool,
    /// The spells it carries (Decal's `Spell(i)`).
    pub spells: Vec<i32>,
    /// Where it is on the map, when it is in the world.
    pub coordinates: Option<Coordinates>,
    /// It is in the character's inventory (Decal's `GetInventory`).
    pub is_owned: bool,
    /// Long values present on it.
    pub longs: Vec<(LongKey, i32)>,
    /// Double values present on it.
    pub doubles: Vec<(DoubleKey, f64)>,
    /// Bool values present on it.
    pub bools: Vec<(BoolKey, bool)>,
    /// String values present on it.
    pub strings: Vec<(StringKey, String)>,
}

impl GameObject {
    /// Decal's `Values(LongValueKey, default)`.
    #[must_use]
    pub fn long(&self, key: LongKey, default: i32) -> i32 {
        self.longs
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(default, |(_, v)| *v)
    }

    /// Decal's `Values(DoubleValueKey, default)`.
    #[must_use]
    pub fn double(&self, key: DoubleKey, default: f64) -> f64 {
        self.doubles
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(default, |(_, v)| *v)
    }

    /// Decal's `Values(BoolValueKey, default)`.
    #[must_use]
    pub fn bool_value(&self, key: BoolKey, default: bool) -> bool {
        self.bools
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(default, |(_, v)| *v)
    }

    /// Decal's `Values(StringValueKey, default)`.
    #[must_use]
    pub fn string(&self, key: StringKey, default: &str) -> String {
        self.strings
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(|| default.to_owned(), |(_, v)| v.clone())
    }

    /// Sets a long value (builder, for the host and the tests).
    #[must_use]
    pub fn with_long(mut self, key: LongKey, value: i32) -> Self {
        self.set_long(key, value);
        self
    }

    /// Sets a long value.
    pub fn set_long(&mut self, key: LongKey, value: i32) {
        self.longs.retain(|(k, _)| *k != key);
        self.longs.push((key, value));
    }

    /// Sets a double value (builder).
    #[must_use]
    pub fn with_double(mut self, key: DoubleKey, value: f64) -> Self {
        self.doubles.retain(|(k, _)| *k != key);
        self.doubles.push((key, value));
        self
    }

    /// Sets a bool value (builder).
    #[must_use]
    pub fn with_bool(mut self, key: BoolKey, value: bool) -> Self {
        self.bools.retain(|(k, _)| *k != key);
        self.bools.push((key, value));
        self
    }

    /// Sets a string value (builder).
    #[must_use]
    pub fn with_string(mut self, key: StringKey, value: &str) -> Self {
        self.strings.retain(|(k, _)| *k != key);
        self.strings.push((key, value.to_owned()));
        self
    }
}

/// The character in the world.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CharacterIdentity {
    /// Its id.
    pub id: ObjectId,
    /// Its name.
    pub name: String,
    /// The server (world) it is on, as the client reports it.
    pub server: String,
}

/// Skill ids (the game's numbering, as Decal's `CharFilterSkillType`).
pub mod skill {
    /// Item Tinkering.
    pub const ITEM_TINKERING: u32 = 18;
    /// Weapon Tinkering.
    pub const WEAPON_TINKERING: u32 = 28;
    /// Armor Tinkering.
    pub const ARMOR_TINKERING: u32 = 29;
    /// Magic Item Tinkering.
    pub const MAGIC_ITEM_TINKERING: u32 = 30;
    /// Creature Enchantment.
    pub const CREATURE_ENCHANTMENT: u32 = 31;
    /// Item Enchantment.
    pub const ITEM_ENCHANTMENT: u32 = 32;
    /// Life Magic.
    pub const LIFE_MAGIC: u32 = 33;
    /// War Magic.
    pub const WAR_MAGIC: u32 = 34;
    /// Void Magic.
    pub const VOID_MAGIC: u32 = 43;
}

/// Character integer properties the bot reads (the game's property ids).
pub mod char_property {
    /// Infused Creature Magic augmentation.
    pub const AUGMENTATION_INFUSED_CREATURE_MAGIC: u32 = 294;
    /// Infused Item Magic augmentation.
    pub const AUGMENTATION_INFUSED_ITEM_MAGIC: u32 = 295;
    /// Infused Life Magic augmentation.
    pub const AUGMENTATION_INFUSED_LIFE_MAGIC: u32 = 296;
    /// Infused War Magic augmentation.
    pub const AUGMENTATION_INFUSED_WAR_MAGIC: u32 = 297;
}

/// Character options the bot reads, by the client's option name.
pub mod option {
    /// CharacterOptions1 bit `0x80000000`: the craft success popup.
    pub const USE_CRAFT_SUCCESS_DIALOG: &str = "UseCraftSuccessDialog";
    /// CharacterOptions2 bit `0x00040000`: confirm using a volatile rare.
    pub const CONFIRM_VOLATILE_RARE_USE: &str = "ConfirmVolatileRareUse";
}

/// An attribute (Decal's `CharFilterAttributeType`, the ones the bot reads).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    /// Focus.
    Focus,
    /// Self.
    Self_,
}

/// Stamina and mana, now and at full with enchantments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Vitals {
    /// Stamina now.
    pub stamina: i32,
    /// Stamina at full (Decal's `EffectiveVital[Stamina]`).
    pub max_stamina: i32,
    /// Mana now.
    pub mana: i32,
    /// Mana at full (Decal's `EffectiveVital[Mana]`).
    pub max_mana: i32,
}

/// An enchantment on the character (Decal's `EnchantmentWrapper`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Enchantment {
    /// The spell.
    pub spell_id: i32,
    /// Seconds left; `f64::INFINITY` for one that does not run out.
    pub seconds_remaining: f64,
    /// The duration the server granted, seconds; `-1` for one that does
    /// not run out (an item's spell), as Decal's `Duration`.
    pub duration: f64,
    /// Who cast it, 0 when the server named no one.
    pub caster_id: ObjectId,
}

/// A spell from the spell table (Decal's `Spell`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spell {
    /// Its id.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// Its family.
    pub family: i32,
    /// Its difficulty.
    pub difficulty: i32,
    /// Its school: 1 War, 2 Life, 3 Item Enchantment, 4 Creature
    /// Enchantment, 5 Void.
    pub school: i32,
    /// Untargeted (a self spell).
    pub is_untargeted: bool,
    /// A fellowship spell.
    pub is_fellowship: bool,
    /// Its icon.
    pub icon: i32,
}

/// A position for navigation (map coordinates plus the cell).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Position {
    /// The landcell.
    pub cell_id: u32,
    /// North/south, map units.
    pub north_south: f64,
    /// East/west, map units.
    pub east_west: f64,
    /// Elevation, map units.
    pub elevation: f64,
    /// Heading, compass degrees clockwise from north.
    pub heading: f64,
    /// Landblock-local x, y in metres (the client's physics position).
    pub local: (f32, f32),
}

/// `WorldFilter.Distance(id1, id2) × 240`: Decal's two-argument
/// `Distance` is its 2D one (`Distance2D`), the map-coordinate distance
/// with no height, in metres.
#[must_use]
pub fn distance_2d_meters(
    a: &openac_plugin::world::Position,
    b: &openac_plugin::world::Position,
) -> f64 {
    let dx = a.east_west - b.east_west;
    let dy = a.north_south - b.north_south;
    (dx * dx + dy * dy).sqrt() * 240.0
}

/// Decal's `SpellTable.GetByName`: the table kept in id order, the first
/// spell whose name equals `name` ignoring case.
#[must_use]
pub fn decal_spell_by_name<'a>(table: &'a [Spell], name: &str) -> Option<&'a Spell> {
    let wanted = name.to_lowercase();
    table
        .iter()
        .filter(|s| s.name.to_lowercase() == wanted)
        .min_by_key(|s| s.id)
}

/// The latest walk the client planned (the SDK's go-to report, the parts
/// the bot reads).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkReport {
    /// Grows by one for every walk asked for.
    pub sequence: i64,
    /// Where it stands.
    pub state: GoToState,
}

impl Default for WalkReport {
    fn default() -> Self {
        Self {
            sequence: 0,
            state: GoToState::None,
        }
    }
}

impl WalkReport {
    /// The walk is still under way (planning, walking, or waiting to go
    /// on).
    #[must_use]
    pub fn under_way(&self) -> bool {
        matches!(
            self.state,
            GoToState::Planning | GoToState::Walking | GoToState::Waiting
        )
    }
}

/// A yes/no question the server asked (game event `0x0274`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Confirmation {
    /// The question's context id (answer with it).
    pub context_id: u32,
    /// The confirmation type (5 = craft interaction).
    pub kind: i32,
    /// The question's text.
    pub text: String,
}

/// The secure trade as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TradeInfo {
    /// A trade window is open.
    pub is_open: bool,
    /// The partner, 0 for none.
    pub partner_id: ObjectId,
    /// Who last reset (cleared) the trade since it opened, 0 for no one.
    pub last_reset_by: ObjectId,
}

/// Which storage tree a key is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    /// The plugin's data root (DoThingsBot's `Documents\Decal Plugins\DoThingsBot\`).
    Data,
    /// The files the plugin shipped with (read only).
    Shipped,
}

/// How an object changed (Decal's `WorldChangeType`, the ones read).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectChange {
    /// An appraisal arrived.
    IdentReceived,
    /// It moved between containers or slots (equipped, unequipped).
    StorageChange,
    /// Anything else.
    Other,
}

/// A customer command parsed from a tell (`ChatCommandEventArgs`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatCommand {
    /// Who sent it.
    pub player_name: String,
    /// The first word, lower-cased.
    pub command: String,
    /// The other words re-joined with single spaces; `None` for one word.
    pub arguments: Option<String>,
    /// The whole chat line it came from.
    pub text: String,
}

/// Something that happened, as the bot hears it.
#[derive(Debug, Clone, PartialEq)]
pub enum BotEvent {
    /// A chat-window line (`ChatBoxMessage`): the text as the window
    /// prints it, and its colour (text class).
    Chat {
        /// The text.
        text: String,
        /// The colour.
        color: u32,
    },
    /// A customer command (raised by the chat manager from a tell).
    Command(ChatCommand),
    /// The server asked a yes/no question (game event `0x0274`).
    ServerConfirmation(Confirmation),
    /// A use or cast ended (game event `0x01C7`, Item_UseDone).
    UseDone,
    /// A trade opened (`EnterTrade`).
    TradeOpened {
        /// One side.
        trader: ObjectId,
        /// The other side.
        tradee: ObjectId,
    },
    /// The trade closed (`EndTrade`).
    TradeEnded {
        /// The server's reason code (`ReasonId`, logged only); 0 when the
        /// server gave none.
        reason: i32,
    },
    /// The server's reason for closing the trade, just before
    /// [`BotEvent::TradeEnded`] (which carries it on).
    TradeCloseReason {
        /// The reason code.
        reason: i32,
    },
    /// An item was added to the trade (`AddTradeItem`).
    TradeItemAdded {
        /// The item.
        item: ObjectId,
        /// 1 the bot's side, 2 the partner's.
        side: i32,
    },
    /// Someone accepted (`AcceptTrade`).
    TradeAccepted {
        /// Who.
        target: ObjectId,
    },
    /// Someone reset the trade (`ResetTrade`).
    TradeReset {
        /// Who.
        trader: ObjectId,
    },
    /// An item was taken out of the trade.
    TradeItemRemoved {
        /// The item.
        item: ObjectId,
        /// 1 the bot's side, 2 the partner's.
        side: i32,
    },
    /// Someone withdrew their acceptance.
    TradeAcceptanceWithdrawn {
        /// Who.
        who: ObjectId,
    },
    /// Both acceptances were cleared.
    TradeAcceptancesCleared,
    /// The server refused an item.
    TradeItemRefused {
        /// The item.
        item: ObjectId,
        /// The reason code.
        reason: u32,
    },
    /// The trade completed.
    TradeCompleted,
    /// A new object appeared (`CreateObject`).
    ObjectCreated {
        /// Its id.
        id: ObjectId,
    },
    /// An object changed (`ChangeObject`).
    ObjectChanged {
        /// Its id.
        id: ObjectId,
        /// How.
        change: ObjectChange,
    },
    /// An HTTP request finished.
    HttpCompleted {
        /// The request's handle.
        handle: u32,
        /// The status (0 when it failed before an answer).
        status: u32,
        /// The body.
        body: Vec<u8>,
        /// Why it failed, when it did.
        error: Option<String>,
    },
}

/// The game, as the bot uses it. See the module documentation for the
/// conventions.
pub trait Game {
    // ---- Clocks ----

    /// Wall time, UTC milliseconds since the Unix epoch.
    fn now_ms(&mut self) -> i64;
    /// The local time zone's offset from UTC, minutes.
    fn utc_offset_minutes(&mut self) -> i32;
    /// A fresh random seed.
    fn random_seed(&mut self) -> u64;

    // ---- The character ----

    /// The character in the world, none outside it.
    fn character(&mut self) -> Option<CharacterIdentity>;
    /// A character option by the client's name, none when unknown.
    fn character_option(&mut self, name: &str) -> Option<bool>;
    /// One of the character's integer properties (augmentations).
    fn character_int_property(&mut self, property: u32) -> Option<i32>;
    /// Decal's `EffectiveSkill[skill]` (buffed); 0 for an unknown skill.
    fn effective_skill(&mut self, skill: u32) -> i32;
    /// Decal's `Skills[skill].Known`: trained or specialized.
    fn skill_known(&mut self, skill: u32) -> bool;
    /// Decal's `EffectiveAttribute[attribute]`.
    fn effective_attribute(&mut self, attribute: Attribute) -> i32;
    /// Stamina and mana.
    fn vitals(&mut self) -> Vitals;
    /// The spellbook (known spell ids, in spell-table order).
    fn spellbook(&mut self) -> Vec<i32>;
    /// Whether the spellbook holds a spell (`SpellBook.Contains`).
    fn is_spell_known(&mut self, id: i32) -> bool;
    /// The character's enchantments.
    fn enchantments(&mut self) -> Vec<Enchantment>;
    /// A spell by id.
    fn spell(&mut self, id: i32) -> Option<Spell>;
    /// A spell by name, as Decal's `SpellTable.GetByName` found it
    /// ([`decal_spell_by_name`]).
    fn spell_by_name(&mut self, name: &str) -> Option<Spell>;
    /// The whole spell table.
    fn all_spells(&mut self) -> Vec<Spell>;

    // ---- The world ----

    /// One object (Decal's `WorldFilter[id]`); none when unknown.
    fn object(&mut self, id: ObjectId) -> Option<GameObject>;
    /// The character's inventory, wielded items included
    /// (`WorldFilter.GetInventory()`).
    fn inventory(&mut self) -> Vec<GameObject>;
    /// Every object the client knows (for `GetByName`, `GetByContainer`,
    /// `GetByObjectClass`).
    fn objects(&mut self) -> Vec<GameObject>;
    /// The flat distance between two objects in metres (Decal's
    /// `WorldFilter.Distance × 240`); none when either is unplaced.
    fn distance(&mut self, a: ObjectId, b: ObjectId) -> Option<f64>;
    /// The current selection.
    fn selection(&mut self) -> Option<ObjectId>;
    /// Decal's `BusyState != 0`.
    fn is_busy(&mut self) -> bool;
    /// Decal's `ChatState`: the chat input has focus.
    fn chat_input_active(&mut self) -> bool;
    /// The combat mode.
    fn combat_mode(&mut self) -> CombatMode;
    /// The character's position (none outside the world).
    fn position(&mut self) -> Option<Position>;
    /// The trade as it stands.
    fn trade(&mut self) -> TradeInfo;
    /// The yes/no question the server has open.
    fn open_dialog(&mut self) -> Option<Confirmation>;

    // ---- Actions ----

    /// A local line in the chat window (Decal `AddChatText(text, color)`).
    fn echo(&mut self, text: &str, color: u32);
    /// A line through the client's whole chat pipeline (other plugins'
    /// verbs first, then the client's commands, then the server).
    fn chat_submit(&mut self, line: &str);
    /// Cast a spell on a target (the character for a self spell).
    fn cast(&mut self, spell_id: i32, target: ObjectId) -> bool;
    /// `UseItem(id, 0)`: use or wield an item.
    fn use_item(&mut self, id: ObjectId) -> bool;
    /// `ApplyItem(tool, target)`: use one item on another.
    fn apply_item(&mut self, tool: ObjectId, target: ObjectId) -> bool;
    /// `MoveItem(id, container, slot)`; `amount` 0 moves the whole stack.
    fn move_item(&mut self, id: ObjectId, container: ObjectId, slot: i32, amount: u32) -> bool;
    /// Move `amount` of a stack onto another (0: all that fit).
    fn merge_items(&mut self, source: ObjectId, target: ObjectId, amount: u32) -> bool;
    /// `RequestId(id)`: ask for an appraisal.
    fn request_id(&mut self, id: ObjectId);
    /// `SetCombatMode`.
    fn set_combat_mode(&mut self, mode: CombatMode);
    /// `FaceHeading(degrees, true)`: compass degrees clockwise from north.
    fn face_heading(&mut self, degrees: f64);
    /// Stop moving, as the `MovementStop` key does: moves end, autorun and
    /// held keys are let go, the character stands ready. It sends the
    /// server a movement message, so call it once, not every tick.
    fn stop_moving(&mut self);
    /// Walk to a place, arriving within `arrival_m` metres.
    fn go_to_place(&mut self, place: Position, arrival_m: f32) -> bool;
    /// Stop a walk started with [`Game::go_to_place`].
    fn stop_go_to(&mut self);
    /// The latest walk and where it stands.
    fn go_to_report(&mut self) -> WalkReport;
    /// Open a secure trade with a player.
    fn trade_open(&mut self, partner: ObjectId) -> bool;
    /// `TradeAdd(id)`.
    fn trade_add(&mut self, id: ObjectId) -> bool;
    /// `TradeAccept()`.
    fn trade_accept(&mut self) -> bool;
    /// `TradeDecline()`.
    fn trade_decline(&mut self) -> bool;
    /// `TradeReset()`.
    fn trade_reset(&mut self) -> bool;
    /// `TradeEnd()`.
    fn trade_end(&mut self) -> bool;
    /// Answer a yes/no question.
    fn answer_dialog(&mut self, context_id: u32, accept: bool) -> bool;
    /// Log the character out (`Logout()`).
    fn logout(&mut self);
    /// End the session gracefully (the port's `reset`).
    fn request_close(&mut self);

    // ---- Files, network, clipboard ----

    /// The bytes under a key, none when nothing is there.
    ///
    /// # Errors
    /// A bad key or the file system.
    fn storage_read(&mut self, root: Root, key: &str) -> Result<Option<Vec<u8>>, String>;
    /// Replace what is under a key in the data root.
    ///
    /// # Errors
    /// A bad key or the file system.
    fn storage_write(&mut self, key: &str, bytes: &[u8]) -> Result<(), String>;
    /// Add bytes to the end of what is under a key in the data root,
    /// creating the file (and its folders) when missing
    /// (`File.AppendAllText`).
    ///
    /// # Errors
    /// A bad key or the file system.
    fn storage_append(&mut self, key: &str, bytes: &[u8]) -> Result<(), String>;
    /// When the file under a key was last written, UTC milliseconds since
    /// the Unix epoch (`LastWriteTimeUtc`); none when nothing is there.
    ///
    /// # Errors
    /// A bad key or the file system.
    fn storage_modified(&mut self, root: Root, key: &str) -> Result<Option<i64>, String>;
    /// The keys beneath a prefix (`""`: all), every depth, sorted ignoring
    /// case.
    ///
    /// # Errors
    /// A bad prefix or the file system.
    fn storage_list(&mut self, root: Root, prefix: &str) -> Result<Vec<String>, String>;
    /// Remove a key in the data root; false when nothing was there.
    ///
    /// # Errors
    /// A bad key or the file system.
    fn storage_delete(&mut self, key: &str) -> Result<bool, String>;
    /// Create a folder (and its parents) in the data root.
    ///
    /// # Errors
    /// A bad prefix or the file system.
    fn storage_ensure_folder(&mut self, prefix: &str) -> Result<(), String>;
    /// Where the data root is on disk, to show the player.
    fn storage_describe(&mut self) -> Option<String>;
    /// Start an HTTP GET; its answer arrives as [`BotEvent::HttpCompleted`].
    ///
    /// # Errors
    /// The host refused the request.
    fn http_get(&mut self, url: &str) -> Result<u32, String>;
    /// Put text on the clipboard.
    fn set_clipboard(&mut self, text: &str) -> bool;
}

// ======================================================================
// The host implementation.
// ======================================================================

/// Converts an SDK id to Decal's signed id.
#[must_use]
#[allow(clippy::cast_possible_wrap)]
pub fn to_decal_id(id: u32) -> ObjectId {
    id as i32
}

/// Converts Decal's signed id to the SDK's.
#[must_use]
#[allow(clippy::cast_sign_loss)]
pub fn to_sdk_id(id: ObjectId) -> u32 {
    id as u32
}

/// The combat-pet bit of Decal's `Behavior` value.
pub const BEHAVIOR_COMBAT_PET: i32 = 0x0400_0000;

/// Decal's short icon id from a full one (`0x06xxxxxx`).
#[must_use]
#[allow(clippy::cast_possible_wrap)]
pub fn short_icon(icon: u32) -> i32 {
    if icon >= 0x0600_0000 {
        (icon - 0x0600_0000) as i32
    } else {
        icon as i32
    }
}

/// Game property ids read off an object's appraisal for an object the
/// character does not own (a trade partner's item), where the client keeps
/// no inventory record.
mod property {
    pub const MAX_STACK_SIZE: u32 = 11;
    pub const STACK_SIZE: u32 = 12;
    pub const VALUE: u32 = 19;
    pub const STRUCTURE: u32 = 92;
    pub const ITEM_WORKMANSHIP: u32 = 105;
    pub const MATERIAL_TYPE: u32 = 131;
    pub const NUM_ITEMS_IN_MATERIAL: u32 = 170;
    pub const NUM_TIMES_TINKERED: u32 = 171;
    pub const IMBUED_EFFECT: u32 = 179;
    pub const BOOL_DYABLE: u32 = 100;
    pub const STRING_PLURAL_NAME: u32 = 20;
}

/// [`Game`] over the OpenAC plugin SDK. Built for one plugin call; it
/// caches the inventory for that call (the game does not change while the
/// plugin runs).
pub struct HostGame<'h, 'a> {
    host: &'h mut Host<'a>,
    inventory: Option<Vec<InventoryItem>>,
}

impl std::fmt::Debug for HostGame<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostGame")
    }
}

impl<'h, 'a> HostGame<'h, 'a> {
    /// Wraps the host for one plugin call.
    pub fn new(host: &'h mut Host<'a>) -> Self {
        Self {
            host,
            inventory: None,
        }
    }

    /// The host, for what the [`Game`] trait does not cover (the UI).
    pub fn host(&mut self) -> &mut Host<'a> {
        self.host
    }

    fn owned(&mut self) -> &[InventoryItem] {
        if self.inventory.is_none() {
            self.inventory = Some(self.host.owned_items());
        }
        self.inventory.as_deref().unwrap_or(&[])
    }

    /// Turns an SDK event into what the bot hears. A finished cast raises
    /// no SDK event; the plugin polls [`Self::cast_revision`] each tick and
    /// raises [`BotEvent::UseDone`] when it moves.
    pub fn translate(event: &Event) -> Vec<BotEvent> {
        match event {
            Event::ChatReceived(line) => vec![BotEvent::Chat {
                text: line.display_text.clone(),
                color: line.log_text_type,
            }],
            Event::ConfirmationRequested(c) => vec![BotEvent::ServerConfirmation(Confirmation {
                context_id: c.context_id,
                kind: c.kind,
                text: c.text.clone(),
            })],
            Event::ItemUseCompleted(_) => vec![BotEvent::UseDone],
            Event::Trade(t) => match t {
                TradeEvent::Opened((a, b)) => vec![BotEvent::TradeOpened {
                    trader: to_decal_id(*a),
                    tradee: to_decal_id(*b),
                }],
                TradeEvent::Closed => vec![BotEvent::TradeEnded { reason: 0 }],
                TradeEvent::PartnerAccepted(id) => vec![BotEvent::TradeAccepted {
                    target: to_decal_id(*id),
                }],
                TradeEvent::ItemAdded((item, mine)) => vec![BotEvent::TradeItemAdded {
                    item: to_decal_id(*item),
                    side: if *mine { 1 } else { 2 },
                }],
                TradeEvent::Reset(who) => vec![BotEvent::TradeReset {
                    trader: to_decal_id(*who),
                }],
                TradeEvent::ItemRemoved((item, mine)) => vec![BotEvent::TradeItemRemoved {
                    item: to_decal_id(*item),
                    side: if *mine { 1 } else { 2 },
                }],
                TradeEvent::AcceptanceWithdrawn(who) => {
                    vec![BotEvent::TradeAcceptanceWithdrawn {
                        who: to_decal_id(*who),
                    }]
                }
                TradeEvent::AcceptancesCleared => vec![BotEvent::TradeAcceptancesCleared],
                TradeEvent::ItemRefused((item, reason)) => vec![BotEvent::TradeItemRefused {
                    item: to_decal_id(*item),
                    reason: *reason,
                }],
                TradeEvent::Completed => vec![BotEvent::TradeCompleted],
                // Decal raised AcceptTrade for the character's own acceptance
                // too, with its own id.
                TradeEvent::OwnAccepted(id) => vec![BotEvent::TradeAccepted {
                    target: to_decal_id(*id),
                }],
                #[allow(clippy::cast_possible_wrap)]
                TradeEvent::CloseReason(reason) => vec![BotEvent::TradeCloseReason {
                    reason: *reason as i32,
                }],
            },
            Event::ObjectChanged(change) => {
                let id = to_decal_id(change.object_id);
                match change.kind {
                    ObjectChangeKind::Created => vec![BotEvent::ObjectCreated { id }],
                    ObjectChangeKind::IdentReceived => vec![BotEvent::ObjectChanged {
                        id,
                        change: ObjectChange::IdentReceived,
                    }],
                    // Decal's storage change is an item put in a pack or
                    // wielded. The client reports those as moves, and also
                    // a creature crossing into another cell, which is not
                    // one; a description or property update never is.
                    ObjectChangeKind::Moved
                        if change.current.as_ref().is_some_and(|o| {
                            o.is_owned || o.container_id != 0 || o.wielder_id != 0
                        }) =>
                    {
                        vec![BotEvent::ObjectChanged {
                            id,
                            change: ObjectChange::StorageChange,
                        }]
                    }
                    _ => vec![BotEvent::ObjectChanged {
                        id,
                        change: ObjectChange::Other,
                    }],
                }
            }
            // A server-confirmed wield or unwield is a storage change.
            Event::EquipmentPlacement(obs) => vec![BotEvent::ObjectChanged {
                id: to_decal_id(obs.object_id),
                change: ObjectChange::StorageChange,
            }],
            Event::Net(openac_plugin::net::NetEvent::HttpCompleted(reply)) => {
                vec![BotEvent::HttpCompleted {
                    handle: reply.handle,
                    status: reply.status,
                    body: reply.body.clone(),
                    error: if reply.message.is_empty() {
                        None
                    } else {
                        Some(reply.message.clone())
                    },
                }]
            }
            Event::Net(openac_plugin::net::NetEvent::Failed((handle, _, message))) => {
                vec![BotEvent::HttpCompleted {
                    handle: *handle,
                    status: 0,
                    body: Vec::new(),
                    error: Some(message.clone()),
                }]
            }
            _ => Vec::new(),
        }
    }

    /// The cast-completion revision (a cast's `UseDone`), polled each tick.
    pub fn cast_revision(&mut self) -> i64 {
        self.host.last_cast().revision
    }

    fn object_of(&mut self, world: WorldObject) -> GameObject {
        let id = to_decal_id(world.object_id);
        let mut class = world.object_class;
        let mut object = GameObject {
            id,
            name: world.name.clone(),
            object_class: class,
            container: to_decal_id(if world.wielder_id != 0 {
                world.wielder_id
            } else {
                world.container_id
            }),
            weenie_class_id: i32::try_from(world.weenie_class_id).unwrap_or(0),
            icon: short_icon(world.icon_id),
            has_id_data: world.has_appraisal_data,
            spells: world.spell_ids.iter().map(|s| to_decal_id(*s)).collect(),
            coordinates: world.position.map(|p| Coordinates {
                north_south: p.north_south,
                east_west: p.east_west,
            }),
            is_owned: world.is_owned,
            ..GameObject::default()
        };
        if class == SdkClass::CombatPet {
            class = SdkClass::Monster;
            object.object_class = class;
            object.set_long(LongKey::Behavior, BEHAVIOR_COMBAT_PET);
        }
        let props = self.host.properties(world.object_id);
        let owned = if world.is_owned {
            self.owned()
                .iter()
                .find(|i| i.object_id == world.object_id)
                .cloned()
        } else {
            None
        };
        if let Some(item) = owned {
            object.set_long(LongKey::Value, item.value);
            object.set_long(
                LongKey::Material,
                i32::try_from(item.material_type).unwrap_or(0),
            );
            if item.maximum_stack_size > 1 {
                object.set_long(LongKey::StackCount, item.stack_size);
                object.set_long(LongKey::StackMax, item.maximum_stack_size);
            }
            object.set_long(LongKey::Slot, item.container_slot);
            if item.equipped_location != 0 {
                object.set_long(
                    LongKey::EquippedSlots,
                    i32::try_from(item.equipped_location).unwrap_or(0),
                );
            }
            object.set_long(LongKey::NumberTimesTinkered, item.num_times_tinkered);
            object.set_long(LongKey::Imbued, item.imbued_effect);
            if item.icon_underlay_id != 0 {
                object.set_long(LongKey::IconUnderlay, short_icon(item.icon_underlay_id));
            }
            if item.structure != 0 || item.maximum_structure != 0 {
                object.set_long(LongKey::UsesRemaining, item.structure);
            }
            if item.workmanship != 0.0 {
                object =
                    object.with_double(DoubleKey::SalvageWorkmanship, item.salvage_workmanship);
            }
            if !item.plural_name.is_empty() {
                object = object.with_string(StringKey::SecondaryName, &item.plural_name);
            }
            if item.public_flags & 0x0400_0000 != 0 {
                object.set_long(LongKey::Behavior, BEHAVIOR_COMBAT_PET);
            }
        } else if let Some(p) = &props {
            let int = |key: u32| p.ints.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
            if let Some(v) = int(property::VALUE) {
                object.set_long(LongKey::Value, v);
            }
            if let Some(v) = int(property::MATERIAL_TYPE) {
                object.set_long(LongKey::Material, v);
            }
            if let (Some(n), Some(max)) = (int(property::STACK_SIZE), int(property::MAX_STACK_SIZE))
                && max > 1
            {
                object.set_long(LongKey::StackCount, n);
                object.set_long(LongKey::StackMax, max);
            }
            if let Some(v) = int(property::NUM_TIMES_TINKERED) {
                object.set_long(LongKey::NumberTimesTinkered, v);
            }
            if let Some(v) = int(property::IMBUED_EFFECT) {
                object.set_long(LongKey::Imbued, v);
            }
            if let Some(v) = int(property::STRUCTURE) {
                object.set_long(LongKey::UsesRemaining, v);
            }
            if let Some(w) = int(property::ITEM_WORKMANSHIP) {
                // Decal's SalvageWorkmanship is the object description's
                // single-precision workmanship: the appraised total over
                // how many items made it (a salvage bag; the
                // server divides in single precision), else the total
                // alone. The SDK gives no description float for an
                // object the character does not own, so it is rebuilt from
                // the appraisal the same way.
                let items = int(property::NUM_ITEMS_IN_MATERIAL).unwrap_or(0);
                #[allow(clippy::cast_precision_loss)]
                let average = if items > 0 {
                    w as f32 / items as f32
                } else {
                    w as f32
                };
                object = object.with_double(DoubleKey::SalvageWorkmanship, f64::from(average));
            }
            if let Some((_, v)) = p
                .strings
                .iter()
                .find(|(k, _)| *k == property::STRING_PLURAL_NAME)
            {
                object = object.with_string(StringKey::SecondaryName, v);
            }
        }
        // An appraisal never carries the icon underlay either; Decal read it
        // from the object's description, which the client reports for an
        // object the character does not own too (a customer's rare in the
        // trade window, say).
        if !world.is_owned && world.icon_underlay_id != 0 {
            object.set_long(LongKey::IconUnderlay, short_icon(world.icon_underlay_id));
        }
        // An appraisal never carries the stack size; Decal read it from the
        // object's description, as the client's own count of a stack does
        // (a customer's stack in the trade window, say).
        if !world.is_owned && object.long(LongKey::StackCount, 0) == 0 && world.stack_size > 1 {
            object.set_long(LongKey::StackCount, world.stack_size);
        }
        if let Some(p) = &props {
            if let Some((_, v)) = p
                .ints
                .iter()
                .find(|(k, _)| *k == property::ITEM_WORKMANSHIP)
            {
                object.set_long(LongKey::Workmanship, *v);
            }
            if let Some((_, v)) = p.bools.iter().find(|(k, _)| *k == property::BOOL_DYABLE) {
                object = object.with_bool(BoolKey::Dyeable, *v);
            }
        }
        if !object.longs.iter().any(|(k, _)| *k == LongKey::Slot) && world.wielder_id != 0 {
            object.set_long(LongKey::Slot, -1);
        }
        object
    }
}

std::thread_local! {
    /// The spell table, read once (the plugin is single-threaded).
    static SPELL_TABLE: std::cell::RefCell<Option<Vec<Spell>>> =
        const { std::cell::RefCell::new(None) };
    /// The spellbook and the revision it was read at.
    static SPELLBOOK: std::cell::RefCell<Option<(u64, Vec<i32>)>> =
        const { std::cell::RefCell::new(None) };
}

fn status_ok(status: ItemStatus) -> bool {
    matches!(status, ItemStatus::Started | ItemStatus::Completed)
}

fn place(root: Root) -> StoragePlace {
    StoragePlace::global(match root {
        Root::Data => StorageRoot::PluginData,
        Root::Shipped => StorageRoot::PluginFiles,
    })
}

impl Game for HostGame<'_, '_> {
    fn now_ms(&mut self) -> i64 {
        self.host.clock().utc_unix_ms
    }

    fn utc_offset_minutes(&mut self) -> i32 {
        self.host.clock().utc_offset_minutes
    }

    fn random_seed(&mut self) -> u64 {
        self.host.clock().random_seed
    }

    fn character(&mut self) -> Option<CharacterIdentity> {
        self.host.character().map(|c| CharacterIdentity {
            id: to_decal_id(c.id),
            name: c.name,
            server: c.world,
        })
    }

    fn character_option(&mut self, name: &str) -> Option<bool> {
        self.host.character_option(name)
    }

    fn character_int_property(&mut self, property: u32) -> Option<i32> {
        let id = self.host.character()?.id;
        self.host.int_property(id, property)
    }

    fn effective_skill(&mut self, skill: u32) -> i32 {
        self.host
            .skill(skill)
            .map_or(0, |s| i32::try_from(s.current).unwrap_or(i32::MAX))
    }

    fn skill_known(&mut self, skill: u32) -> bool {
        self.host
            .skill(skill)
            .is_some_and(|s| matches!(s.training, Training::Trained | Training::Specialized))
    }

    fn effective_attribute(&mut self, attribute: Attribute) -> i32 {
        let kind = match attribute {
            Attribute::Focus => 4,
            Attribute::Self_ => 5,
        };
        self.host
            .attributes()
            .iter()
            .find(|a| a.kind == kind)
            .map_or(0, |a| i32::try_from(a.current).unwrap_or(i32::MAX))
    }

    fn vitals(&mut self) -> Vitals {
        let mut v = Vitals::default();
        for vital in self.host.vitals() {
            let now = i32::try_from(vital.current).unwrap_or(i32::MAX);
            let max = i32::try_from(vital.maximum).unwrap_or(i32::MAX);
            match vital.kind {
                1 => {
                    v.stamina = now;
                    v.max_stamina = max;
                }
                2 => {
                    v.mana = now;
                    v.max_mana = max;
                }
                _ => {}
            }
        }
        v
    }

    fn spellbook(&mut self) -> Vec<i32> {
        // The spellbook is every spell of the table the character knows;
        // read once per spellbook revision (it changes only when a spell is
        // learned or forgotten).
        let revision = self.host.known_spells_revision();
        if let Some(ids) = SPELLBOOK.with(|c| {
            c.borrow()
                .as_ref()
                .filter(|(r, _)| *r == revision)
                .map(|(_, ids)| ids.clone())
        }) {
            return ids;
        }
        let table = self.all_spells();
        let ids: Vec<i32> = table
            .iter()
            .filter(|s| self.host.is_spell_known(to_sdk_id(s.id)))
            .map(|s| s.id)
            .collect();
        SPELLBOOK.with(|c| *c.borrow_mut() = Some((revision, ids.clone())));
        ids
    }

    fn is_spell_known(&mut self, id: i32) -> bool {
        self.host.is_spell_known(to_sdk_id(id))
    }

    fn enchantments(&mut self) -> Vec<Enchantment> {
        self.host
            .all_enchantments()
            .into_iter()
            .map(|e| Enchantment {
                spell_id: to_decal_id(e.spell_id),
                seconds_remaining: e.seconds_remaining,
                // Decal read a permanent enchantment's duration as -1.
                duration: if e.duration_seconds.is_infinite() {
                    -1.0
                } else {
                    e.duration_seconds
                },
                caster_id: to_decal_id(e.caster_id),
            })
            .collect()
    }

    fn spell(&mut self, id: i32) -> Option<Spell> {
        self.host.spell(to_sdk_id(id)).map(spell_of)
    }

    fn spell_by_name(&mut self, name: &str) -> Option<Spell> {
        if SPELL_TABLE.with(|c| c.borrow().is_none()) {
            let _ = self.all_spells();
        }
        SPELL_TABLE.with(|c| {
            c.borrow()
                .as_deref()
                .and_then(|table| decal_spell_by_name(table, name))
                .cloned()
        })
    }

    fn all_spells(&mut self) -> Vec<Spell> {
        // The spell table is the client's data and never changes.
        if let Some(table) = SPELL_TABLE.with(|c| c.borrow().clone()) {
            return table;
        }
        let table: Vec<Spell> = self.host.all_spells().into_iter().map(spell_of).collect();
        SPELL_TABLE.with(|c| *c.borrow_mut() = Some(table.clone()));
        table
    }

    fn object(&mut self, id: ObjectId) -> Option<GameObject> {
        let world = self.host.object(to_sdk_id(id))?;
        Some(self.object_of(world))
    }

    fn inventory(&mut self) -> Vec<GameObject> {
        let ids: Vec<u32> = self.owned().iter().map(|i| i.object_id).collect();
        ids.into_iter()
            .filter_map(|id| {
                let world = self.host.object(id)?;
                Some(self.object_of(world))
            })
            .collect()
    }

    fn objects(&mut self) -> Vec<GameObject> {
        self.host
            .objects()
            .into_iter()
            .map(|w| self.object_of(w))
            .collect()
    }

    fn distance(&mut self, a: ObjectId, b: ObjectId) -> Option<f64> {
        let pa = self.host.object(to_sdk_id(a))?.position?;
        let pb = self.host.object(to_sdk_id(b))?.position?;
        Some(distance_2d_meters(&pa, &pb))
    }

    fn selection(&mut self) -> Option<ObjectId> {
        self.host.selection().selected.map(to_decal_id)
    }

    fn is_busy(&mut self) -> bool {
        self.host.busy_state().busy_count != 0
    }

    fn chat_input_active(&mut self) -> bool {
        self.host.chat_input_active()
    }

    fn combat_mode(&mut self) -> CombatMode {
        self.host.combat().mode
    }

    fn position(&mut self) -> Option<Position> {
        let nav = self.host.navigation();
        if !nav.is_available {
            return None;
        }
        let p = nav.position;
        let local = p.landblock_local();
        Some(Position {
            cell_id: p.cell_id,
            north_south: p.north_south,
            east_west: p.east_west,
            elevation: p.elevation,
            heading: f64::from(p.heading_degrees),
            local: (local[0], local[1]),
        })
    }

    fn trade(&mut self) -> TradeInfo {
        let t = self.host.trade();
        TradeInfo {
            is_open: t.is_open,
            partner_id: to_decal_id(t.partner_id),
            last_reset_by: to_decal_id(t.last_reset_by),
        }
    }

    fn open_dialog(&mut self) -> Option<Confirmation> {
        self.host.open_dialog().map(|c| Confirmation {
            context_id: c.context_id,
            kind: c.kind,
            text: c.text,
        })
    }

    fn echo(&mut self, text: &str, color: u32) {
        self.host.chat_post_with(text, color);
    }

    fn chat_submit(&mut self, line: &str) {
        self.host.chat_submit(line);
    }

    fn cast(&mut self, spell_id: i32, target: ObjectId) -> bool {
        self.host.cast(to_sdk_id(spell_id), to_sdk_id(target))
            == openac_plugin::magic::CastResult::Sent
    }

    fn use_item(&mut self, id: ObjectId) -> bool {
        status_ok(self.host.use_item(to_sdk_id(id)).status)
    }

    fn apply_item(&mut self, tool: ObjectId, target: ObjectId) -> bool {
        status_ok(
            self.host
                .apply_item(to_sdk_id(tool), to_sdk_id(target))
                .status,
        )
    }

    fn move_item(&mut self, id: ObjectId, container: ObjectId, slot: i32, amount: u32) -> bool {
        status_ok(
            self.host
                .move_item(to_sdk_id(id), to_sdk_id(container), amount, slot)
                .status,
        )
    }

    fn merge_items(&mut self, source: ObjectId, target: ObjectId, amount: u32) -> bool {
        status_ok(
            self.host
                .merge_items(to_sdk_id(source), to_sdk_id(target), amount)
                .status,
        )
    }

    fn request_id(&mut self, id: ObjectId) {
        let _ = self.host.identify(to_sdk_id(id));
    }

    fn set_combat_mode(&mut self, mode: CombatMode) {
        let _ = self.host.enter_combat_mode(mode);
    }

    #[allow(clippy::cast_possible_truncation)]
    fn face_heading(&mut self, degrees: f64) {
        let _ = self.host.face_heading(degrees as f32);
    }

    fn stop_moving(&mut self) {
        let _ = self.host.stop_moving();
    }

    #[allow(clippy::cast_possible_truncation)]
    fn go_to_place(&mut self, place: Position, arrival_m: f32) -> bool {
        let target = openac_plugin::world::Position {
            cell_id: place.cell_id,
            east_west: place.east_west,
            north_south: place.north_south,
            elevation: place.elevation,
            heading_degrees: place.heading as f32,
            is_outdoor: (1..=0x40).contains(&(place.cell_id & 0xFFFF)),
        };
        self.host.go_to_place(target, arrival_m) == NavigationStatus::Accepted
    }

    fn stop_go_to(&mut self) {
        let _ = self.host.stop_go_to();
    }

    fn go_to_report(&mut self) -> WalkReport {
        let r = self.host.go_to_report();
        WalkReport {
            sequence: r.sequence,
            state: r.state,
        }
    }

    fn trade_open(&mut self, partner: ObjectId) -> bool {
        self.host.open_trade(to_sdk_id(partner)).status == TradeStatus::Sent
    }

    fn trade_add(&mut self, id: ObjectId) -> bool {
        self.host.trade_add(to_sdk_id(id)).status == TradeStatus::Sent
    }

    fn trade_accept(&mut self) -> bool {
        self.host.trade_accept().status == TradeStatus::Sent
    }

    fn trade_decline(&mut self) -> bool {
        self.host.trade_decline().status == TradeStatus::Sent
    }

    fn trade_reset(&mut self) -> bool {
        self.host.trade_reset().status == TradeStatus::Sent
    }

    fn trade_end(&mut self) -> bool {
        self.host.trade_end().status == TradeStatus::Sent
    }

    fn answer_dialog(&mut self, context_id: u32, accept: bool) -> bool {
        self.host.answer_dialog(context_id, accept)
    }

    fn logout(&mut self) {
        let _ = self.host.logout();
    }

    fn request_close(&mut self) {
        let _ = self.host.request_close();
    }

    fn storage_read(&mut self, root: Root, key: &str) -> Result<Option<Vec<u8>>, String> {
        self.host.storage_read(&place(root), key)
    }

    fn storage_write(&mut self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.host
            .storage_write(&place(Root::Data), key, bytes.to_vec())
    }

    fn storage_append(&mut self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.host
            .storage_append(&place(Root::Data), key, bytes.to_vec())
    }

    fn storage_modified(&mut self, root: Root, key: &str) -> Result<Option<i64>, String> {
        self.host.storage_modified(&place(root), key)
    }

    fn storage_list(&mut self, root: Root, prefix: &str) -> Result<Vec<String>, String> {
        self.host.storage_list(&place(root), prefix)
    }

    fn storage_delete(&mut self, key: &str) -> Result<bool, String> {
        self.host.storage_delete(&place(Root::Data), key)
    }

    fn storage_ensure_folder(&mut self, prefix: &str) -> Result<(), String> {
        self.host
            .storage_ensure_folder(&place(Root::Data), prefix)
            .map(|_| ())
    }

    fn storage_describe(&mut self) -> Option<String> {
        self.host.storage_describe(&place(Root::Data))
    }

    fn http_get(&mut self, url: &str) -> Result<u32, String> {
        self.host.http_get(url)
    }

    fn set_clipboard(&mut self, text: &str) -> bool {
        self.host.set_clipboard(text)
    }
}

/// The spell table's flag for a spell cast only on the caster.
const SELF_TARGETED_FLAG: u32 = 0x8;

/// One spell of the client's table as the bot reads it (Decal's `Spell`).
pub fn spell_of(s: openac_plugin::magic::SpellInfo) -> Spell {
    Spell {
        id: to_decal_id(s.spell_id),
        name: s.name,
        family: i32::try_from(s.family).unwrap_or(0),
        difficulty: s.difficulty,
        school: school_of_skill(s.school),
        // Decal's "untargeted" is the table's self-targeted bit, not the
        // client's `is_untargeted` (worked out from the components, false
        // for most self buffs).
        is_untargeted: s.raw_flags & SELF_TARGETED_FLAG != 0,
        is_fellowship: s.is_fellowship,
        icon: short_icon(s.icon_id),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod fake;

/// The school number the bot works with (Decal's: 1 war, 2 life, 3 item,
/// 4 creature, 5 void) from the casting skill the client reports a spell's
/// school as (31 creature, 32 item, 33 life, 34 war, 43 void); 0 for none.
#[must_use]
pub fn school_of_skill(skill: u32) -> i32 {
    match skill {
        34 => crate::spells::school::WAR,
        33 => crate::spells::school::LIFE,
        32 => crate::spells::school::ITEM,
        31 => crate::spells::school::CREATURE,
        43 => crate::spells::school::VOID,
        _ => 0,
    }
}

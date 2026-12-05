//! A scriptable [`Game`] for the tests: every query answers from public
//! fields the test sets, every action is recorded in [`FakeGame::actions`],
//! storage is two in-memory maps.

use std::collections::BTreeMap;

use super::{
    Attribute, CharacterIdentity, CombatMode, Confirmation, Enchantment, Game, GameObject,
    GoToState, ObjectId, Position, Root, Spell, TradeInfo, Vitals, WalkReport,
};

/// Something the bot did.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A local chat line and its colour.
    Echo(String, u32),
    /// A line submitted to the chat pipeline.
    ChatSubmit(String),
    /// A cast: spell, target.
    Cast(i32, ObjectId),
    /// `UseItem`.
    UseItem(ObjectId),
    /// `ApplyItem`: tool, target.
    ApplyItem(ObjectId, ObjectId),
    /// `MoveItem`: item, container, slot, amount.
    MoveItem(ObjectId, ObjectId, i32, u32),
    /// A stack merge: source, target, amount.
    MergeItems(ObjectId, ObjectId, u32),
    /// `RequestId`.
    RequestId(ObjectId),
    /// `SetCombatMode`.
    SetCombatMode(CombatMode),
    /// `FaceHeading`.
    FaceHeading(f64),
    /// Stop moving.
    StopMoving,
    /// Walk to a place, arrival distance.
    GoToPlace(Position, f32),
    /// Stop the walk.
    StopGoTo,
    /// Open a trade with a player.
    TradeOpen(ObjectId),
    /// `TradeAdd`.
    TradeAdd(ObjectId),
    /// `TradeAccept`.
    TradeAccept,
    /// `TradeDecline`.
    TradeDecline,
    /// `TradeReset`.
    TradeReset,
    /// `TradeEnd`.
    TradeEnd,
    /// A dialog answer: context, accepted.
    AnswerDialog(u32, bool),
    /// `Logout`.
    Logout,
    /// End the session.
    RequestClose,
    /// An HTTP GET.
    HttpGet(String),
    /// The clipboard.
    SetClipboard(String),
}

/// The fake game. Set the fields, run the bot, read [`Self::actions`].
#[derive(Debug, Default)]
pub struct FakeGame {
    /// The clock, UTC milliseconds.
    pub now_ms: i64,
    /// The local offset from UTC, minutes.
    pub utc_offset_minutes: i32,
    /// The random seed handed out.
    pub seed: u64,
    /// The character (none: not in the world).
    pub character: Option<CharacterIdentity>,
    /// Character options by name.
    pub options: BTreeMap<String, bool>,
    /// Character integer properties.
    pub char_properties: BTreeMap<u32, i32>,
    /// Effective skills by id.
    pub skills: BTreeMap<u32, i32>,
    /// Known (trained) skills.
    pub known_skills: Vec<u32>,
    /// Effective Focus.
    pub focus: i32,
    /// Effective Self.
    pub self_attribute: i32,
    /// Stamina and mana.
    pub vitals: Vitals,
    /// The spellbook.
    pub spellbook: Vec<i32>,
    /// Enchantments.
    pub enchantments: Vec<Enchantment>,
    /// The spell table.
    pub spells: Vec<Spell>,
    /// Every known object.
    pub objects: Vec<GameObject>,
    /// Distances by pair of ids (either order).
    pub distances: Vec<((ObjectId, ObjectId), f64)>,
    /// The selection.
    pub selection: Option<ObjectId>,
    /// Busy.
    pub busy: bool,
    /// The chat input has focus.
    pub chat_input_active: bool,
    /// The combat mode.
    pub combat_mode: CombatMode,
    /// The character's position.
    pub position: Option<Position>,
    /// The trade.
    pub trade: TradeInfo,
    /// The open dialog.
    pub dialog: Option<Confirmation>,
    /// The latest walk: [`Game::go_to_place`] starts one (planning, the
    /// sequence one higher), [`Game::stop_go_to`] stops one under way; the
    /// test moves it on.
    pub walk: WalkReport,
    /// The data root's files.
    pub data: BTreeMap<String, Vec<u8>>,
    /// When each data-root file was last written (the clock then); a file
    /// put straight into [`Self::data`] reads 0.
    pub modified: BTreeMap<String, i64>,
    /// The keys appended to, in order (one per append).
    pub appends: Vec<String>,
    /// The shipped files.
    pub shipped: BTreeMap<String, Vec<u8>>,
    /// Folders created in the data root.
    pub folders: Vec<String>,
    /// Where the data root is said to be.
    pub data_root_description: Option<String>,
    /// The next HTTP handle.
    pub next_http: u32,
    /// Everything the bot did, in order.
    pub actions: Vec<Action>,
}

impl FakeGame {
    /// A character `name` on `server` with id `id`, in the world.
    #[must_use]
    pub fn with_character(id: ObjectId, name: &str, server: &str) -> Self {
        Self {
            character: Some(CharacterIdentity {
                id,
                name: name.to_owned(),
                server: server.to_owned(),
            }),
            now_ms: 1_700_000_000_000,
            seed: 1,
            combat_mode: CombatMode::Peace,
            ..Self::default()
        }
    }

    /// Adds an object (replacing one with the same id).
    pub fn add_object(&mut self, object: GameObject) {
        self.objects.retain(|o| o.id != object.id);
        self.objects.push(object);
    }

    /// Removes an object.
    pub fn remove_object(&mut self, id: ObjectId) {
        self.objects.retain(|o| o.id != id);
    }

    /// Moves the clock on.
    pub fn advance(&mut self, ms: i64) {
        self.now_ms += ms;
    }

    /// A data-root file as text (lossy), none when absent.
    #[must_use]
    pub fn data_text(&self, key: &str) -> Option<String> {
        self.data
            .get(key)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }

    /// The lines submitted to the chat pipeline, in order.
    #[must_use]
    pub fn submitted(&self) -> Vec<String> {
        self.actions
            .iter()
            .filter_map(|a| match a {
                Action::ChatSubmit(s) => Some(s.clone()),
                _ => None,
            })
            .collect()
    }

    /// The local lines echoed, in order.
    #[must_use]
    pub fn echoes(&self) -> Vec<String> {
        self.actions
            .iter()
            .filter_map(|a| match a {
                Action::Echo(s, _) => Some(s.clone()),
                _ => None,
            })
            .collect()
    }

    /// Forgets the recorded actions.
    pub fn clear_actions(&mut self) {
        self.actions.clear();
    }

    fn list(map: &BTreeMap<String, Vec<u8>>, prefix: &str) -> Vec<String> {
        let mut keys: Vec<String> = map
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect();
        keys.sort_by_key(|k| k.to_lowercase());
        keys
    }
}

impl Game for FakeGame {
    fn now_ms(&mut self) -> i64 {
        self.now_ms
    }

    fn utc_offset_minutes(&mut self) -> i32 {
        self.utc_offset_minutes
    }

    fn random_seed(&mut self) -> u64 {
        self.seed
    }

    fn character(&mut self) -> Option<CharacterIdentity> {
        self.character.clone()
    }

    fn character_option(&mut self, name: &str) -> Option<bool> {
        self.options.get(name).copied()
    }

    fn character_int_property(&mut self, property: u32) -> Option<i32> {
        self.char_properties.get(&property).copied()
    }

    fn effective_skill(&mut self, skill: u32) -> i32 {
        self.skills.get(&skill).copied().unwrap_or(0)
    }

    fn skill_known(&mut self, skill: u32) -> bool {
        self.known_skills.contains(&skill)
    }

    fn effective_attribute(&mut self, attribute: Attribute) -> i32 {
        match attribute {
            Attribute::Focus => self.focus,
            Attribute::Self_ => self.self_attribute,
        }
    }

    fn vitals(&mut self) -> Vitals {
        self.vitals
    }

    fn spellbook(&mut self) -> Vec<i32> {
        self.spellbook.clone()
    }

    fn is_spell_known(&mut self, id: i32) -> bool {
        self.spellbook.contains(&id)
    }

    fn enchantments(&mut self) -> Vec<Enchantment> {
        self.enchantments.clone()
    }

    fn spell(&mut self, id: i32) -> Option<Spell> {
        self.spells.iter().find(|s| s.id == id).cloned()
    }

    fn spell_by_name(&mut self, name: &str) -> Option<Spell> {
        super::decal_spell_by_name(&self.spells, name).cloned()
    }

    fn all_spells(&mut self) -> Vec<Spell> {
        self.spells.clone()
    }

    fn object(&mut self, id: ObjectId) -> Option<GameObject> {
        self.objects.iter().find(|o| o.id == id).cloned()
    }

    fn inventory(&mut self) -> Vec<GameObject> {
        self.objects
            .iter()
            .filter(|o| o.is_owned)
            .cloned()
            .collect()
    }

    fn objects(&mut self) -> Vec<GameObject> {
        self.objects.clone()
    }

    fn distance(&mut self, a: ObjectId, b: ObjectId) -> Option<f64> {
        self.distances
            .iter()
            .find(|((x, y), _)| (*x == a && *y == b) || (*x == b && *y == a))
            .map(|(_, d)| *d)
    }

    fn selection(&mut self) -> Option<ObjectId> {
        self.selection
    }

    fn is_busy(&mut self) -> bool {
        self.busy
    }

    fn chat_input_active(&mut self) -> bool {
        self.chat_input_active
    }

    fn combat_mode(&mut self) -> CombatMode {
        self.combat_mode
    }

    fn position(&mut self) -> Option<Position> {
        self.position
    }

    fn trade(&mut self) -> TradeInfo {
        self.trade.clone()
    }

    fn open_dialog(&mut self) -> Option<Confirmation> {
        self.dialog.clone()
    }

    fn echo(&mut self, text: &str, color: u32) {
        self.actions.push(Action::Echo(text.to_owned(), color));
    }

    fn chat_submit(&mut self, line: &str) {
        self.actions.push(Action::ChatSubmit(line.to_owned()));
    }

    fn cast(&mut self, spell_id: i32, target: ObjectId) -> bool {
        self.actions.push(Action::Cast(spell_id, target));
        true
    }

    fn use_item(&mut self, id: ObjectId) -> bool {
        self.actions.push(Action::UseItem(id));
        true
    }

    fn apply_item(&mut self, tool: ObjectId, target: ObjectId) -> bool {
        self.actions.push(Action::ApplyItem(tool, target));
        true
    }

    fn move_item(&mut self, id: ObjectId, container: ObjectId, slot: i32, amount: u32) -> bool {
        self.actions
            .push(Action::MoveItem(id, container, slot, amount));
        true
    }

    fn merge_items(&mut self, source: ObjectId, target: ObjectId, amount: u32) -> bool {
        self.actions
            .push(Action::MergeItems(source, target, amount));
        true
    }

    fn request_id(&mut self, id: ObjectId) {
        self.actions.push(Action::RequestId(id));
    }

    fn set_combat_mode(&mut self, mode: CombatMode) {
        self.actions.push(Action::SetCombatMode(mode));
    }

    fn face_heading(&mut self, degrees: f64) {
        self.actions.push(Action::FaceHeading(degrees));
    }

    fn stop_moving(&mut self) {
        self.actions.push(Action::StopMoving);
    }

    fn go_to_place(&mut self, place: Position, arrival_m: f32) -> bool {
        self.actions.push(Action::GoToPlace(place, arrival_m));
        self.walk = WalkReport {
            sequence: self.walk.sequence + 1,
            state: GoToState::Planning,
        };
        true
    }

    fn stop_go_to(&mut self) {
        self.actions.push(Action::StopGoTo);
        if self.walk.under_way() {
            self.walk.state = GoToState::Stopped;
        }
    }

    fn go_to_report(&mut self) -> WalkReport {
        self.walk
    }

    fn trade_open(&mut self, partner: ObjectId) -> bool {
        self.actions.push(Action::TradeOpen(partner));
        true
    }

    fn trade_add(&mut self, id: ObjectId) -> bool {
        self.actions.push(Action::TradeAdd(id));
        true
    }

    fn trade_accept(&mut self) -> bool {
        self.actions.push(Action::TradeAccept);
        true
    }

    fn trade_decline(&mut self) -> bool {
        self.actions.push(Action::TradeDecline);
        true
    }

    fn trade_reset(&mut self) -> bool {
        self.actions.push(Action::TradeReset);
        true
    }

    fn trade_end(&mut self) -> bool {
        self.actions.push(Action::TradeEnd);
        true
    }

    fn answer_dialog(&mut self, context_id: u32, accept: bool) -> bool {
        self.actions.push(Action::AnswerDialog(context_id, accept));
        if self
            .dialog
            .as_ref()
            .is_some_and(|d| d.context_id == context_id)
        {
            self.dialog = None;
        }
        true
    }

    fn logout(&mut self) {
        self.actions.push(Action::Logout);
    }

    fn request_close(&mut self) {
        self.actions.push(Action::RequestClose);
    }

    fn storage_read(&mut self, root: Root, key: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(match root {
            Root::Data => self.data.get(key).cloned(),
            Root::Shipped => self.shipped.get(key).cloned(),
        })
    }

    fn storage_write(&mut self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.data.insert(key.to_owned(), bytes.to_vec());
        self.modified.insert(key.to_owned(), self.now_ms);
        Ok(())
    }

    fn storage_append(&mut self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.appends.push(key.to_owned());
        self.data
            .entry(key.to_owned())
            .or_default()
            .extend_from_slice(bytes);
        self.modified.insert(key.to_owned(), self.now_ms);
        Ok(())
    }

    fn storage_modified(&mut self, root: Root, key: &str) -> Result<Option<i64>, String> {
        Ok(match root {
            Root::Data if self.data.contains_key(key) => {
                Some(self.modified.get(key).copied().unwrap_or(0))
            }
            _ => None,
        })
    }

    fn storage_list(&mut self, root: Root, prefix: &str) -> Result<Vec<String>, String> {
        Ok(match root {
            Root::Data => Self::list(&self.data, prefix),
            Root::Shipped => Self::list(&self.shipped, prefix),
        })
    }

    fn storage_delete(&mut self, key: &str) -> Result<bool, String> {
        self.modified.remove(key);
        Ok(self.data.remove(key).is_some())
    }

    fn storage_ensure_folder(&mut self, prefix: &str) -> Result<(), String> {
        if !self.folders.iter().any(|f| f == prefix) {
            self.folders.push(prefix.to_owned());
        }
        Ok(())
    }

    fn storage_describe(&mut self) -> Option<String> {
        self.data_root_description.clone()
    }

    fn http_get(&mut self, url: &str) -> Result<u32, String> {
        self.actions.push(Action::HttpGet(url.to_owned()));
        // What the host refuses: another scheme, credentials, no host, or
        // spaces and control characters anywhere.
        let rest = url
            .strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"));
        let authority = rest.map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
        if url.bytes().any(|b| b <= b' ' || b == 0x7F)
            || authority.is_none_or(|a| a.is_empty() || a.contains('@'))
        {
            return Err(format!("refused: {url}"));
        }
        self.next_http += 1;
        Ok(self.next_http)
    }

    fn set_clipboard(&mut self, text: &str) -> bool {
        self.actions.push(Action::SetClipboard(text.to_owned()));
        true
    }
}

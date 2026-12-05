//! A job's data (`ItemBundle.cs`, §3.2, §4.12): the owner, the modes, the
//! owner's persisted [`PlayerData`] and the job's scratch, with the item
//! validation of tinkering and crafting (§4.2.1, §4.3.3).
//!
//! A bundle is shared by the dispatcher and the states of one job as a
//! [`BundleRef`]. Never hold a `borrow_mut()` across a call that may reach
//! the current job's bundle (the stats functions, the dispatcher): take
//! what is needed, drop the borrow, then call.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bot::Ctx;
use crate::game::{BoolKey, GameObject, LongKey, ObjectClass, ObjectId, Root};
use crate::player_data::PlayerData;
use crate::recipes::{IngredientList, Recipe, RecipeStep};
use crate::storage;
use crate::util;
use crate::{salvage, spells};

/// A shared job.
pub type BundleRef = Rc<RefCell<ItemBundle>>;

/// What the job is (`CraftMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum CraftMode {
    #[default]
    None = 0,
    Unknown = 1,
    WeaponTinkering = 2,
    PrimaryPortal = 3,
    SecondaryPortal = 4,
    CheckSkills = 5,
    GiveBackItems = 6,
    Buff = 7,
    PortalGem = 8,
    Recipe = 9,
    Crafting = 10,
    InfiniteRations = 11,
    InfiniteLeather = 12,
    InfiniteDye = 13,
}

/// Which equipment set to wear (`EquipMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum EquipMode {
    #[default]
    None = 0,
    Idle = 1,
    Buff = 2,
    Tinker = 3,
    SummonPortal = 4,
    Craft = 5,
}

/// What kind of item is being tinkered (`CraftTargetType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum CraftTargetType {
    #[default]
    None = 0,
    Unkown = 1,
    Weapon = 2,
    Armor = 3,
    Jewelry = 4,
}

/// Which weapon (`WeaponType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum WeaponType {
    #[default]
    None = 0,
    Wand = 1,
    Melee = 2,
    Missile = 3,
}

/// One job.
#[derive(Debug, Clone, Default)]
pub struct ItemBundle {
    /// What the job is.
    pub craft_mode: CraftMode,
    /// The tinker target's kind.
    pub target_type: CraftTargetType,
    /// The tinker target's weapon kind.
    pub weapon_type: WeaponType,
    /// The success chance last read from the craft question.
    pub success_chance: f64,
    /// The question's text, rewritten for the customer.
    pub success_chance_full_string: String,
    invalid_reason: String,
    is_valid: bool,
    owner: Option<String>,
    buff_profile: String,
    use_item_id: ObjectId,
    use_item_on_id: ObjectId,
    /// Tinkers already on the target.
    pub tinker_count: i32,
    /// The owner's persisted data; none for an ownerless job (force-buff,
    /// re-equip), where the original's `playerData` was null.
    pub player_data: Option<PlayerData>,
    equip_mode: EquipMode,
    /// The chosen recipe.
    pub recipe: Option<Recipe>,
    /// The recipe steps left.
    pub recipe_steps: Vec<RecipeStep>,
    /// The ingredient tally.
    pub recipe_ingredients: IngredientList,
    /// The tally at the start.
    pub original_recipe_ingredients: IngredientList,
    force_buff: bool,
    /// The job applies an imbue salvage.
    pub is_imbue: bool,
    /// The owner had a resumable file when the bundle was built.
    pub was_paused: bool,
    /// The job was paused (crafting).
    pub is_paused: bool,
    /// The owner's file was read.
    pub did_load: bool,
    portal_command: String,
    destroyed_ids: Vec<ObjectId>,
    /// The salvages' short names in application order.
    pub sorted_salvage_names: String,
    has_assigned_steps: bool,
    /// The chosen infinite dye.
    pub infinite_dye: Option<String>,
}

impl ItemBundle {
    /// `new ItemBundle()`: no owner, no player data.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `new ItemBundle(playerName)`: loads the player's file (§4.12.2).
    pub fn for_player(cx: &mut Ctx<'_>, player: &str) -> Self {
        let mut bundle = Self {
            owner: Some(player.to_owned()),
            ..Self::default()
        };
        let paths = cx.paths();
        if storage::exists(cx.game, &paths.resumable_user(player)) {
            bundle.was_paused = true;
        }
        bundle.load_player_data(cx);
        bundle
    }

    /// Wraps it for sharing.
    #[must_use]
    pub fn into_ref(self) -> BundleRef {
        Rc::new(RefCell::new(self))
    }

    /// `GetOwner`.
    #[must_use]
    pub fn owner(&self) -> String {
        self.owner.clone().unwrap_or_default()
    }

    /// `SetOwner`.
    pub fn set_owner(&mut self, name: &str) {
        self.owner = Some(name.to_owned());
    }

    /// `HasOwner`.
    #[must_use]
    pub fn has_owner(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| !o.is_empty())
    }

    /// `SetCraftMode`.
    pub fn set_craft_mode(&mut self, mode: CraftMode) {
        self.craft_mode = mode;
    }

    /// `GetCraftMode`.
    #[must_use]
    pub fn craft_mode(&self) -> CraftMode {
        self.craft_mode
    }

    /// `SetEquipMode`.
    pub fn set_equip_mode(&mut self, mode: EquipMode) {
        self.equip_mode = mode;
    }

    /// `GetEquipMode`.
    #[must_use]
    pub fn equip_mode(&self) -> EquipMode {
        self.equip_mode
    }

    /// `SetForceBuffMode`.
    pub fn set_force_buff_mode(&mut self, force: bool) {
        self.force_buff = force;
    }

    /// `GetForceBuffMode`.
    #[must_use]
    pub fn force_buff_mode(&self) -> bool {
        self.force_buff
    }

    /// `IsPortalCraftMode`.
    #[must_use]
    pub fn is_portal_craft_mode(&self) -> bool {
        matches!(
            self.craft_mode,
            CraftMode::PrimaryPortal | CraftMode::SecondaryPortal | CraftMode::PortalGem
        )
    }

    /// `SetPortalCommand`.
    pub fn set_portal_command(&mut self, command: &str) {
        command.clone_into(&mut self.portal_command);
    }

    /// `GetPortalCommand`.
    #[must_use]
    pub fn portal_command(&self) -> &str {
        &self.portal_command
    }

    /// `SetBuffProfiles`.
    pub fn set_buff_profiles(&mut self, profiles: &str) {
        profiles.clone_into(&mut self.buff_profile);
    }

    /// `GetBuffProfiles`.
    #[must_use]
    pub fn buff_profiles(&self) -> &str {
        &self.buff_profile
    }

    /// `IsValid`.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    /// `GetInvalidReason`: none when empty.
    #[must_use]
    pub fn invalid_reason(&self) -> Option<String> {
        (!self.invalid_reason.is_empty()).then(|| self.invalid_reason.clone())
    }

    /// `SetInfiniteDye`.
    pub fn set_infinite_dye(&mut self, dye: &str) {
        self.infinite_dye = Some(dye.to_owned());
    }

    /// The player data's job type (`playerData.jobType`), empty without it.
    #[must_use]
    pub fn job_type(&self) -> String {
        self.player_data
            .as_ref()
            .map(|d| d.job_type.clone())
            .unwrap_or_default()
    }

    /// Sets `playerData.jobType` (the job states' constructors).
    pub fn set_job_type(&mut self, job_type: &str) {
        if let Some(d) = self.player_data.as_mut() {
            job_type.clone_into(&mut d.job_type);
        }
    }

    /// `GetItems`: the job's item ids.
    #[must_use]
    pub fn items(&self) -> Vec<ObjectId> {
        self.player_data
            .as_ref()
            .map(|d| d.item_ids.clone())
            .unwrap_or_default()
    }

    /// `HasItems`.
    #[must_use]
    pub fn has_items(&self) -> bool {
        self.player_data
            .as_ref()
            .is_some_and(|d| !d.item_ids.is_empty())
    }

    // ---- The player's file. ----

    fn json_path(&self, cx: &mut Ctx<'_>) -> String {
        let paths = cx.paths();
        let owner = self.owner();
        let resumable = paths.resumable_user(&owner);
        if storage::exists(cx.game, &resumable) {
            resumable
        } else {
            paths.user(&owner)
        }
    }

    /// `LoadPlayerData`: a file that does not parse (as Newtonsoft read it)
    /// is deleted and the data starts fresh (`DidLoad` false). A file
    /// holding `null` or nothing parsed to no data; the original then threw
    /// reading it, logged that, deleted the file and kept no data.
    fn load_player_data(&mut self, cx: &mut Ctx<'_>) {
        let path = self.json_path(cx);
        let text = match storage::read_text(cx.game, Root::Data, &path) {
            Ok(t) => t,
            Err(e) => {
                cx.exception("ItemBundle.LoadPlayerData", &e);
                None
            }
        };
        let mut data = match text {
            Some(text) => match PlayerData::read_json(&text) {
                Ok(Some(d)) => {
                    self.did_load = true;
                    d
                }
                Ok(None) => {
                    self.did_load = true;
                    self.player_data = None;
                    cx.exception(
                        "ItemBundle.LoadPlayerData",
                        "Object reference not set to an instance of an object.",
                    );
                    let _ = cx.game.storage_delete(&path);
                    return;
                }
                Err(_) => {
                    self.player_data = Some(PlayerData::new(&self.owner()));
                    let _ = cx.game.storage_delete(&path);
                    self.did_load = false;
                    return;
                }
            },
            None => PlayerData::new(&self.owner()),
        };
        for id in data.item_ids.clone() {
            if !data.stolen_item_ids.contains(&id) {
                data.stolen_item_ids.push(id);
            }
        }
        if !self.was_paused {
            data.item_ids.clear();
        }
        self.player_data = Some(data);
    }

    /// `SavePlayerData`: the recipe's name and every identified item's full
    /// loot name recorded, then written through `<file>.new`.
    pub fn save_player_data(&mut self, cx: &mut Ctx<'_>) {
        let path = self.json_path(cx);
        let recipe = self.recipe.as_ref().map(|r| r.name.clone());
        let Some(data) = self.player_data.as_mut() else {
            cx.exception(
                "ItemBundle.SavePlayerData",
                "Object reference not set to an instance of an object.",
            );
            return;
        };
        if let Some(name) = recipe {
            data.recipe = name;
        }
        for id in data.item_ids.clone() {
            if let Some(o) = cx.game.object(id)
                && o.has_id_data
            {
                data.item_descriptions.insert(id, util::full_loot_name(&o));
            }
        }
        let json = data.to_json();
        if let Err(e) = storage::save_via_new(cx.game, &path, json.as_bytes()) {
            cx.exception("ItemBundle.SavePlayerData", &e);
        }
    }

    /// `Unpause`: saved, then the resumable file moved back to `users/`.
    pub fn unpause(&mut self, cx: &mut Ctx<'_>) {
        self.is_paused = false;
        self.save_player_data(cx);
        let paths = cx.paths();
        let src = paths.resumable_user(&self.owner());
        let dest = paths.user(&self.owner());
        let Some(bytes) = storage::read_bytes(cx.game, Root::Data, &src) else {
            return;
        };
        let moved = cx
            .game
            .storage_delete(&dest)
            .and_then(|_| cx.game.storage_write(&dest, &bytes))
            .and_then(|()| cx.game.storage_delete(&src).map(|_| ()));
        if let Err(e) = moved {
            cx.exception("ItemBundle.Unpause", &e);
        }
    }

    /// `Pause`: saved, then `users/<name>.json` copied over the resumable
    /// file.
    pub fn pause(&mut self, cx: &mut Ctx<'_>) {
        self.is_paused = true;
        self.save_player_data(cx);
        self.copy_to_resumable(cx, "ItemBundle.Pause");
    }

    /// `MarkAsActive` (a job starts): saved, then copied to `resumable/`.
    pub fn mark_as_active(&mut self, cx: &mut Ctx<'_>) {
        self.save_player_data(cx);
        self.copy_to_resumable(cx, "ItemBundle.MarkAsActive");
    }

    fn copy_to_resumable(&self, cx: &mut Ctx<'_>, what: &str) {
        let paths = cx.paths();
        let src = paths.user(&self.owner());
        let dest = paths.resumable_user(&self.owner());
        match storage::read_bytes(cx.game, Root::Data, &src) {
            Some(bytes) => {
                if let Err(e) = cx.game.storage_write(&dest, &bytes) {
                    cx.exception(what, &e);
                }
            }
            None => cx.exception(what, &format!("Could not find file '{src}'.")),
        }
    }

    // ---- Items. ----

    fn object(cx: &mut Ctx<'_>, id: ObjectId) -> Option<GameObject> {
        cx.game.object(id)
    }

    /// The job's known item objects, in item order.
    fn objects(&self, cx: &mut Ctx<'_>) -> Vec<GameObject> {
        self.items()
            .into_iter()
            .filter_map(|id| Self::object(cx, id))
            .collect()
    }

    /// `AddWorldObject(wo, skipCheck)`: validates (unless skipping), adds the
    /// id, notes the target's kind and recomputes the targets.
    pub fn add_world_object(
        &mut self,
        cx: &mut Ctx<'_>,
        object: &GameObject,
        skip_check: bool,
    ) -> bool {
        if !skip_check && !self.can_add_world_object(cx, object) {
            self.is_valid = false;
            return false;
        }
        if let Some(d) = self.player_data.as_mut() {
            d.item_ids.push(object.id);
        }
        if !skip_check {
            self.set_target_craft_type(object);
            self.is_valid = self.check_is_valid();
            if self.is_valid {
                self.set_item_targets(cx);
            }
        }
        self.is_valid
    }

    fn set_target_craft_type(&mut self, object: &GameObject) {
        if matches!(
            self.target_type,
            CraftTargetType::None | CraftTargetType::Unkown
        ) {
            if is_wand_or_weapon(object) {
                self.target_type = CraftTargetType::Weapon;
                self.weapon_type = match object.object_class {
                    ObjectClass::WandStaffOrb => WeaponType::Wand,
                    ObjectClass::MeleeWeapon => WeaponType::Melee,
                    ObjectClass::MissileWeapon => WeaponType::Missile,
                    _ => self.weapon_type,
                };
            } else if object.object_class == ObjectClass::Armor {
                self.target_type = CraftTargetType::Armor;
            } else if object.object_class == ObjectClass::Jewelry {
                self.target_type = CraftTargetType::Jewelry;
            }
            if self.target_type == CraftTargetType::None {
                self.target_type = CraftTargetType::Unkown;
            }
        }
    }

    /// `CheckIsValid` (always true in the original).
    #[must_use]
    pub fn check_is_valid(&self) -> bool {
        true
    }

    /// `CanAddWorldObject` (§4.2.1).
    fn can_add_world_object(&mut self, cx: &mut Ctx<'_>, object: &GameObject) -> bool {
        if is_valid_buff_item(cx, Some(object))
            && !spells::has_item_enchantments_already(cx, object)
        {
            if util::is_rare(Some(object)) && !spells::can_use_rare(cx) {
                let wait = spells::time_until_can_use_rare_again(cx);
                self.invalid_reason = format!(
                    "I need to wait {} until I can use another rare.",
                    util::friendly_time_secs(wait, false)
                );
                return false;
            }
            return true;
        }
        if self.craft_mode == CraftMode::InfiniteLeather {
            if object.long(LongKey::Material, 0) > 0 && object.long(LongKey::Workmanship, 0) > 0 {
                return true;
            }
            "You can only add leather to lootgen items.".clone_into(&mut self.invalid_reason);
            return false;
        }
        if self.craft_mode == CraftMode::InfiniteDye {
            if object.bool_value(BoolKey::Dyeable, false) {
                return true;
            }
            self.invalid_reason = format!(
                "That item doesn't appear to be dyeable: {}",
                util::display_name(object)
            );
            return false;
        }
        let target = self.target_item(cx);
        let imbues = self.imbue_salvages(cx);
        if salvage::is_imbue_salvage(object) && !imbues.is_empty() {
            self.invalid_reason = format!(
                "You can only add one imbue salvage to an item, you already added {}",
                util::item_name(&imbues[0])
            );
            return false;
        }
        let salvages = self.salvages(cx);
        if let Some(target) = target {
            if is_wand_or_weapon(object) {
                self.invalid_reason = format!(
                    "You can only add one target item to be tinkered, you already added your {}!",
                    util::item_name(object)
                );
                return false;
            } else if object.object_class == ObjectClass::Salvage {
                if !self.check_salvage_against_target(object, &target) {
                    if self.invalid_reason.is_empty() {
                        self.invalid_reason = format!(
                            "I can't add {} to your {}, that's the wrong type of salvage!",
                            util::item_name(object),
                            util::item_name(&target)
                        );
                    }
                    return false;
                }
                let count = i32::try_from(salvages.len()).unwrap_or(i32::MAX);
                if target
                    .long(LongKey::NumberTimesTinkered, 0)
                    .wrapping_add(count)
                    >= 10
                {
                    "You can only tinker an item 10 times.  That's too much salvage."
                        .clone_into(&mut self.invalid_reason);
                    return false;
                }
            }
        } else {
            if object.object_class == ObjectClass::Salvage && salvages.len() >= 10 {
                "You can only tinker an item 10 times.  That's too much salvage."
                    .clone_into(&mut self.invalid_reason);
                return false;
            }
            if is_tinkerable(object) && object.object_class != ObjectClass::Salvage {
                if object.long(LongKey::NumberTimesTinkered, 0) >= 10 {
                    "That item has already been tinkered 10 times, that's the max!"
                        .clone_into(&mut self.invalid_reason);
                    return false;
                }
                for s in &salvages {
                    if !self.check_salvage_against_target(s, object) {
                        if self.invalid_reason.is_empty() {
                            self.invalid_reason = format!(
                                "I wouldn't be able to apply the {} to your {}",
                                util::item_name(s),
                                util::item_name(object)
                            );
                        }
                        return false;
                    }
                }
            }
        }
        true
    }

    /// `CheckSalvageAgainstTarget`.
    pub fn check_salvage_against_target(
        &mut self,
        salvage_object: &GameObject,
        target: &GameObject,
    ) -> bool {
        if salvage::is_imbue_salvage(salvage_object) && target.long(LongKey::Imbued, 0) > 0 {
            self.invalid_reason = format!(
                "I can't add {} to your {}, it's already imbued!",
                util::item_name(salvage_object),
                util::item_name(target)
            );
            return false;
        }
        can_apply_to(salvage_object, target)
    }

    /// `CheckIsValidFinal` (§4.2.1, §4.3.3): at the customer's accept.
    pub fn check_is_valid_final(&mut self, cx: &mut Ctx<'_>) -> bool {
        if matches!(
            self.craft_mode,
            CraftMode::InfiniteLeather | CraftMode::InfiniteDye
        ) {
            return true;
        }
        let salvages = self.salvages(cx);
        if salvages.is_empty() {
            return self.check_valid_recipe(cx);
        }
        let target_id = self.target_id(cx);
        let target = Self::object(cx, target_id);
        if self.has_only_buff_items(cx) {
            return true;
        }
        let Some(target) = target.filter(|_| target_id != 0) else {
            "You didn't add an item for me to use those salvages on."
                .clone_into(&mut self.invalid_reason);
            return false;
        };
        for s in &salvages {
            if !self.check_salvage_against_target(s, &target) {
                self.invalid_reason = format!(
                    "I can't use the {} on the {}",
                    util::item_name(s),
                    util::item_name(&target)
                );
                return false;
            }
        }
        self.check_is_valid()
    }

    /// `CheckValidRecipe` (§4.3.3).
    pub fn check_valid_recipe(&mut self, cx: &mut Ctx<'_>) -> bool {
        let mut provided = IngredientList::default();
        let mut has_dyeable = false;
        for o in self.objects(cx) {
            if o.bool_value(BoolKey::Dyeable, false) {
                if has_dyeable {
                    "You already added a Dyeable item, please only add one at a time."
                        .clone_into(&mut self.invalid_reason);
                    return false;
                }
                has_dyeable = true;
                provided.add("DYEABLE_ITEM", 1);
            } else {
                provided.add(&o.name, o.long(LongKey::StackCount, 1));
            }
        }
        let results = crate::recipes::find_by_ingredients(cx, &provided);
        if results.len() > 1 {
            if results[0].has_all_ingredients(&provided) {
                return true;
            }
            let mut names = Vec::new();
            let mut more = 0;
            for r in &results {
                if names.len() < 5 {
                    names.push(r.name.clone());
                } else {
                    more += 1;
                }
            }
            let more_text = if more > 0 {
                format!(" (+{more} more)")
            } else {
                String::new()
            };
            self.invalid_reason = format!(
                "If you had more ingredients, I could make the following: {}{more_text}\nTell me 'recipe Wedding Cake' for more information about a recipe.",
                names.join(", ")
            );
            return false;
        } else if results.len() == 1 {
            let needed = results[0].needed_ingredients(&provided);
            if needed.count() == 0 {
                return true;
            }
            self.invalid_reason = format!(
                "I am missing the following ingredients to make {}: {}{}",
                results[0].name,
                needed.summary(),
                results[0].all_tools_needed(cx).join(", ")
            );
            return false;
        }
        self.invalid_reason = format!(
            "I don't know how to make anything with those ingredients: {}",
            provided.summary()
        );
        false
    }

    /// `GetIngredientList`: armor or dyeable items as `DYEABLE_ITEM`, others
    /// by name and stack size.
    pub fn ingredient_list(&self, cx: &mut Ctx<'_>) -> IngredientList {
        let mut list = IngredientList::default();
        for o in self.objects(cx) {
            if o.object_class == ObjectClass::Armor || o.bool_value(BoolKey::Dyeable, false) {
                list.add("DYEABLE_ITEM", 1);
            } else {
                list.add(&o.name, o.long(LongKey::StackCount, 1));
            }
        }
        list
    }

    /// `SetRecipeIngredientList`.
    pub fn set_recipe_ingredient_list(&mut self, ingredients: &IngredientList) {
        self.recipe_ingredients = ingredients.clone();
        self.original_recipe_ingredients = ingredients.clone();
    }

    /// `GetOriginalIngredientList`.
    #[must_use]
    pub fn original_ingredient_list(&self) -> IngredientList {
        self.original_recipe_ingredients.clone()
    }

    /// `GetValidRecipeIngredients`: the bundle's ingredients that are in the
    /// recipe's full ingredients.
    pub fn valid_recipe_ingredients(&self, cx: &mut Ctx<'_>) -> IngredientList {
        let mut ingredients = self.ingredient_list(cx);
        if let Some(recipe) = &self.recipe {
            let full = recipe.full_ingredients();
            for name in ingredients.names() {
                if !full.contains(&name) {
                    ingredients.remove_all(&name);
                }
            }
        }
        ingredients
    }

    /// `SetRecipe`: the recipe and its steps for the bundle's ingredients.
    pub fn set_recipe(&mut self, cx: &mut Ctx<'_>, recipe: Recipe) {
        let ingredients = self.ingredient_list(cx);
        self.recipe_steps = recipe.steps_for(&ingredients);
        self.recipe = Some(recipe);
    }

    /// `GetCurrentRecipeStep`: the next step, the steps recomputed from the
    /// bundle when none are left (once only for a dye recipe).
    pub fn current_recipe_step(&mut self, cx: &mut Ctx<'_>) -> Option<RecipeStep> {
        let recipe = self.recipe.clone()?;
        let ingredients = self.ingredient_list(cx);
        if !self.has_recipe_steps_left() {
            if ingredients.contains("DYEABLE_ITEM") && !self.has_assigned_steps {
                self.recipe_steps = recipe.steps_for(&ingredients);
                self.has_assigned_steps = true;
            } else if !ingredients.contains("DYEABLE_ITEM") {
                self.recipe_steps = recipe.steps_for(&ingredients);
            }
        }
        self.recipe_steps.first().cloned()
    }

    /// `HasRecipeStepsLeft`.
    #[must_use]
    pub fn has_recipe_steps_left(&self) -> bool {
        !self.recipe_steps.is_empty()
    }

    /// `HasItemsLeftToWorkOn`: salvage left.
    pub fn has_items_left_to_work_on(&self, cx: &mut Ctx<'_>) -> bool {
        !self.salvages(cx).is_empty()
    }

    /// `GetUseItemTarget`: the next salvage (and notes whether the job has
    /// an imbue).
    pub fn use_item_target(&mut self, cx: &mut Ctx<'_>) -> ObjectId {
        self.is_imbue = !self.imbue_salvages(cx).is_empty();
        self.use_item_id
    }

    /// `GetUseItemOnTarget`.
    #[must_use]
    pub fn use_item_on_target(&self) -> ObjectId {
        self.use_item_on_id
    }

    /// `GetStolenItems` (§4.6): inventory objects the player ever handed
    /// over (described) or in the current item list.
    pub fn stolen_items(&self, cx: &mut Ctx<'_>) -> Vec<ObjectId> {
        let Some(d) = &self.player_data else {
            return Vec::new();
        };
        let mut stolen = Vec::new();
        for o in cx.game.inventory() {
            if (d.item_descriptions.contains_key(&o.id) || d.item_ids.contains(&o.id))
                && !stolen.contains(&o.id)
            {
                stolen.push(o.id);
            }
        }
        stolen
    }

    /// `SetItemDestroyed`.
    pub fn set_item_destroyed(&mut self, cx: &mut Ctx<'_>, id: ObjectId) {
        if let Some(d) = self.player_data.as_mut()
            && let Some(at) = d.item_ids.iter().position(|i| *i == id)
        {
            d.item_ids.remove(at);
        }
        self.destroyed_ids.push(id);
        cx.echo(&format!("Item {id} marked as destroyed"));
        self.save_player_data(cx);
    }

    /// `RemoveItem`.
    pub fn remove_item(&mut self, cx: &mut Ctx<'_>, id: ObjectId) {
        let mut removed = false;
        if let Some(d) = self.player_data.as_mut()
            && let Some(at) = d.item_ids.iter().position(|i| *i == id)
        {
            d.item_ids.remove(at);
            removed = true;
        }
        if removed {
            cx.echo(&format!("Item {id} marked as removed"));
        }
        self.save_player_data(cx);
    }

    /// `ClearItems`.
    pub fn clear_items(&mut self, cx: &mut Ctx<'_>) {
        self.is_valid = true;
        if let Some(d) = self.player_data.as_mut() {
            d.item_ids.clear();
        }
        self.save_player_data(cx);
    }

    /// `AddStolenItemsToMainItems`.
    pub fn add_stolen_items_to_main_items(&mut self, cx: &mut Ctx<'_>) {
        if let Some(d) = self.player_data.as_mut() {
            for id in d.stolen_item_ids.clone() {
                if !d.item_ids.contains(&id) {
                    d.item_ids.push(id);
                }
            }
            d.stolen_item_ids.clear();
        }
        self.save_player_data(cx);
    }

    /// `GetItemNames()`: salvage by its bag name, others by item name.
    pub fn item_names(&self, cx: &mut Ctx<'_>) -> String {
        self.objects(cx)
            .iter()
            .map(|o| {
                if o.object_class == ObjectClass::Salvage {
                    salvage::bag_name(o)
                } else {
                    util::item_name(o)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `GetItemNames(true)`: the cached names (`itemNames`, never written).
    #[must_use]
    pub fn cached_item_names(&self) -> String {
        let Some(d) = &self.player_data else {
            return String::new();
        };
        d.item_ids
            .iter()
            .filter_map(|id| d.item_names.get(id).filter(|n| !n.is_empty()).cloned())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// `GetTargetItem`.
    pub fn target_item(&self, cx: &mut Ctx<'_>) -> Option<GameObject> {
        let id = self.target_id(cx);
        Self::object(cx, id)
    }

    /// `GetTargetId`: the first weapon or wand, else armor, else jewelry.
    pub fn target_id(&self, cx: &mut Ctx<'_>) -> ObjectId {
        let objects = self.objects(cx);
        objects
            .iter()
            .find(|o| is_wand_or_weapon(o))
            .or_else(|| {
                objects
                    .iter()
                    .find(|o| o.object_class == ObjectClass::Armor)
            })
            .or_else(|| {
                objects
                    .iter()
                    .find(|o| o.object_class == ObjectClass::Jewelry)
            })
            .map_or(0, |o| o.id)
    }

    /// `SetItemTargets`: salvages ordered imbue first then by workmanship;
    /// the first is the next to apply, the target is [`Self::target_id`].
    pub fn set_item_targets(&mut self, cx: &mut Ctx<'_>) {
        let mut salvages = self.salvages(cx);
        // .NET's (unstable) quicksort: equal workmanships keep its order.
        salvage::sort_application_order(&mut salvages);
        let names: Vec<String> = salvages
            .iter()
            .filter_map(|s| Self::object(cx, s.id))
            .map(|o| util::item_short_name(Some(&o)))
            .collect();
        self.sorted_salvage_names = names.join(", ");
        if let Some(first) = salvages.first() {
            self.use_item_id = first.id;
        }
        self.use_item_on_id = self.target_id(cx);
    }

    /// `GetImbueSalvages`.
    pub fn imbue_salvages(&self, cx: &mut Ctx<'_>) -> Vec<GameObject> {
        self.objects(cx)
            .into_iter()
            .filter(salvage::is_imbue_salvage)
            .collect()
    }

    /// `GetWeaponImbueSalvages`.
    pub fn weapon_imbue_salvages(&self, cx: &mut Ctx<'_>) -> Vec<GameObject> {
        self.objects(cx)
            .into_iter()
            .filter(salvage::is_weapon_imbue_salvage)
            .collect()
    }

    /// `GetSalvages` (and `GetWeaponTinkeringSalvages`): every salvage.
    pub fn salvages(&self, cx: &mut Ctx<'_>) -> Vec<GameObject> {
        self.objects(cx)
            .into_iter()
            .filter(|o| o.object_class == ObjectClass::Salvage)
            .collect()
    }

    /// `HasBuffItems`.
    pub fn has_buff_items(&self, cx: &mut Ctx<'_>) -> bool {
        !self.buff_items(cx).is_empty()
    }

    /// `GetBuffItems`: items named in `buffitems.xml`.
    pub fn buff_items(&self, cx: &mut Ctx<'_>) -> Vec<ObjectId> {
        let mut found = Vec::new();
        for id in self.items() {
            let o = Self::object(cx, id);
            if is_valid_buff_item(cx, o.as_ref())
                && let Some(o) = o
            {
                found.push(o.id);
            }
        }
        found
    }

    /// `GetBuffItem`: the first buff item, 0 for none.
    pub fn buff_item(&self, cx: &mut Ctx<'_>) -> ObjectId {
        self.buff_items(cx).first().copied().unwrap_or(0)
    }

    /// `HasOnlyBuffItems` (also true for no items).
    pub fn has_only_buff_items(&self, cx: &mut Ctx<'_>) -> bool {
        self.buff_items(cx).len() == self.items().len()
    }
}

/// `ItemBundle.IsWandOrWeapon`.
#[must_use]
pub fn is_wand_or_weapon(object: &GameObject) -> bool {
    matches!(
        object.object_class,
        ObjectClass::MeleeWeapon | ObjectClass::MissileWeapon | ObjectClass::WandStaffOrb
    )
}

/// `IsWorldObjectTinkerable`: workmanship at least 1.
#[must_use]
pub fn is_tinkerable(object: &GameObject) -> bool {
    object.long(LongKey::Workmanship, 0) >= 1
}

/// Whether a salvage can go on a target of its class (§4.2.3).
#[must_use]
pub fn can_apply_to(salvage_object: &GameObject, target: &GameObject) -> bool {
    match target.object_class {
        ObjectClass::MeleeWeapon => salvage::is_able_to_apply_to_melee_weapon(salvage_object),
        ObjectClass::MissileWeapon => salvage::is_able_to_apply_to_missile_weapon(salvage_object),
        ObjectClass::WandStaffOrb => salvage::is_able_to_apply_to_any_magic_weapon(salvage_object),
        ObjectClass::Armor => salvage::is_able_to_apply_to_armor(salvage_object),
        ObjectClass::Jewelry => salvage::is_able_to_apply_to_jewelry(salvage_object),
        _ => false,
    }
}

/// `Util.IsValidBuffItem`: the object's name is listed in
/// `Resources/buffitems.xml` (read on every call, as the original did;
/// echoes `Could not load …` when the file is missing).
pub fn is_valid_buff_item(cx: &mut Ctx<'_>, object: Option<&GameObject>) -> bool {
    let Some(object) = object else {
        return false;
    };
    let Some(text) = storage::read_resource_text(cx.game, "buffitems.xml") else {
        cx.echo(&format!(
            "Could not load {}buffitems.xml",
            storage::RESOURCES
        ));
        return false;
    };
    let doc = match crate::xml::Document::parse(&text) {
        Ok(doc) => doc,
        Err(e) => {
            cx.exception("Util.IsValidBuffItem", &e);
            return false;
        }
    };
    doc.root().is_some_and(|root| {
        root.elements()
            .filter_map(|e| e.attribute("name"))
            .any(|name| !name.is_empty() && name == object.name)
    })
}

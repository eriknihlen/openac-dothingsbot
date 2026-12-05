//! A customer's persisted data (`PlayerData.cs`, §4.12.1), read and written
//! as Newtonsoft.Json 11 wrote it (§6.8): `Formatting.Indented`, CRLF,
//! fields in declaration order, doubles as .NET Framework's `"R"` with
//! `.0` added, no final line break.

use openac_plugin_compat::json::{self, JsonNumber, JsonValue, newtonsoft};

use crate::lenient_json;
use crate::util::{OrderedMap, round_digits};

/// The writer options: indented, .NET Framework numbers, CRLF.
pub(crate) const JSON_OPTIONS: newtonsoft::Options = newtonsoft::Options {
    formatting: newtonsoft::Formatting::Indented,
    floats: newtonsoft::Floats::Framework,
    new_line: "\r\n",
};

/// One customer's data.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct PlayerData {
    /// `PlayerName`; none when the file held `null` (then written `null`).
    pub player_name: Option<String>,
    pub balance: i64,
    pub lowest_successful_tinker_chance: f64,
    pub lowest_successful_tinker_chance_description: String,
    pub highest_failed_tinker_chance: f64,
    pub highest_failed_tinker_chance_description: String,
    pub current_imbue_landed_streak: i32,
    pub highest_imbue_landed_streak: i32,
    pub current_imbue_failed_streak: i32,
    pub highest_imbue_failed_streak: i32,
    pub salvage_bags_used: OrderedMap<String, i32>,
    pub items_blown_up_by_salvage_type: OrderedMap<String, i32>,
    pub imbues_landed_by_salvage_type: OrderedMap<String, i32>,
    pub imbues_failed_by_salvage_type: OrderedMap<String, i32>,
    pub portals_summoned: OrderedMap<String, i32>,
    pub commands_issued: OrderedMap<String, i32>,
    pub total_buffs_cast: i32,
    pub total_buff_profiles_cast: i32,
    pub fizzles: i32,
    pub total_time_spent_buffing: u64,
    pub item_ids: Vec<i32>,
    pub buff_ids: Vec<i32>,
    pub stolen_item_ids: Vec<i32>,
    pub missing_item_ids: Vec<i32>,
    pub item_descriptions: OrderedMap<i32, String>,
    pub item_names: OrderedMap<i32, String>,
    pub burned_components: OrderedMap<String, i32>,
    pub donations: OrderedMap<String, i32>,
    pub recipe: String,
    pub job_type: String,
}

impl PlayerData {
    /// `new PlayerData(owner)`.
    #[must_use]
    pub fn new(owner: &str) -> Self {
        Self {
            player_name: Some(owner.to_owned()),
            balance: 0,
            lowest_successful_tinker_chance: 100.0,
            lowest_successful_tinker_chance_description: String::new(),
            highest_failed_tinker_chance: 0.0,
            highest_failed_tinker_chance_description: String::new(),
            current_imbue_landed_streak: 0,
            highest_imbue_landed_streak: 0,
            current_imbue_failed_streak: 0,
            highest_imbue_failed_streak: 0,
            salvage_bags_used: OrderedMap::new(),
            items_blown_up_by_salvage_type: OrderedMap::new(),
            imbues_landed_by_salvage_type: OrderedMap::new(),
            imbues_failed_by_salvage_type: OrderedMap::new(),
            portals_summoned: OrderedMap::new(),
            commands_issued: OrderedMap::new(),
            total_buffs_cast: 0,
            total_buff_profiles_cast: 0,
            fizzles: 0,
            total_time_spent_buffing: 0,
            item_ids: Vec::new(),
            buff_ids: Vec::new(),
            stolen_item_ids: Vec::new(),
            missing_item_ids: Vec::new(),
            item_descriptions: OrderedMap::new(),
            item_names: OrderedMap::new(),
            burned_components: OrderedMap::new(),
            donations: OrderedMap::new(),
            recipe: String::new(),
            job_type: String::new(),
        }
    }

    /// `AddBurnedComponent`.
    pub fn add_burned_component(&mut self, component: &str, count: i32) {
        self.burned_components.inc(component.to_owned(), count);
    }

    /// `AddDonation`.
    pub fn add_donation(&mut self, item: &str, count: i32) {
        self.donations.inc(item.to_owned(), count);
    }

    /// `GetTotalCommandsIssued`.
    #[must_use]
    pub fn total_commands_issued(&self) -> i32 {
        self.commands_issued.total()
    }

    /// `GetTotalSalvageBagsUsed`.
    #[must_use]
    pub fn total_salvage_bags_used(&self) -> i32 {
        self.salvage_bags_used.total()
    }

    /// `GetFailedImbueCount`.
    #[must_use]
    pub fn failed_imbue_count(&self) -> i32 {
        self.imbues_failed_by_salvage_type.total()
    }

    /// `GetSucceededImbueCount`.
    #[must_use]
    pub fn succeeded_imbue_count(&self) -> i32 {
        self.imbues_landed_by_salvage_type.total()
    }

    /// `GetOverallImbuePercentage`: `Math.Round(landed / attempts, 4) * 100`
    /// (`NaN` with no attempts).
    #[must_use]
    pub fn overall_imbue_percentage(&self) -> f64 {
        imbue_percentage(self.succeeded_imbue_count(), self.failed_imbue_count())
    }

    /// `GetTotalImbueAttempts`.
    #[must_use]
    pub fn total_imbue_attempts(&self) -> i32 {
        self.failed_imbue_count()
            .wrapping_add(self.succeeded_imbue_count())
    }

    /// `GetTotalDonations`.
    #[must_use]
    pub fn total_donations(&self) -> i32 {
        self.donations.total()
    }

    /// `GetTotalBurnedComponents`.
    #[must_use]
    pub fn total_burned_components(&self) -> i32 {
        self.burned_components.total()
    }

    /// `GetTotalPortalsSummoned`.
    #[must_use]
    pub fn total_portals_summoned(&self) -> i32 {
        self.portals_summoned.total()
    }

    /// `JsonConvert.SerializeObject(playerData, Formatting.Indented)`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let doc = JsonValue::Object(vec![
            (
                "PlayerName".to_owned(),
                self.player_name
                    .as_ref()
                    .map_or(JsonValue::Null, |s| JsonValue::String(s.clone())),
            ),
            (
                "balance".to_owned(),
                JsonValue::Number(JsonNumber::I64(self.balance)),
            ),
            (
                "lowestSuccessfulTinkerChance".to_owned(),
                f64_value(self.lowest_successful_tinker_chance),
            ),
            (
                "lowestSuccessfulTinkerChanceDescription".to_owned(),
                JsonValue::String(self.lowest_successful_tinker_chance_description.clone()),
            ),
            (
                "highestFailedTinkerChance".to_owned(),
                f64_value(self.highest_failed_tinker_chance),
            ),
            (
                "highestFailedTinkerChanceDescription".to_owned(),
                JsonValue::String(self.highest_failed_tinker_chance_description.clone()),
            ),
            (
                "currentImbueLandedStreak".to_owned(),
                i32_value(self.current_imbue_landed_streak),
            ),
            (
                "highestImbueLandedStreak".to_owned(),
                i32_value(self.highest_imbue_landed_streak),
            ),
            (
                "currentImbueFailedStreak".to_owned(),
                i32_value(self.current_imbue_failed_streak),
            ),
            (
                "highestImbueFailedStreak".to_owned(),
                i32_value(self.highest_imbue_failed_streak),
            ),
            (
                "salvageBagsUsed".to_owned(),
                counts_value(&self.salvage_bags_used),
            ),
            (
                "itemsBlownUpBySalvageType".to_owned(),
                counts_value(&self.items_blown_up_by_salvage_type),
            ),
            (
                "imbuesLandedBySalvageType".to_owned(),
                counts_value(&self.imbues_landed_by_salvage_type),
            ),
            (
                "imbuesFailedBySalvageType".to_owned(),
                counts_value(&self.imbues_failed_by_salvage_type),
            ),
            (
                "portalsSummoned".to_owned(),
                counts_value(&self.portals_summoned),
            ),
            (
                "commandsIssued".to_owned(),
                counts_value(&self.commands_issued),
            ),
            (
                "totalBuffsCast".to_owned(),
                i32_value(self.total_buffs_cast),
            ),
            (
                "totalBuffProfilesCast".to_owned(),
                i32_value(self.total_buff_profiles_cast),
            ),
            ("fizzles".to_owned(), i32_value(self.fizzles)),
            (
                "totalTimeSpentBuffing".to_owned(),
                JsonValue::Number(JsonNumber::U64(self.total_time_spent_buffing)),
            ),
            ("itemIds".to_owned(), ids_value(&self.item_ids)),
            ("buffIds".to_owned(), ids_value(&self.buff_ids)),
            ("stolenItemIds".to_owned(), ids_value(&self.stolen_item_ids)),
            (
                "missingItemIds".to_owned(),
                ids_value(&self.missing_item_ids),
            ),
            (
                "itemDescriptions".to_owned(),
                names_value(&self.item_descriptions),
            ),
            ("itemNames".to_owned(), names_value(&self.item_names)),
            (
                "burnedComponents".to_owned(),
                counts_value(&self.burned_components),
            ),
            ("donations".to_owned(), counts_value(&self.donations)),
            ("recipe".to_owned(), JsonValue::String(self.recipe.clone())),
            (
                "jobType".to_owned(),
                JsonValue::String(self.job_type.clone()),
            ),
        ]);
        newtonsoft::to_string(&doc, &JSON_OPTIONS)
    }

    /// [`Self::read_json`] for a document that holds an object.
    ///
    /// # Errors
    /// As [`Self::read_json`], and a document with no object (`null`,
    /// empty).
    pub fn from_json(text: &str) -> Result<Self, String> {
        Self::read_json(text)?.ok_or_else(|| "The document holds no PlayerData (null).".to_owned())
    }

    /// `JsonConvert.DeserializeObject<PlayerData>(json)` with Newtonsoft's
    /// leniency ([`lenient_json`]): members bound by name (exactly, then
    /// ignoring case), missing ones keep their defaults, unknown ones are
    /// ignored; none for a document that is `null` or empty.
    ///
    /// # Errors
    /// Not JSON, not an object, or a member of the wrong type (Newtonsoft
    /// threw; the caller deletes the file).
    pub fn read_json(text: &str) -> Result<Option<Self>, String> {
        let doc = lenient_json::parse(text)?;
        let members = match doc {
            JsonValue::Object(members) => members,
            JsonValue::Null => return Ok(None),
            _ => return Err("Unexpected JSON token when reading PlayerData.".to_owned()),
        };
        // The constructor's `owner` is not in the document: PlayerName null
        // until the member sets it.
        let mut d = Self::new("");
        d.player_name = None;
        for (name, value) in &members {
            let Some(field) = lenient_json::member_name(name, FIELDS) else {
                continue;
            };
            match field {
                "PlayerName" => d.player_name = read_string_opt(value)?,
                "balance" => d.balance = read_i64(value)?,
                "lowestSuccessfulTinkerChance" => {
                    d.lowest_successful_tinker_chance = read_f64(value)?
                }
                "lowestSuccessfulTinkerChanceDescription" => {
                    d.lowest_successful_tinker_chance_description = read_string(value)?;
                }
                "highestFailedTinkerChance" => d.highest_failed_tinker_chance = read_f64(value)?,
                "highestFailedTinkerChanceDescription" => {
                    d.highest_failed_tinker_chance_description = read_string(value)?;
                }
                "currentImbueLandedStreak" => d.current_imbue_landed_streak = read_i32(value)?,
                "highestImbueLandedStreak" => d.highest_imbue_landed_streak = read_i32(value)?,
                "currentImbueFailedStreak" => d.current_imbue_failed_streak = read_i32(value)?,
                "highestImbueFailedStreak" => d.highest_imbue_failed_streak = read_i32(value)?,
                "salvageBagsUsed" => read_counts(value, &mut d.salvage_bags_used)?,
                "itemsBlownUpBySalvageType" => {
                    read_counts(value, &mut d.items_blown_up_by_salvage_type)?
                }
                "imbuesLandedBySalvageType" => {
                    read_counts(value, &mut d.imbues_landed_by_salvage_type)?
                }
                "imbuesFailedBySalvageType" => {
                    read_counts(value, &mut d.imbues_failed_by_salvage_type)?
                }
                "portalsSummoned" => read_counts(value, &mut d.portals_summoned)?,
                "commandsIssued" => read_counts(value, &mut d.commands_issued)?,
                "totalBuffsCast" => d.total_buffs_cast = read_i32(value)?,
                "totalBuffProfilesCast" => d.total_buff_profiles_cast = read_i32(value)?,
                "fizzles" => d.fizzles = read_i32(value)?,
                "totalTimeSpentBuffing" => d.total_time_spent_buffing = read_u64(value)?,
                "itemIds" => read_ids(value, &mut d.item_ids)?,
                "buffIds" => read_ids(value, &mut d.buff_ids)?,
                "stolenItemIds" => read_ids(value, &mut d.stolen_item_ids)?,
                "missingItemIds" => read_ids(value, &mut d.missing_item_ids)?,
                "itemDescriptions" => read_names(value, &mut d.item_descriptions)?,
                "itemNames" => read_names(value, &mut d.item_names)?,
                "burnedComponents" => read_counts(value, &mut d.burned_components)?,
                "donations" => read_counts(value, &mut d.donations)?,
                "recipe" => d.recipe = read_string(value)?,
                "jobType" => d.job_type = read_string(value)?,
                _ => {}
            }
        }
        Ok(Some(d))
    }
}

/// `PlayerData`'s fields, as its JSON contract names them.
const FIELDS: &[&str] = &[
    "PlayerName",
    "balance",
    "lowestSuccessfulTinkerChance",
    "lowestSuccessfulTinkerChanceDescription",
    "highestFailedTinkerChance",
    "highestFailedTinkerChanceDescription",
    "currentImbueLandedStreak",
    "highestImbueLandedStreak",
    "currentImbueFailedStreak",
    "highestImbueFailedStreak",
    "salvageBagsUsed",
    "itemsBlownUpBySalvageType",
    "imbuesLandedBySalvageType",
    "imbuesFailedBySalvageType",
    "portalsSummoned",
    "commandsIssued",
    "totalBuffsCast",
    "totalBuffProfilesCast",
    "fizzles",
    "totalTimeSpentBuffing",
    "itemIds",
    "buffIds",
    "stolenItemIds",
    "missingItemIds",
    "itemDescriptions",
    "itemNames",
    "burnedComponents",
    "donations",
    "recipe",
    "jobType",
];

/// `Math.Round((double)landed / (landed + failed), 4) * 100`.
#[must_use]
pub fn imbue_percentage(landed: i32, failed: i32) -> f64 {
    let total = f64::from(failed.wrapping_add(landed));
    round_digits(f64::from(landed) / total, 4) * 100.0
}

// ---- JSON helpers shared with the global stats. ----

pub(crate) fn f64_value(v: f64) -> JsonValue {
    JsonValue::Number(JsonNumber::F64(v))
}

pub(crate) fn i32_value(v: i32) -> JsonValue {
    JsonValue::Number(JsonNumber::I64(i64::from(v)))
}

pub(crate) fn u64_value(v: u64) -> JsonValue {
    JsonValue::Number(JsonNumber::U64(v))
}

pub(crate) fn counts_value(map: &OrderedMap<String, i32>) -> JsonValue {
    JsonValue::Object(
        map.iter()
            .map(|(k, v)| (k.clone(), i32_value(*v)))
            .collect(),
    )
}

fn ids_value(ids: &[i32]) -> JsonValue {
    JsonValue::Array(ids.iter().map(|v| i32_value(*v)).collect())
}

fn names_value(map: &OrderedMap<i32, String>) -> JsonValue {
    JsonValue::Object(
        map.iter()
            .map(|(k, v)| (k.to_string(), JsonValue::String(v.clone())))
            .collect(),
    )
}

fn conversion(e: &json::JsonConversionError) -> String {
    e.to_string()
}

pub(crate) fn read_i32(v: &JsonValue) -> Result<i32, String> {
    v.newtonsoft_i32()
        .map_err(|e| conversion(&e))?
        .ok_or_else(|| "Error converting value {null} to type 'System.Int32'.".to_owned())
}

pub(crate) fn read_f64(v: &JsonValue) -> Result<f64, String> {
    v.newtonsoft_f64()
        .map_err(|e| conversion(&e))?
        .ok_or_else(|| "Error converting value {null} to type 'System.Double'.".to_owned())
}

pub(crate) fn read_i64(v: &JsonValue) -> Result<i64, String> {
    match v {
        JsonValue::Number(JsonNumber::Text(t)) if !t.contains(['.', 'e', 'E']) => t
            .parse()
            .map_err(|_| format!("Value was either too large or too small for an Int64: {t}.")),
        _ => {
            let f = read_f64(v)?;
            if !f.is_finite() {
                return Err(format!(
                    "Value was either too large or too small for an Int64: {f}."
                ));
            }
            #[allow(clippy::cast_possible_truncation)]
            Ok(f.round() as i64)
        }
    }
}

pub(crate) fn read_u64(v: &JsonValue) -> Result<u64, String> {
    match v {
        JsonValue::Number(JsonNumber::Text(t)) if !t.contains(['.', 'e', 'E']) => t
            .parse()
            .map_err(|_| format!("Value was either too large or too small for a UInt64: {t}.")),
        _ => {
            let f = read_f64(v)?;
            if !f.is_finite() {
                return Err(format!(
                    "Value was either too large or too small for a UInt64: {f}."
                ));
            }
            if f < 0.0 {
                return Err("Value was either too large or too small for a UInt64.".to_owned());
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            Ok(f.round() as u64)
        }
    }
}

pub(crate) fn read_string(v: &JsonValue) -> Result<String, String> {
    Ok(read_string_opt(v)?.unwrap_or_default())
}

fn read_string_opt(v: &JsonValue) -> Result<Option<String>, String> {
    v.newtonsoft_string().map_err(|e| conversion(&e))
}

pub(crate) fn read_counts(v: &JsonValue, into: &mut OrderedMap<String, i32>) -> Result<(), String> {
    match v {
        JsonValue::Null => Ok(()),
        JsonValue::Object(members) => {
            for (k, value) in members {
                into.insert(k.clone(), read_i32(value)?);
            }
            Ok(())
        }
        _ => Err("Cannot deserialize the current JSON value into a Dictionary.".to_owned()),
    }
}

fn read_ids(v: &JsonValue, into: &mut Vec<i32>) -> Result<(), String> {
    match v {
        JsonValue::Null => Ok(()),
        JsonValue::Array(items) => {
            for item in items {
                into.push(read_i32(item)?);
            }
            Ok(())
        }
        _ => Err("Cannot deserialize the current JSON value into a List.".to_owned()),
    }
}

fn read_names(v: &JsonValue, into: &mut OrderedMap<i32, String>) -> Result<(), String> {
    match v {
        JsonValue::Null => Ok(()),
        JsonValue::Object(members) => {
            for (k, value) in members {
                let key = openac_plugin_compat::number::parse_i32(
                    k,
                    openac_plugin_compat::number::NumberStyles::INTEGER,
                )
                .ok_or_else(|| {
                    format!("Could not convert string '{k}' to dictionary key type 'System.Int32'.")
                })?;
                into.insert(key, read_string(value)?);
            }
            Ok(())
        }
        _ => Err("Cannot deserialize the current JSON value into a Dictionary.".to_owned()),
    }
}

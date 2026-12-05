//! The TreeStats profile (`BuffProfile.cs:48-242`,
//! `Buffs/TreeStatsCharacter.cs`, §4.1.5): the `buff` command reads the
//! customer's character page from treestats.net and buffs their trained
//! skills plus a fixed list.
//!
//! The original fetched on a thread-pool thread with a 5 s timeout and
//! treated any failure as an empty page. Here the request goes through the
//! host (`network` permission, `treestats.net` in the manifest); the reply
//! arrives as [`BotEvent::HttpCompleted`]; no reply within 5 s, a refused
//! request, a transport error or an HTTP error status count as the empty
//! page.

use std::fmt::Write as _;

use openac_plugin_compat::json::{self, JsonValue};
use openac_plugin_compat::text;

use crate::bot::Ctx;
use crate::buffs::BuffProfile;
use crate::game::BotEvent;
use crate::spells::{Family, family};

/// The original's request timeout, milliseconds.
pub const TIMEOUT_MS: i64 = 5000;

/// Milliseconds from 1601-01-01 to the Unix epoch.
const FILETIME_EPOCH_OFFSET_MS: i64 = 11_644_473_600_000;

/// The page's address: `http://treestats.net/{server}/{name}.json?t={UtcNow.ToFileTimeUtc()}&client=DoThingsBot`
/// as .NET's `Uri` (in `WebRequest.Create`) sent it: the original
/// formatted the server and name in unencoded, and `Uri` escaped them.
#[must_use]
pub fn url(server: &str, name: &str, now_ms: i64) -> String {
    let file_time = (now_ms + FILETIME_EPOCH_OFFSET_MS).saturating_mul(10_000);
    let raw = format!("http://treestats.net/{server}/{name}.json?t={file_time}&client=DoThingsBot");
    dotnet_uri_escape(&raw)
}

/// .NET's `Uri` escaping of an `http://` address (its pre-4.5 rules, which
/// a plugin in the game's process ran under): everything after the host
/// up to a `#` is kept where it is an ASCII letter or digit, one of
/// `-_.!~*'()` or `;/?:@&=+$,#`, or a `%` starting a valid escape; a `\`
/// in the path becomes `/`; anything else is escaped as its UTF-8 bytes
/// (`%20` for a space, upper-case hex). The fragment is not sent.
fn dotnet_uri_escape(raw: &str) -> String {
    const KEPT: &str = "-_.!~*'();/?:@&=+$,";
    let Some(after_scheme) = raw.strip_prefix("http://") else {
        return raw.to_owned();
    };
    let host_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let (host, rest) = after_scheme.split_at(host_end);
    let rest = rest.split('#').next().unwrap_or("");
    let mut out = format!("http://{host}");
    let bytes = rest.as_bytes();
    let mut in_query = false;
    let mut buf = [0u8; 4];
    for (i, c) in rest.char_indices() {
        let valid_escape = c == '%'
            && bytes.len() > i + 2
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit();
        if c == '?' {
            in_query = true;
        }
        if c == '\\' && !in_query {
            out.push('/');
        } else if c.is_ascii_alphanumeric() || KEPT.contains(c) || valid_escape {
            out.push(c);
        } else {
            for b in c.encode_utf8(&mut buf).bytes() {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// One skill's string fields (`name`, `training`, …), in page order.
pub type SkillFields = Vec<(String, Option<String>)>;

/// `TreeStatsCharacter` as Newtonsoft.Json filled it from the page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TreeStatsCharacter {
    /// `updated_at`: `Some("unkown")` (sic) when the page has none, `None`
    /// when it is `null`.
    pub updated_at: Option<String>,
    /// `skills`: each skill's string fields, in page order; `None` for a
    /// skill whose value is `null`, a field `None` for a `null` value.
    /// `None` as a whole when the page's `skills` is `null`.
    pub skills: Option<Vec<(String, Option<SkillFields>)>>,
}

/// Newtonsoft's member binding: the exact name, then ignoring case.
fn member<'a>(value: &'a JsonValue, name: &str) -> Option<&'a JsonValue> {
    value.get(name).or_else(|| value.get_ignore_case(name))
}

/// `dict[key] = value` over an ordered list.
fn set<V>(list: &mut Vec<(String, V)>, key: &str, value: V) {
    if let Some(slot) = list.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        list.push((key.to_owned(), value));
    }
}

/// `JsonConvert.DeserializeObject<TreeStatsCharacter>(json)`.
///
/// # Errors
/// What Newtonsoft threw on: not JSON, not an object (a `null` document
/// included, where the original then dereferenced null), a skill or field
/// of the wrong shape.
pub fn parse(json_text: &str) -> Result<TreeStatsCharacter, String> {
    let value = json::parse(json_text).map_err(|e| e.to_string())?;
    if !matches!(value, JsonValue::Object(_)) {
        return Err("The page is not a JSON object.".to_owned());
    }
    let mut character = TreeStatsCharacter {
        updated_at: Some("unkown".to_owned()),
        skills: Some(Vec::new()),
    };
    if let Some(updated) = member(&value, "updated_at") {
        character.updated_at = updated.newtonsoft_string().map_err(|e| e.to_string())?;
    }
    if let Some(skills) = member(&value, "skills") {
        character.skills = match skills {
            JsonValue::Null => None,
            JsonValue::Object(members) => {
                let mut out = Vec::new();
                for (name, skill) in members {
                    let fields = match skill {
                        JsonValue::Null => None,
                        JsonValue::Object(fields) => {
                            let mut map = Vec::new();
                            for (key, field) in fields {
                                let text = field.newtonsoft_string().map_err(|e| e.to_string())?;
                                set(&mut map, key, text);
                            }
                            Some(map)
                        }
                        _ => return Err(format!("The skill '{name}' is not an object.")),
                    };
                    set(&mut out, name, fields);
                }
                Some(out)
            }
            _ => return Err("'skills' is not an object.".to_owned()),
        };
    }
    Ok(character)
}

/// `AddBuffForSkill`: a TreeStats skill name's family.
#[must_use]
pub fn family_for_skill(skill: &str) -> Option<Family> {
    Some(match skill {
        "item_tinkering" => family::ITEM_TINKERING_EXPERTISE,
        "deception" => family::DECEPTION_MASTERY,
        "healing" => family::HEALING_MASTERY,
        "lockpick" => family::LOCKPICK_MASTERY,
        "weapon_tinkering" => family::WEAPON_TINKERING_EXPERTISE,
        "armor_tinkering" => family::ARMOR_TINKERING_EXPERTISE,
        "magic_item_tinkering" => family::MAGIC_ITEM_TINKERING_EXPERTISE,
        "creature_enchantment" => family::CREATURE_ENCHANTMENT_MASTERY,
        "item_enchantment" => family::ITEM_ENCHANTMENT_MASTERY,
        "life_magic" => family::LIFE_MAGIC_MASTERY,
        "war_magic" => family::WAR_MAGIC_MASTERY,
        "fletching" => family::FLETCHING_MASTERY,
        "alchemy" => family::ALCHEMY_MASTERY,
        "cooking" => family::COOKING_MASTERY,
        "two_handed_combat" => family::TWO_HANDED_COMBAT_MASTERY,
        "void_magic" => family::VOID_MAGIC_MASTERY,
        "heavy_weapons" => family::HEAVY_WEAPON_MASTERY,
        "light_weapons" => family::LIGHT_WEAPON_MASTERY,
        "finesse_weapons" => family::FINESSE_WEAPON_MASTERY,
        "missile_weapons" => family::MISSILE_WEAPON_MASTERY,
        "shield" => family::SHIELD_MASTERY,
        "dual_wield" => family::DUAL_WIELD_MASTERY,
        "recklessness" => family::RECKLESSNESS_MASTERY,
        "sneak_attack" => family::SNEAK_ATTACK_MASTERY,
        "dirty_fighting" => family::DIRTY_FIGHTING_MASTERY,
        "summoning" => family::SUMMONING_MASTERY,
        _ => return None,
    })
}

/// The families every valid TreeStats profile gets after the skills'.
pub const FIXED_FAMILIES: [Family; 27] = [
    family::AURA_OF_DEFENDER,
    family::AURA_OF_HERMETIC_LINK,
    family::STRENGTH,
    family::ENDURANCE,
    family::QUICKNESS,
    family::COORDINATION,
    family::FOCUS,
    family::WILLPOWER,
    family::IMPREGNABILITY,
    family::INVULNERABILITY,
    family::MAGIC_RESISTANCE,
    family::ARCANE_ENLIGHTENMENT,
    family::LEADERSHIP_MASTERY,
    family::FEALTY,
    family::SPRINT,
    family::REGENERATION,
    family::REJUVENATION,
    family::MANA_RENEWAL,
    family::ACID_PROTECTION,
    family::BLUDGEONING_PROTECTION,
    family::COLD_PROTECTION,
    family::LIGHTNING_PROTECTION,
    family::FIRE_PROTECTION,
    family::PIERCING_PROTECTION,
    family::BLADE_PROTECTION,
    family::ARMOR,
    family::ARCANUM_SALVAGING,
];

/// The seven banes, added for a shield user.
pub const BANES: [Family; 7] = [
    family::ACID_BANE,
    family::BLUDGEON_BANE,
    family::FROST_BANE,
    family::LIGHTNING_BANE,
    family::FLAME_BANE,
    family::PIERCING_BANE,
    family::BLADE_BANE,
];

/// The profile built from a page, and the page as read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TreeStatsProfile {
    /// The profile (named after the character, generated).
    pub profile: BuffProfile,
    /// The page as read (`treeStatsProfile`), when it was JSON of the
    /// right shape; kept even when a skill then lacked a field.
    pub character: Option<TreeStatsCharacter>,
}

/// `OnTreeStatsProfileComplete`: the profile from the page's body (empty
/// for a failed fetch).
#[must_use]
pub fn profile_from_body(character_name: &str, body: &str) -> TreeStatsProfile {
    let mut profile = BuffProfile {
        name: character_name.to_owned(),
        is_auto_generated: true,
        ..BuffProfile::default()
    };
    let mut read = None;
    if !body.is_empty()
        && let Ok(character) = parse(body)
    {
        read = Some(character.clone());
        // A missing field threw KeyNotFoundException (a null skill a null
        // reference): caught, the profile stays invalid.
        let mut ok = true;
        if let Some(skills) = &character.skills {
            for (_, fields) in skills {
                let Some(fields) = fields else {
                    ok = false;
                    break;
                };
                let field = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
                let Some(training) = field("training") else {
                    ok = false;
                    break;
                };
                let training = training.as_deref();
                if training != Some("Unusable") && training != Some("Untrained") {
                    let Some(name) = field("name") else {
                        ok = false;
                        break;
                    };
                    if let Some(f) = name.as_deref().and_then(family_for_skill) {
                        profile.family_ids.push(f);
                    }
                }
            }
        } else {
            ok = false;
        }
        profile.is_valid = ok;
    }
    if profile.is_valid {
        profile.family_ids.extend(FIXED_FAMILIES);
        let has = |f: Family| profile.family_ids.contains(&f);
        if has(family::HEAVY_WEAPON_MASTERY)
            || has(family::LIGHT_WEAPON_MASTERY)
            || has(family::TWO_HANDED_COMBAT_MASTERY)
            || has(family::FINESSE_WEAPON_MASTERY)
            || has(family::MISSILE_WEAPON_MASTERY)
        {
            profile.family_ids.extend([
                family::AURA_OF_HEART_SEEKER,
                family::AURA_OF_BLOOD_DRINKER,
                family::AURA_OF_SWIFT_KILLER,
            ]);
        }
        if profile.family_ids.contains(&family::WAR_MAGIC_MASTERY) {
            profile.family_ids.push(family::AURA_OF_SPIRIT_DRINKER);
        }
        if profile.family_ids.contains(&family::SHIELD_MASTERY) {
            profile.family_ids.extend(BANES);
        }
    }
    profile.is_loading = false;
    TreeStatsProfile {
        profile,
        character: read,
    }
}

/// A TreeStats fetch in flight (`new BuffProfile(name, true)`).
#[derive(Debug, Clone, PartialEq)]
pub struct TreeStatsFetch {
    character_name: String,
    handle: Option<u32>,
    started_ms: i64,
    result: Option<TreeStatsProfile>,
}

impl TreeStatsFetch {
    /// Starts the GET for `character_name` on the bot's server.
    pub fn start(cx: &mut Ctx<'_>, character_name: &str) -> Self {
        let address = url(&cx.bot.me.server, character_name, cx.now);
        let mut fetch = Self {
            character_name: character_name.to_owned(),
            handle: None,
            started_ms: cx.now,
            result: None,
        };
        match cx.game.http_get(&address) {
            Ok(handle) => fetch.handle = Some(handle),
            Err(_) => fetch.finish(""),
        }
        fetch
    }

    fn finish(&mut self, body: &str) {
        self.handle = None;
        self.result = Some(profile_from_body(&self.character_name, body));
    }

    /// Hears the reply.
    pub fn on_event(&mut self, event: &BotEvent) {
        if let BotEvent::HttpCompleted {
            handle,
            status,
            body,
            error,
        } = event
            && self.handle == Some(*handle)
        {
            let ok = error.is_none() && (200..400).contains(status);
            let text = if ok {
                text::read_all_text(body)
            } else {
                String::new()
            };
            self.finish(&text);
        }
    }

    /// Gives up on a reply older than [`TIMEOUT_MS`].
    pub fn poll(&mut self, now: i64) {
        if self.result.is_none() && now - self.started_ms > TIMEOUT_MS {
            self.finish("");
        }
    }

    /// `IsLoaded`.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.result.is_some()
    }

    /// The result, once loaded.
    #[must_use]
    pub fn result(&self) -> Option<&TreeStatsProfile> {
        self.result.as_ref()
    }
}

//! Where DoThingsBot's files live, and how they are read and written.
//!
//! DoThingsBot kept its data under `Documents\Decal Plugins\DoThingsBot\`
//! and its resources in `<install>\Resources\`. The port maps both onto
//! the plugin's data root, key for key:
//!
//! | DoThingsBot | key in the data root |
//! |---|---|
//! | `<Server>\<Character>\config.xml` | `<Server>/<Character>/config.xml` |
//! | `…\queue.xml`, `stats.json`, `gifts.txt`, `messages.txt`, `exceptions.txt` | same names |
//! | `…\logs\debug.<yyyy-MM-dd>.txt` | `…/logs/debug.<yyyy-MM-dd>.txt` |
//! | `…\users\<Name>.json`, `…\users\resumable\<Name>.json` | same |
//! | `<install>\Resources\…` | `Resources/…`, layered over the shipped copy |
//!
//! A resource is read from the data root first, then from the files the
//! plugin shipped with; the profile editor writes to the data root; a
//! listing is the union. Saves of `config.xml`, `stats.json` and the player
//! files go through `<file>.new` as the original's did.

use openac_plugin_compat::text;

use crate::game::{Game, Root};

/// The folder of the plugin's resources, in both roots.
pub const RESOURCES: &str = "Resources/";

/// The character folder and the files in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    character: String,
}

impl Paths {
    /// The folder `<Server>/<Character>/` (the character name verbatim:
    /// spaces, apostrophes and a leading `+` kept).
    #[must_use]
    pub fn new(server: &str, character: &str) -> Self {
        Self {
            character: format!("{server}/{character}/"),
        }
    }

    /// `<Server>/<Character>/`.
    #[must_use]
    pub fn character(&self) -> &str {
        &self.character
    }

    /// `config.xml`.
    #[must_use]
    pub fn config(&self) -> String {
        format!("{}config.xml", self.character)
    }

    /// `queue.xml`.
    #[must_use]
    pub fn queue(&self) -> String {
        format!("{}queue.xml", self.character)
    }

    /// `stats.json`.
    #[must_use]
    pub fn stats(&self) -> String {
        format!("{}stats.json", self.character)
    }

    /// `gifts.txt`.
    #[must_use]
    pub fn gifts(&self) -> String {
        format!("{}gifts.txt", self.character)
    }

    /// `messages.txt`.
    #[must_use]
    pub fn messages(&self) -> String {
        format!("{}messages.txt", self.character)
    }

    /// `exceptions.txt`.
    #[must_use]
    pub fn exceptions(&self) -> String {
        format!("{}exceptions.txt", self.character)
    }

    /// `logs/`.
    #[must_use]
    pub fn logs(&self) -> String {
        format!("{}logs/", self.character)
    }

    /// `logs/debug.<day>.txt`.
    #[must_use]
    pub fn debug_log(&self, day: &str) -> String {
        format!("{}logs/debug.{day}.txt", self.character)
    }

    /// `users/`.
    #[must_use]
    pub fn users(&self) -> String {
        format!("{}users/", self.character)
    }

    /// `users/resumable/`.
    #[must_use]
    pub fn resumable(&self) -> String {
        format!("{}users/resumable/", self.character)
    }

    /// `users/<name>.json`.
    #[must_use]
    pub fn user(&self, name: &str) -> String {
        format!("{}users/{name}.json", self.character)
    }

    /// `users/resumable/<name>.json`.
    #[must_use]
    pub fn resumable_user(&self, name: &str) -> String {
        format!("{}users/resumable/{name}.json", self.character)
    }
}

/// The bytes under a key, none when absent or unreadable.
pub fn read_bytes(game: &mut dyn Game, root: Root, key: &str) -> Option<Vec<u8>> {
    game.storage_read(root, key).ok().flatten()
}

/// A file as .NET's `File.ReadAllText` reads it (a byte order mark chooses
/// the encoding), none when absent.
///
/// # Errors
/// The host's read failed.
pub fn read_text(game: &mut dyn Game, root: Root, key: &str) -> Result<Option<String>, String> {
    Ok(game
        .storage_read(root, key)?
        .map(|bytes| text::read_all_text(&bytes)))
}

/// Whether a data-root key holds a file (`File.Exists`).
pub fn exists(game: &mut dyn Game, key: &str) -> bool {
    matches!(game.storage_read(Root::Data, key), Ok(Some(_)))
}

/// The save dance of `config.xml`, `stats.json` and the player files:
/// write `<key>.new`, copy it over `<key>`, delete `<key>.new`.
///
/// # Errors
/// The first host error.
pub fn save_via_new(game: &mut dyn Game, key: &str, bytes: &[u8]) -> Result<(), String> {
    let new = format!("{key}.new");
    game.storage_write(&new, bytes)?;
    game.storage_write(key, bytes)?;
    game.storage_delete(&new)?;
    Ok(())
}

/// The files directly in a data-root folder whose names end with
/// `extension` (ignoring case), as `Directory.GetFiles(dir, "*.ext")`
/// with `TopDirectoryOnly`: their names (not keys).
pub fn files_in(game: &mut dyn Game, folder: &str, extension: &str) -> Vec<String> {
    let Ok(keys) = game.storage_list(Root::Data, folder) else {
        return Vec::new();
    };
    keys.into_iter()
        .filter_map(|k| k.strip_prefix(folder).map(str::to_owned))
        .filter(|name| !name.contains('/'))
        .filter(|name| name.to_lowercase().ends_with(&extension.to_lowercase()))
        .collect()
}

/// A resource: the data root's `Resources/<path>` first, then the shipped
/// one. None when neither has it.
pub fn read_resource(game: &mut dyn Game, path: &str) -> Option<Vec<u8>> {
    let key = format!("{RESOURCES}{path}");
    read_bytes(game, Root::Data, &key).or_else(|| read_bytes(game, Root::Shipped, &key))
}

/// A resource as text (see [`read_resource`]).
pub fn read_resource_text(game: &mut dyn Game, path: &str) -> Option<String> {
    read_resource(game, path).map(|bytes| text::read_all_text(&bytes))
}

/// Writes a resource to the data root (the profile editor).
///
/// # Errors
/// The host's write failed.
pub fn write_resource(game: &mut dyn Game, path: &str, bytes: &[u8]) -> Result<(), String> {
    game.storage_write(&format!("{RESOURCES}{path}"), bytes)
}

/// The files directly in a resource folder (`BuffProfiles/`), the union of
/// both roots, names only, in the order the original's directory listing
/// would most likely give (sorted ignoring case), each once.
pub fn list_resources(game: &mut dyn Game, folder: &str) -> Vec<String> {
    let prefix = format!("{RESOURCES}{folder}");
    let mut names: Vec<String> = Vec::new();
    for root in [Root::Data, Root::Shipped] {
        let Ok(keys) = game.storage_list(root, &prefix) else {
            continue;
        };
        for key in keys {
            let Some(name) = key.strip_prefix(&prefix) else {
                continue;
            };
            if name.contains('/') {
                continue;
            }
            if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                names.push(name.to_owned());
            }
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// `Util.CreateDataDirectories` (§6.4): the character folder, `logs`,
/// `users`, `users/resumable`, and `Resources/BuffProfiles` and
/// `Resources/BotProfiles` in the data root.
///
/// # Errors
/// The first host error.
pub fn create_data_directories(game: &mut dyn Game, paths: &Paths) -> Result<(), String> {
    game.storage_ensure_folder(paths.character())?;
    game.storage_ensure_folder(&paths.logs())?;
    game.storage_ensure_folder(&paths.users())?;
    game.storage_ensure_folder(&paths.resumable())?;
    game.storage_ensure_folder(RESOURCES)?;
    game.storage_ensure_folder(&format!("{RESOURCES}BuffProfiles/"))?;
    game.storage_ensure_folder(&format!("{RESOURCES}BotProfiles/"))?;
    Ok(())
}

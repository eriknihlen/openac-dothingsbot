//! MagTools' `SettingsFile` (`Mag.Shared.Settings`), as DoThingsBot ships
//! it, ported: an XML document of settings addressed by paths
//! (`Config/Bot/Enabled`), each created with a `<!-- description -->`
//! comment when missing, values converted as .NET's `TypeConverter`s do.
//!
//! The quirks are kept, because the files must come out the same:
//!
//! - every write first reloads the file from disk, dropping inserts not
//!   yet saved (so an existing file missing several settings gains only the
//!   last one per login);
//! - a list setting is a container element whose children (any nodes,
//!   comments included) are the entries;
//! - `InnerText = ""` leaves an empty text node, which writes the element as
//!   `<X>` + line break + indent + `</X>`.
//!
//! Ported from MagTools (LGPL-2.1, Mag-nus), relicensed under the GPL-3.0
//! as its section 3 allows; see `NOTICE.md`.

use openac_plugin_compat::number::{NumberStyles, parse_f64, parse_i32};

use crate::game::{Game, Root};
use crate::storage;
use crate::util::{self, Log};
use crate::xml::{Document, Element, Node, node_inner_text};

/// The settings document and where it lives.
#[derive(Debug, Default)]
pub struct SettingsFile {
    doc: Document,
    key: String,
    root: String,
    /// The file writes decimals with a comma (it was written under a
    /// culture whose decimal separator is a comma).
    pub decimal_comma: bool,
}

impl SettingsFile {
    /// `SettingsFile.Init(path, rootNode)`: a fresh document, loaded from
    /// `key` when the file exists.
    pub fn init(game: &mut dyn Game, log: &mut Log, key: &str, root: &str) -> Self {
        let mut file = Self {
            doc: Document::default(),
            key: key.to_owned(),
            root: root.to_owned(),
            decimal_comma: false,
        };
        file.reload(game, log);
        util::set_decimal_comma(file.decimal_comma);
        file
    }

    /// The document as it is in memory.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    fn empty_root(&self) -> Document {
        let mut root = Element::new(&self.root);
        root.is_empty = false;
        Document {
            children: vec![Node::Element(root)],
        }
    }

    /// `ReloadXmlDocument`: the file when it exists; else keep a document
    /// that has text; else an empty root.
    pub fn reload(&mut self, game: &mut dyn Game, log: &mut Log) {
        match storage::read_text(game, Root::Data, &self.key) {
            Ok(Some(text)) => match Document::parse(&text) {
                Ok(doc) => {
                    self.doc = doc;
                    self.detect_decimal_separator();
                }
                Err(e) => {
                    log.exception(game, &e, "System.Xml", "XmlDocument.Load");
                    self.doc = self.empty_root();
                }
            },
            Ok(None) => {
                if !self.doc.inner_text().is_empty() {
                    return;
                }
                self.doc = self.empty_root();
            }
            Err(e) => {
                log.exception(game, &e, "mscorlib", "XmlDocument.Load");
                self.doc = self.empty_root();
            }
        }
    }

    /// The machine culture's decimal separator, as the file shows it: the
    /// first setting whose value is a decimal number (`1.4`, `-0,25`,
    /// `1,5E-05`) decides; with none, the separator stays as it was (`.`
    /// for a new file). It is the culture's for the whole bot
    /// ([`util::set_decimal_comma`]).
    fn detect_decimal_separator(&mut self) {
        fn first(nodes: &[Node]) -> Option<bool> {
            for node in nodes {
                let Node::Element(e) = node else {
                    continue;
                };
                if e.children.iter().any(|c| matches!(c, Node::Element(_))) {
                    if let Some(comma) = first(&e.children) {
                        return Some(comma);
                    }
                } else if let Some(comma) = decimal_separator_of(e.inner_text().trim()) {
                    return Some(comma);
                }
            }
            None
        }
        if let Some(comma) = first(&self.doc.children) {
            self.decimal_comma = comma;
        }
        util::set_decimal_comma(self.decimal_comma);
    }

    /// `SaveXmlDocument`: written through `config.xml.new`.
    pub fn save(&mut self, game: &mut dyn Game, log: &mut Log) {
        let bytes = self.doc.save_bytes();
        match storage::save_via_new(game, &self.key, &bytes) {
            Ok(()) => log.debug(game, "Saved config.xml"),
            Err(e) => log.error(game, "SettingsFile.SaveXmlDocument", &e),
        }
    }

    // ---- XPath, as SelectSingleNode reads `Root/A/B`. ----

    /// The first element at `path` (`/`-separated, starting with the root's
    /// name) in document order: indices from the document down.
    fn select(&self, path: &str) -> Option<Vec<usize>> {
        let parts: Vec<&str> = path.split('/').collect();
        let (first, rest) = parts.split_first()?;
        for (i, node) in self.doc.children.iter().enumerate() {
            if let Node::Element(e) = node
                && e.name == *first
                && let Some(mut found) = find_path(e, rest)
            {
                found.insert(0, i);
                return Some(found);
            }
        }
        None
    }

    fn element(&self, at: &[usize]) -> Option<&Element> {
        let (first, rest) = at.split_first()?;
        let Node::Element(e) = self.doc.children.get(*first)? else {
            return None;
        };
        let mut e = e;
        for i in rest {
            let Node::Element(child) = e.children.get(*i)? else {
                return None;
            };
            e = child;
        }
        Some(e)
    }

    fn element_mut(&mut self, at: &[usize]) -> Option<&mut Element> {
        let (first, rest) = at.split_first()?;
        let Node::Element(e) = self.doc.children.get_mut(*first)? else {
            return None;
        };
        let mut e = e;
        for i in rest {
            let Node::Element(child) = e.children.get_mut(*i)? else {
                return None;
            };
            e = child;
        }
        Some(e)
    }

    /// `createMissingNode`: each missing section appended (as `<X></X>`) to
    /// the one before; none when the root itself is missing.
    fn create_missing_node(&mut self, path: &str) -> Option<Vec<usize>> {
        let sections: Vec<&str> = path.split('/').collect();
        let mut current = self.select(&self.root.clone());
        let mut current_path = String::new();
        for section in sections {
            current_path.push_str(section);
            if self.select(&current_path).is_none()
                && let Some(at) = current.clone()
                && let Some(parent) = self.element_mut(&at)
            {
                let mut child = Element::new(section);
                child.is_empty = false;
                parent.append(Node::Element(child));
            }
            current = self.select(&current_path);
            current_path.push('/');
        }
        current
    }

    /// The node at `path` (under the root), creating it with its comment
    /// before it when missing. None when it cannot be created.
    fn node_for_write(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        help: &str,
    ) -> Option<Vec<usize>> {
        let full = format!("{}/{}", self.root, path);
        if let Some(at) = self.select(&full) {
            return Some(at);
        }
        let Some(at) = self.create_missing_node(&full) else {
            log.exception(
                game,
                "Object reference not set to an instance of an object.",
                "DoThingsBot",
                "SettingsFile.PutSetting",
            );
            return None;
        };
        // InsertBefore(comment, node) on the node's parent.
        let (index, parent_at) = at.split_last()?;
        let index = *index;
        let comment = Node::Comment(format!(" {help} "));
        if parent_at.is_empty() {
            self.doc.children.insert(index, comment);
        } else {
            let parent = self.element_mut(parent_at)?;
            parent.children.insert(index, comment);
        }
        let mut at = at.clone();
        if let Some(last) = at.last_mut() {
            *last += 1;
        }
        Some(at)
    }

    // ---- Scalars. ----

    /// The text of the scalar setting at `path`, none when missing.
    #[must_use]
    pub fn scalar_text(&self, path: &str) -> Option<String> {
        let at = self.select(&format!("{}/{}", self.root, path))?;
        self.element(&at).map(Element::inner_text)
    }

    /// `PutSetting<T>(path, value, help, doSave)` with the value already
    /// converted to text.
    pub fn put_scalar(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        text: &str,
        help: &str,
        save: bool,
    ) {
        self.reload(game, log);
        let Some(at) = self.node_for_write(game, log, path, help) else {
            return;
        };
        if let Some(e) = self.element_mut(&at) {
            e.set_inner_text(text);
        }
        if save {
            self.save(game, log);
        }
    }

    /// `GetSetting<T>` for a scalar: the converted value; when missing the
    /// default, inserted (not saved); when the text does not convert, the
    /// default and an exception logged.
    #[allow(clippy::too_many_arguments)]
    pub fn get_scalar<T>(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: T,
        help: &str,
        convert: impl Fn(&str) -> Result<T, String>,
        to_text: impl Fn(&T) -> String,
    ) -> T {
        if let Some(text) = self.scalar_text(path) {
            return match convert(&text) {
                Ok(v) => v,
                Err(e) => {
                    log.exception(game, &e, "System", "TypeConverter.ConvertFromString");
                    default
                }
            };
        }
        log.debug(game, &format!("Creating {path} because it doesn't exist"));
        let text = to_text(&default);
        self.put_scalar(game, log, path, &text, help, false);
        default
    }

    // ---- Lists. ----

    fn container_path(&self, path: &str) -> (String, String) {
        let parts: Vec<&str> = path.split('/').collect();
        let last = parts.last().copied().unwrap_or_default().to_owned();
        let container = parts[..parts.len().saturating_sub(1)].join("/");
        (format!("{}/{}", self.root, container), last)
    }

    /// The entries' texts of the list at `path` (every child node of its
    /// container), none when the container is missing.
    #[must_use]
    pub fn list_texts(&self, path: &str) -> Option<Vec<String>> {
        let (container, _) = self.container_path(path);
        let at = self.select(&container)?;
        let e = self.element(&at)?;
        Some(e.children.iter().map(node_inner_text).collect())
    }

    /// `PutSetting(path, List, help, doSave)`: the container cleared (an
    /// empty text node left) and one child per value.
    pub fn put_list(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        values: &[String],
        help: &str,
        save: bool,
    ) {
        self.reload(game, log);
        let (container, last) = self.container_path(path);
        let container_rel = container
            .strip_prefix(&format!("{}/", self.root))
            .unwrap_or(&container)
            .to_owned();
        let Some(at) = self.node_for_write(game, log, &container_rel, help) else {
            return;
        };
        if let Some(e) = self.element_mut(&at) {
            e.set_inner_text("");
            for value in values {
                let mut child = Element::new(&last);
                child.set_inner_text(value);
                e.append(Node::Element(child));
            }
        }
        if save {
            self.save(game, log);
        }
    }

    /// `GetSetting<T>` for a list of strings.
    pub fn get_string_list(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &[String],
        help: &str,
    ) -> Vec<String> {
        if let Some(texts) = self.list_texts(path) {
            return texts;
        }
        log.debug(game, &format!("Creating {path} because it doesn't exist"));
        self.put_list(game, log, path, default, help, false);
        default.to_vec()
    }

    /// `GetSetting<T>` for a list of ints: entries that are not integers
    /// are echoed (`can't parse item: …`) and skipped.
    pub fn get_int_list(
        &mut self,
        game: &mut dyn Game,
        log: &mut Log,
        path: &str,
        default: &[i32],
        help: &str,
    ) -> Vec<i32> {
        let (container, _) = self.container_path(path);
        log.debug(game, &container);
        if let Some(texts) = self.list_texts(path) {
            let mut values = Vec::new();
            for text in texts {
                match parse_i32(&text, NumberStyles::INTEGER) {
                    Some(v) => values.push(v),
                    None => log.echo(game, &format!("can't parse item: {text}")),
                }
            }
            return values;
        }
        log.debug(game, &format!("Creating {path} because it doesn't exist"));
        let texts: Vec<String> = default.iter().map(ToString::to_string).collect();
        self.put_list(game, log, path, &texts, help, false);
        default.to_vec()
    }
}

fn find_path(e: &Element, rest: &[&str]) -> Option<Vec<usize>> {
    let Some((first, tail)) = rest.split_first() else {
        return Some(Vec::new());
    };
    for (i, node) in e.children.iter().enumerate() {
        if let Node::Element(child) = node
            && child.name == *first
            && let Some(mut found) = find_path(child, tail)
        {
            found.insert(0, i);
            return Some(found);
        }
    }
    None
}

// ---------------------------------------------------------------------
// .NET's TypeConverters.
// ---------------------------------------------------------------------

/// `BooleanConverter.ConvertFromString`.
///
/// # Errors
/// Not `true`/`false` (any case, surrounding whitespace allowed).
pub fn parse_bool(text: &str) -> Result<bool, String> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if t.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(format!("{t} is not a valid value for Boolean."))
    }
}

/// `Int32Converter.ConvertFromString`: decimal, or hexadecimal after `0x`,
/// `&h` or `#`.
///
/// # Errors
/// Not an `int`.
pub fn parse_int(text: &str) -> Result<i32, String> {
    let t = text.trim();
    let invalid = || format!("{t} is not a valid value for Int32.");
    let lower = t.to_ascii_lowercase();
    let hex = lower
        .strip_prefix("0x")
        .or_else(|| lower.strip_prefix("&h"))
        .or_else(|| lower.strip_prefix('#'));
    if let Some(digits) = hex {
        return u32::from_str_radix(digits, 16)
            .map(|v| v as i32)
            .map_err(|_| invalid());
    }
    parse_i32(t, NumberStyles::INTEGER).ok_or_else(invalid)
}

/// `DoubleConverter.ConvertFromString`, reading a `.` or a `,` as the
/// decimal separator (the port's rule: files from either culture load).
///
/// # Errors
/// Not a number.
pub fn parse_double(text: &str) -> Result<f64, String> {
    let t = text.trim();
    let normalized = if t.contains(',') && !t.contains('.') {
        t.replace(',', ".")
    } else {
        t.to_owned()
    };
    parse_f64(&normalized, NumberStyles::FLOAT)
        .ok_or_else(|| format!("{t} is not a valid value for Double."))
}

/// `DoubleConverter.ConvertToString` (`"R"`), with the file's separator.
#[must_use]
pub fn double_text(value: f64, comma: bool) -> String {
    let text = util::double_r(value);
    if comma { text.replace('.', ",") } else { text }
}

/// `BooleanConverter.ConvertToString`.
#[must_use]
pub fn bool_text(value: bool) -> String {
    if value { "True" } else { "False" }.to_owned()
}

/// Whether a value is a decimal number written with a comma (`Some(true)`)
/// or a point (`Some(false)`): an optional sign, digits, the separator,
/// digits, an optional exponent; `None` for anything else.
fn decimal_separator_of(text: &str) -> Option<bool> {
    let t = text.strip_prefix(['-', '+']).unwrap_or(text);
    let mantissa = t.split(['E', 'e']).next().unwrap_or(t);
    let exponent = &t[mantissa.len()..];
    let sep = mantissa.find(['.', ','])?;
    let (whole, fraction) = (&mantissa[..sep], &mantissa[sep + 1..]);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let exponent_ok = exponent.is_empty() || {
        let e = &exponent[1..];
        digits(e.strip_prefix(['-', '+']).unwrap_or(e))
    };
    (digits(whole) && digits(fraction) && exponent_ok).then(|| mantissa.as_bytes()[sep] == b',')
}

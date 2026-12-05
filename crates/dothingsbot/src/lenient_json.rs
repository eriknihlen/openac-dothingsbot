//! JSON as Newtonsoft.Json 11 (`JsonConvert.DeserializeObject`) read it,
//! for the files a player may have edited by hand (the player files,
//! `stats.json`) and the TreeStats page.
//!
//! Newtonsoft's reader accepts more than JSON: `//` and `/* */` comments
//! wherever whitespace may stand, a trailing comma before `]` or `}`, an
//! empty array slot (`[1,,2]`, read as null), strings and property names in
//! single quotes, property names without quotes (letters, digits, `_` and
//! `$`), the literals `NaN`, `Infinity`, `-Infinity` and `undefined`, any
//! Unicode whitespace, raw control characters inside strings, and numbers
//! starting with `.` or written in hex (`0x1F`) or octal (`017`). A
//! document with nothing in it reads as null. Text after the document,
//! other than whitespace and comments, is an error, as
//! `DeserializeObject` checks for additional content.
//!
//! Members are matched to a class's fields as its contract did:
//! [`member_name`] (the exact name first, then ignoring case).

use openac_plugin_compat::json::{JsonNumber, JsonValue};

/// Nesting beyond this is refused (Newtonsoft had no limit; this keeps
/// the recursion off the end of the stack).
const MAX_DEPTH: usize = 256;

/// Reads a document as `JsonConvert.DeserializeObject` did; `Null` for one
/// with no content.
///
/// # Errors
/// Where Newtonsoft's reader threw: the message names the byte offset.
pub fn parse(text: &str) -> Result<JsonValue, String> {
    let mut r = Reader {
        chars: text.char_indices().collect(),
        pos: 0,
    };
    r.skip_space()?;
    if r.peek().is_none() {
        return Ok(JsonValue::Null);
    }
    let value = r.value(0)?;
    r.skip_space()?;
    if r.peek().is_some() {
        return Err(r.error("Additional text encountered after finished reading JSON content"));
    }
    Ok(value)
}

/// The field a member binds to: the exact name, else the first field equal
/// to it ignoring case (`StringComparison.OrdinalIgnoreCase`); none for an
/// unknown member, which is skipped.
#[must_use]
pub fn member_name<'a>(name: &str, fields: &[&'a str]) -> Option<&'a str> {
    fields
        .iter()
        .find(|f| **f == name)
        .or_else(|| fields.iter().find(|f| ignore_case_eq(f, name)))
        .copied()
}

fn ignore_case_eq(a: &str, b: &str) -> bool {
    fn upper(c: char) -> char {
        let mut it = c.to_uppercase();
        match (it.next(), it.next()) {
            (Some(u), None) => u,
            _ => c,
        }
    }
    a.chars().count() == b.chars().count()
        && a.chars().zip(b.chars()).all(|(x, y)| upper(x) == upper(y))
}

struct Reader {
    chars: Vec<(usize, char)>,
    pos: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).map(|(_, c)| *c)
    }

    fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).map(|(_, c)| *c)
    }

    fn offset(&self) -> usize {
        self.chars.get(self.pos).map_or_else(
            || self.chars.last().map_or(0, |(i, c)| i + c.len_utf8()),
            |(i, _)| *i,
        )
    }

    fn error(&self, what: &str) -> String {
        format!("{what} at byte {}.", self.offset())
    }

    /// Whitespace and comments.
    fn skip_space(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.pos += 1,
                Some('/') => self.comment()?,
                _ => return Ok(()),
            }
        }
    }

    fn comment(&mut self) -> Result<(), String> {
        match self.peek_at(1) {
            Some('/') => {
                self.pos += 2;
                while let Some(c) = self.peek() {
                    if c == '\r' || c == '\n' {
                        break;
                    }
                    self.pos += 1;
                }
                Ok(())
            }
            Some('*') => {
                self.pos += 2;
                loop {
                    match self.peek() {
                        None => return Err(self.error("Unexpected end while parsing comment")),
                        Some('*') if self.peek_at(1) == Some('/') => {
                            self.pos += 2;
                            return Ok(());
                        }
                        Some(_) => self.pos += 1,
                    }
                }
            }
            _ => Err(self.error("Error parsing comment. Expected: *, got /")),
        }
    }

    fn value(&mut self, depth: usize) -> Result<JsonValue, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("JSON nested too deeply"));
        }
        self.skip_space()?;
        match self.peek() {
            None => Err(self.error("Unexpected end when reading JSON")),
            Some('{') => {
                self.pos += 1;
                self.object(depth)
            }
            Some('[') => {
                self.pos += 1;
                self.array(depth)
            }
            Some(q @ ('"' | '\'')) => {
                self.pos += 1;
                self.string(q).map(JsonValue::String)
            }
            Some('t') => self.literal("true", JsonValue::Bool(true)),
            Some('f') => self.literal("false", JsonValue::Bool(false)),
            Some('n') => self.literal("null", JsonValue::Null),
            Some('u') => self.literal("undefined", JsonValue::Null),
            Some('N') => self.literal("NaN", JsonValue::Number(JsonNumber::F64(f64::NAN))),
            Some('I') => self.literal(
                "Infinity",
                JsonValue::Number(JsonNumber::F64(f64::INFINITY)),
            ),
            Some('-') if self.peek_at(1) == Some('I') => self.literal(
                "-Infinity",
                JsonValue::Number(JsonNumber::F64(f64::NEG_INFINITY)),
            ),
            Some(c) if c.is_ascii_digit() || c == '-' || c == '.' => self.number(),
            Some(c) => Err(self.error(&format!(
                "Unexpected character encountered while parsing value: {c}"
            ))),
        }
    }

    /// A literal, which must end where a value may end.
    fn literal(&mut self, word: &str, value: JsonValue) -> Result<JsonValue, String> {
        for (i, w) in word.chars().enumerate() {
            if self.peek_at(i) != Some(w) {
                return Err(self.error(&format!("Error parsing {word} value")));
            }
        }
        self.pos += word.chars().count();
        self.expect_separator()?;
        Ok(value)
    }

    /// After a literal or number: whitespace, a comment start, `,`, `]`,
    /// `}`, `)` or the end.
    fn expect_separator(&self) -> Result<(), String> {
        match self.peek() {
            None | Some(',' | ']' | '}' | ')' | '/') => Ok(()),
            Some(c) if c.is_whitespace() => Ok(()),
            Some(c) => Err(self.error(&format!(
                "Unexpected character encountered while parsing value: {c}"
            ))),
        }
    }

    fn number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_hexdigit() || matches!(c, 'x' | 'X' | '.' | '-' | '+') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos]
            .iter()
            .map(|(_, c)| *c)
            .collect();
        self.expect_separator()?;
        let bad = || format!("Input string '{text}' is not a valid number.");
        let bytes = text.as_bytes();
        // Hex and octal integers, as Newtonsoft's reader took them.
        if bytes.len() > 1 && bytes[0] == b'0' {
            if matches!(bytes[1], b'x' | b'X') {
                let v = i64::from_str_radix(&text[2..], 16).map_err(|_| self.error(&bad()))?;
                return Ok(JsonValue::Number(JsonNumber::Text(v.to_string())));
            }
            if !matches!(bytes[1], b'.' | b'e' | b'E') {
                let v = i64::from_str_radix(&text, 8).map_err(|_| self.error(&bad()))?;
                return Ok(JsonValue::Number(JsonNumber::Text(v.to_string())));
            }
        }
        if text.contains(['.', 'e', 'E']) {
            let valid = text
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'-' | b'+'));
            let v: f64 =
                if valid { text.parse().ok() } else { None }.ok_or_else(|| self.error(&bad()))?;
            return Ok(JsonValue::Number(JsonNumber::F64(v)));
        }
        let digits = text.strip_prefix('-').unwrap_or(&text);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(self.error(&bad()));
        }
        Ok(JsonValue::Number(JsonNumber::Text(text)))
    }

    /// A string after its opening quote, up to the same quote.
    fn string(&mut self, quote: char) -> Result<String, String> {
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.error("Unterminated string"));
            };
            self.pos += 1;
            if c == quote {
                return Ok(out);
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let Some(e) = self.peek() else {
                return Err(self.error("Unterminated string"));
            };
            self.pos += 1;
            match e {
                'b' => out.push('\u{8}'),
                't' => out.push('\t'),
                'n' => out.push('\n'),
                'f' => out.push('\u{c}'),
                'r' => out.push('\r'),
                '\\' | '"' | '\'' | '/' => out.push(e),
                'u' => {
                    let unit = self.hex4()?;
                    if (0xD800..0xDC00).contains(&unit)
                        && self.peek() == Some('\\')
                        && self.peek_at(1) == Some('u')
                    {
                        let save = self.pos;
                        self.pos += 2;
                        let low = self.hex4()?;
                        if (0xDC00..0xE000).contains(&low) {
                            let code = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                            continue;
                        }
                        self.pos = save;
                    }
                    out.push(char::from_u32(unit).unwrap_or('\u{FFFD}'));
                }
                _ => return Err(self.error(&format!("Bad JSON escape sequence: \\{e}"))),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut v = 0;
        for _ in 0..4 {
            let d = self
                .peek()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| self.error("Invalid Unicode escape sequence"))?;
            v = v * 16 + d;
            self.pos += 1;
        }
        Ok(v)
    }

    /// An array after its `[`: an empty slot (a comma where a value
    /// belongs) is null; a comma before `]` is allowed.
    fn array(&mut self, depth: usize) -> Result<JsonValue, String> {
        let mut items = Vec::new();
        loop {
            self.skip_space()?;
            match self.peek() {
                None => return Err(self.error("Unexpected end when reading JSON")),
                Some(']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                Some(',') => items.push(JsonValue::Null),
                Some(_) => items.push(self.value(depth + 1)?),
            }
            self.skip_space()?;
            match self.peek() {
                Some(',') => self.pos += 1,
                Some(']') => {}
                None => return Err(self.error("Unexpected end when reading JSON")),
                Some(c) => {
                    return Err(self.error(&format!(
                        "After parsing a value an unexpected character was encountered: {c}"
                    )));
                }
            }
        }
    }

    /// An object after its `{`: names quoted either way or bare; a comma
    /// before `}` is allowed.
    fn object(&mut self, depth: usize) -> Result<JsonValue, String> {
        let mut members = Vec::new();
        loop {
            self.skip_space()?;
            let name = match self.peek() {
                None => return Err(self.error("Unexpected end when reading JSON")),
                Some('}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(members));
                }
                Some(q @ ('"' | '\'')) => {
                    self.pos += 1;
                    self.string(q)?
                }
                Some(c) if is_identifier(c) => {
                    let start = self.pos;
                    while self.peek().is_some_and(is_identifier) {
                        self.pos += 1;
                    }
                    self.chars[start..self.pos]
                        .iter()
                        .map(|(_, c)| *c)
                        .collect()
                }
                Some(c) => {
                    return Err(self.error(&format!("Invalid property identifier character: {c}")));
                }
            };
            while self.peek().is_some_and(char::is_whitespace) {
                self.pos += 1;
            }
            if self.peek() != Some(':') {
                return Err(self.error("Invalid character after parsing property name"));
            }
            self.pos += 1;
            let value = self.value(depth + 1)?;
            members.push((name, value));
            self.skip_space()?;
            match self.peek() {
                Some(',') => self.pos += 1,
                Some('}') => {}
                None => return Err(self.error("Unexpected end when reading JSON")),
                Some(c) => {
                    return Err(self.error(&format!(
                        "After parsing a value an unexpected character was encountered: {c}"
                    )));
                }
            }
        }
    }
}

/// A character of an unquoted property name.
fn is_identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newtonsofts_leniency() {
        let v = parse(
            "// a note\n{ /* x */ a: 1, 'b': 'two', \"c\": [1,,2,], d: NaN, e: -Infinity, f: 0x1F, g: 010, h: .5, i: undefined, }\n/* end */",
        )
        .unwrap();
        let JsonValue::Object(m) = v else { panic!() };
        let names: Vec<_> = m.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "d", "e", "f", "g", "h", "i"]);
        assert_eq!(m[1].1, JsonValue::String("two".into()));
        assert_eq!(
            m[2].1,
            JsonValue::Array(vec![
                JsonValue::Number(JsonNumber::Text("1".into())),
                JsonValue::Null,
                JsonValue::Number(JsonNumber::Text("2".into())),
            ])
        );
        assert!(matches!(m[3].1, JsonValue::Number(JsonNumber::F64(v)) if v.is_nan()));
        assert_eq!(m[5].1, JsonValue::Number(JsonNumber::Text("31".into())));
        assert_eq!(m[6].1, JsonValue::Number(JsonNumber::Text("8".into())));
        assert_eq!(m[7].1, JsonValue::Number(JsonNumber::F64(0.5)));
        assert_eq!(m[8].1, JsonValue::Null);
        assert_eq!(parse(" // nothing\n").unwrap(), JsonValue::Null);
    }

    #[test]
    fn what_newtonsoft_refused() {
        for bad in [
            "{,\"a\":1}",
            "{\"a\" /* c */ : 1}",
            "{\"a\":1} x",
            "{\"a\":1 /* open",
            "{\"a\":tru}",
            "{a-b: 1}",
            "[1 2]",
            "\"\\x\"",
            "{\"a\":1.2.3}",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn members_bind_exactly_first_then_ignoring_case() {
        let fields = ["balance", "Balance2", "jobType"];
        assert_eq!(member_name("balance", &fields), Some("balance"));
        assert_eq!(member_name("BALANCE", &fields), Some("balance"));
        assert_eq!(member_name("jobtype", &fields), Some("jobType"));
        assert_eq!(member_name("other", &fields), None);
    }
}

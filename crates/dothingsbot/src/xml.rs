//! The little XML DoThingsBot's files need, read and written byte for byte
//! as .NET wrote them.
//!
//! - [`Document`] is `XmlDocument` as loaded without `PreserveWhitespace`:
//!   whitespace-only text between tags is dropped, every other node kept.
//! - [`Document::save_text`] is `XmlDocument.Save(path)`: .NET's
//!   `XmlTextWriter` with `Formatting.Indented`, two spaces, CRLF; an
//!   element that holds text is written on one line ("mixed" content), an
//!   element with no content written as `<X>` + line break + indent + `</X>`
//!   unless it was an empty tag (`<X />`).
//! - [`attribute_text`] escapes an attribute value as `XmlWriter` does.

/// One node of a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// An element.
    Element(Element),
    /// Text (entity references resolved).
    Text(String),
    /// A comment's text.
    Comment(String),
    /// A CDATA section's text.
    CData(String),
    /// A processing instruction (`<?target data?>`), the XML declaration
    /// included.
    Pi {
        /// The target (`xml` for the declaration).
        target: String,
        /// Everything after it.
        data: String,
    },
}

/// An element.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    /// Its name.
    pub name: String,
    /// Its attributes, in order.
    pub attributes: Vec<(String, String)>,
    /// Its children.
    pub children: Vec<Node>,
    /// Written as an empty tag (`<X />`, `XmlElement.IsEmpty`): true for a
    /// created element or one read as `<X/>`, false once it has had content
    /// or was read with an end tag.
    pub is_empty: bool,
}

impl Element {
    /// A new element named `name`, empty (`XmlDocument.CreateElement`).
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            attributes: Vec::new(),
            children: Vec::new(),
            is_empty: true,
        }
    }

    /// `InnerText`: every text and CDATA below it, concatenated.
    #[must_use]
    pub fn inner_text(&self) -> String {
        let mut out = String::new();
        collect_text(&self.children, &mut out);
        out
    }

    /// `InnerText = value`: one text child.
    pub fn set_inner_text(&mut self, value: &str) {
        if let [Node::Text(t)] = self.children.as_mut_slice() {
            value.clone_into(t);
        } else {
            self.children = vec![Node::Text(value.to_owned())];
        }
        self.is_empty = false;
    }

    /// Appends a child (`AppendChild`).
    pub fn append(&mut self, node: Node) {
        self.children.push(node);
        self.is_empty = false;
    }

    /// An attribute's value.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The child elements.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }
}

fn collect_text(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text(t) | Node::CData(t) => out.push_str(t),
            Node::Element(e) => collect_text(&e.children, out),
            Node::Comment(_) | Node::Pi { .. } => {}
        }
    }
}

/// `XmlNode.InnerText` of any node (a comment's is its text).
#[must_use]
pub fn node_inner_text(node: &Node) -> String {
    match node {
        Node::Element(e) => e.inner_text(),
        Node::Text(t) | Node::CData(t) | Node::Comment(t) => t.clone(),
        Node::Pi { data, .. } => data.clone(),
    }
}

/// A whole document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    /// The top-level nodes: an optional declaration, comments, the root.
    pub children: Vec<Node>,
}

impl Document {
    /// `LoadXml(text)`.
    ///
    /// # Errors
    /// The text is not well-formed XML (the message names why).
    pub fn parse(text: &str) -> Result<Self, String> {
        Parser::new(text).document()
    }

    /// The root element.
    #[must_use]
    pub fn root(&self) -> Option<&Element> {
        self.children.iter().find_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    /// The root element, mutably.
    pub fn root_mut(&mut self) -> Option<&mut Element> {
        self.children.iter_mut().find_map(|n| match n {
            Node::Element(e) => Some(e),
            _ => None,
        })
    }

    /// The document's `InnerText`.
    #[must_use]
    pub fn inner_text(&self) -> String {
        let mut out = String::new();
        collect_text(&self.children, &mut out);
        out
    }

    /// The declaration's encoding, when it has one.
    #[must_use]
    pub fn declared_encoding(&self) -> Option<String> {
        self.children.iter().find_map(|n| match n {
            Node::Pi { target, data } if target == "xml" => pseudo_attribute(data, "encoding"),
            _ => None,
        })
    }

    /// `XmlDocument.Save(path)`: the bytes written. UTF-8; a byte order mark
    /// only when the document declares a UTF-8 encoding (the declaration's
    /// encoding is then the writer's, which writes its preamble).
    #[must_use]
    pub fn save_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if self
            .declared_encoding()
            .is_some_and(|e| e.eq_ignore_ascii_case("utf-8"))
        {
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        out.extend_from_slice(self.save_text().as_bytes());
        out
    }

    /// The text `XmlDocument.Save` writes (see the module documentation).
    #[must_use]
    pub fn save_text(&self) -> String {
        let mut w = TextWriter::default();
        for node in &self.children {
            w.node(node);
        }
        w.out
    }
}

fn pseudo_attribute(data: &str, name: &str) -> Option<String> {
    let at = data.find(&format!("{name}="))?;
    let rest = &data[at + name.len() + 1..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = &rest[1..];
    let end = rest.find(quote)?;
    Some(rest[..end].to_owned())
}

// ---------------------------------------------------------------------
// The writer: .NET's XmlTextWriter, Formatting.Indented.
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WriterState {
    #[default]
    Start,
    Prolog,
    /// A start tag is open (attributes may follow).
    Element,
    Content,
    Epilog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Start,
    Other,
    StartElement,
    Content,
    EndElement,
    LongEndElement,
}

#[derive(Debug)]
struct TextWriter {
    out: String,
    /// One entry per open element (index 0 is the document): its name and
    /// whether it holds text (mixed content: no more indentation inside).
    stack: Vec<(String, bool)>,
    state: WriterState,
    last: Token,
}

impl Default for TextWriter {
    fn default() -> Self {
        Self {
            out: String::new(),
            stack: vec![(String::new(), false)],
            state: WriterState::Start,
            last: Token::Start,
        }
    }
}

impl TextWriter {
    fn top(&self) -> usize {
        self.stack.len() - 1
    }

    fn indent(&mut self, before_end_element: bool) {
        let top = self.top();
        if top == 0 {
            self.out.push_str("\r\n");
        } else if !self.stack[top].1 {
            self.out.push_str("\r\n");
            let level = if before_end_element { top - 1 } else { top };
            for _ in 0..level * 2 {
                self.out.push(' ');
            }
        }
    }

    /// AutoComplete for a start tag, a comment or a processing instruction.
    fn open_markup(&mut self, token: Token, cdata: bool) {
        if self.state == WriterState::Element {
            self.out.push('>');
        }
        if cdata {
            let top = self.top();
            self.stack[top].1 = true;
        } else if self.state != WriterState::Start {
            self.indent(false);
        }
        self.state = match (token, self.state) {
            (Token::StartElement, _) => WriterState::Element,
            (_, WriterState::Start | WriterState::Prolog) => WriterState::Prolog,
            (_, WriterState::Epilog) => WriterState::Epilog,
            _ => WriterState::Content,
        };
        self.last = token;
    }

    fn start_element(&mut self, name: &str) {
        self.open_markup(Token::StartElement, false);
        self.stack.push((name.to_owned(), false));
        self.out.push('<');
        self.out.push_str(name);
    }

    fn attribute(&mut self, name: &str, value: &str) {
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        escape_into(&mut self.out, value, true);
        self.out.push('"');
    }

    fn string(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.state == WriterState::Element && self.last != Token::Content {
            self.out.push('>');
        }
        self.state = WriterState::Content;
        let top = self.top();
        self.stack[top].1 = true;
        self.last = Token::Content;
        escape_into(&mut self.out, text, false);
    }

    fn end_element(&mut self, long_format: bool) {
        let mut token = if long_format {
            Token::LongEndElement
        } else {
            Token::EndElement
        };
        if self.state == WriterState::Content {
            token = Token::LongEndElement;
        } else if self.state == WriterState::Element {
            if token == Token::EndElement {
                self.out.push_str(" />");
            } else {
                self.out.push('>');
            }
        }
        if token == Token::LongEndElement {
            self.indent(true);
            let name = self.stack[self.top()].0.clone();
            self.out.push_str("</");
            self.out.push_str(&name);
            self.out.push('>');
        }
        self.stack.pop();
        self.state = if self.top() == 0 {
            WriterState::Epilog
        } else {
            WriterState::Content
        };
        self.last = token;
    }

    fn node(&mut self, node: &Node) {
        match node {
            Node::Element(e) => {
                self.start_element(&e.name);
                for (name, value) in &e.attributes {
                    self.attribute(name, value);
                }
                if e.is_empty && e.children.is_empty() {
                    self.end_element(false);
                } else {
                    for child in &e.children {
                        self.node(child);
                    }
                    self.end_element(true);
                }
            }
            Node::Text(t) => self.string(t),
            Node::Comment(c) => {
                self.open_markup(Token::Other, false);
                self.out.push_str("<!--");
                self.out.push_str(c);
                self.out.push_str("-->");
            }
            Node::CData(c) => {
                self.open_markup(Token::Other, true);
                self.out.push_str("<![CDATA[");
                self.out.push_str(c);
                self.out.push_str("]]>");
            }
            Node::Pi { target, data } => {
                self.open_markup(Token::Other, false);
                self.out.push_str("<?");
                self.out.push_str(target);
                if !data.is_empty() {
                    self.out.push(' ');
                    self.out.push_str(data);
                }
                self.out.push_str("?>");
            }
        }
    }
}

/// .NET's text and attribute escaping (`XmlTextEncoder`).
fn escape_into(out: &mut String, text: &str, attribute: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' | '\n' | '\r' if attribute => {
                out.push_str(&format!("&#x{:X};", c as u32));
            }
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 => out.push_str(&format!("&#x{:X};", c as u32)),
            c => out.push(c),
        }
    }
}

/// An attribute value escaped as `XmlWriter` writes it (`&amp; &lt; &gt;
/// &quot;`, tab and line breaks as character references, apostrophes
/// literal).
#[must_use]
pub fn attribute_text(value: &str) -> String {
    let mut out = String::new();
    escape_into(&mut out, value, true);
    out
}

// ---------------------------------------------------------------------
// The parser.
// ---------------------------------------------------------------------

struct Parser<'t> {
    text: &'t str,
    at: usize,
}

impl<'t> Parser<'t> {
    fn new(text: &'t str) -> Self {
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        Self { text, at: 0 }
    }

    fn rest(&self) -> &'t str {
        &self.text[self.at..]
    }

    fn error(&self, what: &str) -> String {
        let line = self.text[..self.at].matches('\n').count() + 1;
        format!("{what} Line {line}.")
    }

    fn skip_whitespace(&mut self) {
        let rest = self.rest();
        let trimmed = rest.trim_start_matches([' ', '\t', '\r', '\n']);
        self.at += rest.len() - trimmed.len();
    }

    fn document(mut self) -> Result<Document, String> {
        let mut doc = Document::default();
        let mut has_root = false;
        loop {
            self.skip_whitespace();
            if self.rest().is_empty() {
                break;
            }
            if self.rest().starts_with("<?") {
                doc.children.push(self.pi()?);
            } else if self.rest().starts_with("<!--") {
                doc.children.push(self.comment()?);
            } else if self.rest().starts_with("<!DOCTYPE") {
                return Err(self.error("DTD is prohibited in this XML document."));
            } else if self.rest().starts_with('<') {
                if has_root {
                    return Err(self.error("There are multiple root elements."));
                }
                has_root = true;
                doc.children.push(Node::Element(self.element()?));
            } else {
                return Err(self.error("Data at the root level is invalid."));
            }
        }
        if !has_root {
            return Err("Root element is missing.".to_owned());
        }
        Ok(doc)
    }

    fn pi(&mut self) -> Result<Node, String> {
        self.at += 2;
        let end = self
            .rest()
            .find("?>")
            .ok_or_else(|| self.error("Unexpected end of file."))?;
        let body = &self.rest()[..end];
        self.at += end + 2;
        let (target, data) = match body.find(|c: char| c.is_whitespace()) {
            Some(i) => (&body[..i], body[i..].trim()),
            None => (body, ""),
        };
        Ok(Node::Pi {
            target: target.to_owned(),
            data: data.to_owned(),
        })
    }

    fn comment(&mut self) -> Result<Node, String> {
        self.at += 4;
        let end = self
            .rest()
            .find("-->")
            .ok_or_else(|| self.error("Unexpected end of file while parsing Comment."))?;
        let body = self.rest()[..end].replace("\r\n", "\n");
        self.at += end + 3;
        Ok(Node::Comment(body))
    }

    fn name(&mut self) -> Result<String, String> {
        let rest = self.rest();
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '=' | '<'))
            .unwrap_or(rest.len());
        if end == 0 {
            return Err(self.error("Name cannot begin with this character."));
        }
        self.at += end;
        Ok(rest[..end].to_owned())
    }

    fn element(&mut self) -> Result<Element, String> {
        self.at += 1;
        let name = self.name()?;
        let mut element = Element::new(&name);
        loop {
            self.skip_whitespace();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.at += 2;
                return Ok(element);
            }
            if rest.starts_with('>') {
                self.at += 1;
                break;
            }
            if rest.is_empty() {
                return Err(self.error("Unexpected end of file."));
            }
            let attr = self.name()?;
            self.skip_whitespace();
            if !self.rest().starts_with('=') {
                return Err(self.error("Expected '='."));
            }
            self.at += 1;
            self.skip_whitespace();
            let quote = self
                .rest()
                .chars()
                .next()
                .filter(|c| *c == '"' || *c == '\'')
                .ok_or_else(|| self.error("Expected a quote."))?;
            self.at += 1;
            let end = self
                .rest()
                .find(quote)
                .ok_or_else(|| self.error("Unexpected end of file."))?;
            let raw = &self.rest()[..end];
            self.at += end + 1;
            let value = decode_entities(&normalize_attribute(raw)).map_err(|e| self.error(&e))?;
            if element.attributes.iter().any(|(n, _)| *n == attr) {
                return Err(self.error(&format!("'{attr}' is a duplicate attribute name.")));
            }
            element.attributes.push((attr, value));
        }
        element.is_empty = false;
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return Err(self.error("Unexpected end of file."));
            }
            if rest.starts_with("</") {
                self.at += 2;
                let end_name = self.name()?;
                if end_name != element.name {
                    return Err(self.error(&format!(
                        "The '{}' start tag does not match the end tag of '{end_name}'.",
                        element.name
                    )));
                }
                self.skip_whitespace();
                if !self.rest().starts_with('>') {
                    return Err(self.error("Expected '>'."));
                }
                self.at += 1;
                return Ok(element);
            }
            if rest.starts_with("<!--") {
                let c = self.comment()?;
                element.children.push(c);
            } else if rest.starts_with("<![CDATA[") {
                self.at += 9;
                let end = self
                    .rest()
                    .find("]]>")
                    .ok_or_else(|| self.error("Unexpected end of file."))?;
                let body = self.rest()[..end].replace("\r\n", "\n");
                self.at += end + 3;
                element.children.push(Node::CData(body));
            } else if rest.starts_with("<?") {
                let pi = self.pi()?;
                element.children.push(pi);
            } else if rest.starts_with('<') {
                let child = self.element()?;
                element.children.push(Node::Element(child));
            } else {
                let end = rest.find('<').unwrap_or(rest.len());
                let raw = &rest[..end];
                self.at += end;
                // Whitespace-only text is not kept (no PreserveWhitespace).
                if raw.trim_matches([' ', '\t', '\r', '\n']).is_empty() {
                    continue;
                }
                let text = decode_entities(&raw.replace("\r\n", "\n").replace('\r', "\n"))
                    .map_err(|e| self.error(&e))?;
                // Adjacent text (around a dropped node) joins as XmlDocument does.
                if let Some(Node::Text(prev)) = element.children.last_mut() {
                    prev.push_str(&text);
                } else {
                    element.children.push(Node::Text(text));
                }
            }
        }
    }
}

fn normalize_attribute(raw: &str) -> String {
    raw.replace("\r\n", " ").replace(['\r', '\n', '\t'], " ")
}

fn decode_entities(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let semi = rest
            .find(';')
            .ok_or_else(|| "An error occurred while parsing EntityName.".to_owned())?;
        let entity = &rest[..semi];
        rest = &rest[semi + 1..];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            e if e.starts_with("#x") || e.starts_with("#X") => {
                let c = u32::from_str_radix(&e[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| "Invalid character reference.".to_owned())?;
                out.push(c);
            }
            e if e.starts_with('#') => {
                let c = e[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| "Invalid character reference.".to_owned())?;
                out.push(c);
            }
            e => return Err(format!("Reference to undeclared entity '{e}'.")),
        }
    }
    out.push_str(rest);
    Ok(out)
}

//! A small XML tree, enough for both formats.

use std::fmt::Write as _;

use quick_xml::events::Event;
use quick_xml::Reader;

use super::PlanExchangeError;

/// How deep elements may nest.
const MAX_DEPTH: usize = 64;

/// An element: its local name, its text and what is in it.
#[derive(Debug, Default)]
pub(super) struct Node {
    pub(super) name: String,
    text: String,
    pub(super) children: Vec<Node>,
}

impl Node {
    /// Read a document. External entities are not followed, and a document
    /// type is refused.
    pub(super) fn parse(bytes: &[u8]) -> Result<Self, PlanExchangeError> {
        let refuse = |error: &dyn std::fmt::Display| PlanExchangeError::Xml(error.to_string());
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let mut reader = Reader::from_reader(bytes);
        let mut stack = vec![Self::default()];
        let mut buffer = Vec::new();
        loop {
            let event = reader
                .read_event_into(&mut buffer)
                .map_err(|error| refuse(&error))?;
            match event {
                Event::Eof => break,
                Event::Start(element) => {
                    if stack.len() > MAX_DEPTH {
                        return Err(refuse(&"elements nest too deeply"));
                    }
                    let name = element.local_name().as_ref().to_owned();
                    stack.push(Self {
                        name,
                        ..Self::default()
                    });
                }
                Event::Empty(element) => {
                    let name = element.local_name().as_ref().to_owned();
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(Self {
                            name,
                            ..Self::default()
                        });
                    }
                }
                Event::End(_) => {
                    let done = stack.pop();
                    if let (Some(mut done), Some(parent)) = (done, stack.last_mut()) {
                        done.text = done.text.trim().to_owned();
                        parent.children.push(done);
                    }
                }
                Event::Text(text) => {
                    let text: &str = text.as_ref();
                    if let Some(node) = stack.last_mut() {
                        node.text.push_str(text);
                    }
                }
                Event::CData(data) => {
                    let text: &str = data.as_ref();
                    if let Some(node) = stack.last_mut() {
                        node.text.push_str(text);
                    }
                }
                Event::GeneralRef(reference) => {
                    let name: &str = reference.as_ref();
                    let text = resolve(name)
                        .ok_or_else(|| refuse(&format!("the entity &{name}; is not known")))?;
                    if let Some(node) = stack.last_mut() {
                        node.text.push(text);
                    }
                }
                Event::DocType(_) => return Err(refuse(&"a document type is not read")),
                _ => {}
            }
            buffer.clear();
        }
        if stack.len() != 1 {
            return Err(refuse(&"the document ends within an element"));
        }
        stack
            .pop()
            .and_then(|document| document.children.into_iter().next())
            .ok_or_else(|| refuse(&"the document is empty"))
    }

    /// The document, when its root is `name`.
    pub(super) fn expect(self, name: &'static str) -> Result<Self, PlanExchangeError> {
        if self.name == name {
            Ok(self)
        } else {
            Err(PlanExchangeError::WrongDocument {
                expected: name,
                found: self.name,
            })
        }
    }

    pub(super) fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> + 'a {
        self.children.iter().filter(move |child| child.name == name)
    }

    pub(super) fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    /// The text of child `name`, `None` when absent or empty.
    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.child(name)
            .map(|child| child.text.as_str())
            .filter(|text| !text.is_empty())
    }

    pub(super) fn owned(&self, name: &str) -> Option<String> {
        self.text(name).map(str::to_owned)
    }

    /// The text of child `name` read as a value.
    pub(super) fn value<T: std::str::FromStr>(
        &self,
        name: &str,
    ) -> Result<Option<T>, PlanExchangeError> {
        self.text(name)
            .map(|text| {
                text.parse().map_err(|_| PlanExchangeError::Value {
                    element: format!("{}/{name}", self.name),
                    value: text.to_owned(),
                })
            })
            .transpose()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.text.is_empty() && self.children.is_empty()
    }

    /// Whether it says nothing: empty, zero, or false.
    pub(super) fn is_default(&self) -> bool {
        self.is_empty()
            || (self.children.is_empty()
                && (self.text.eq_ignore_ascii_case("false") || self.text.parse::<f64>() == Ok(0.0)))
    }
}

fn resolve(name: &str) -> Option<char> {
    if let Some(code) = name.strip_prefix('#') {
        let code = match code.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => code.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => return None,
    })
}

/// Writes indented XML.
pub(super) struct Writer {
    out: String,
    open: Vec<&'static str>,
}

impl Writer {
    pub(super) fn new(root: &'static str, namespace: &str) -> Self {
        Self {
            out: format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                 <{root} xmlns=\"{namespace}\">\n"
            ),
            open: vec![root],
        }
    }

    pub(super) fn open(&mut self, name: &'static str) {
        let _ = writeln!(self.out, "{}<{name}>", "  ".repeat(self.open.len()));
        self.open.push(name);
    }

    pub(super) fn close(&mut self) {
        if let Some(name) = self.open.pop() {
            let _ = writeln!(self.out, "{}</{name}>", "  ".repeat(self.open.len()));
        }
    }

    pub(super) fn text(&mut self, name: &str, value: impl std::fmt::Display) {
        let value = value.to_string();
        let value = quick_xml::escape::escape(value.as_str());
        let _ = writeln!(
            self.out,
            "{}<{name}>{value}</{name}>",
            "  ".repeat(self.open.len())
        );
    }

    pub(super) fn some(&mut self, name: &str, value: Option<impl std::fmt::Display>) {
        if let Some(value) = value {
            self.text(name, value);
        }
    }

    pub(super) fn finish(mut self) -> Vec<u8> {
        while !self.open.is_empty() {
            self.close();
        }
        self.out.into_bytes()
    }
}

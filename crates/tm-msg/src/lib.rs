//! Translatable messages: every user-facing text from the core is a message key plus parameters,
//! translated in the UI.
//!
//! The core never produces finished sentences. It returns a [`Message`] such as
//! `core.info { version: "0.1.0" }`, and the UI looks the key up in `data/i18n/<lang>.json`.
//! Keys must be written as string literals in `Message::new("...")` calls: the UI test suite
//! scans the Rust sources for them and fails if a key is missing in either language.

use serde::Serialize;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// A translatable message: an i18n key plus named parameters for interpolation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Message {
    pub key: Cow<'static, str>,
    pub params: BTreeMap<String, Param>,
}

/// A message parameter. The UI formats each kind for the current language.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum Param {
    /// A number, formatted with the language's decimal and grouping separators.
    Num(f64),
    /// Verbatim text that is not translated (names, versions, OSM ids).
    Text(String),
    /// Another i18n key, translated before insertion (e.g. a road class name).
    Key(String),
}

impl Message {
    pub fn new(key: &'static str) -> Self {
        Self {
            key: Cow::Borrowed(key),
            params: BTreeMap::new(),
        }
    }

    pub fn num(mut self, name: &str, value: f64) -> Self {
        self.params.insert(name.to_owned(), Param::Num(value));
        self
    }

    pub fn text(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.insert(name.to_owned(), Param::Text(value.into()));
        self
    }

    pub fn key(mut self, name: &str, value: impl Into<String>) -> Self {
        self.params.insert(name.to_owned(), Param::Key(value.into()));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_to_the_shape_the_ui_expects() {
        let msg = Message::new("test.example")
            .num("flow", 1234.5)
            .text("version", "0.1.0")
            .key("class", "roadClass.GP");
        let json = serde_json::to_value(&msg).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "key": "test.example",
                "params": {
                    "class": { "type": "key", "value": "roadClass.GP" },
                    "flow": { "type": "num", "value": 1234.5 },
                    "version": { "type": "text", "value": "0.1.0" }
                }
            })
        );
    }
}

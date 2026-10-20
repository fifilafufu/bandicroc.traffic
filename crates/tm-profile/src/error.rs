//! Profile errors as translatable messages that name the file and the broken field.

use serde_json::error::Category;
use std::fmt;
use tm_msg::Message;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileError {
    pub message: Message,
}

impl ProfileError {
    pub(crate) fn new(key: &'static str, file: &str, field: String) -> Self {
        Self { message: Message::new(key).text("file", file).text("field", field) }
    }

    pub(crate) fn with_text(mut self, name: &str, value: &str) -> Self {
        self.message = self.message.text(name, value);
        self
    }

    /// The message key, e.g. "profile.error.missingField" (handy in tests).
    pub fn key(&self) -> &str {
        &self.message.key
    }

    /// The field path in the message, e.g. "roadClasses[2].bpr".
    pub fn field(&self) -> Option<&str> {
        match self.message.params.get("field") {
            Some(tm_msg::Param::Text(f)) => Some(f),
            _ => None,
        }
    }
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.message.key, self.message.params)
    }
}

impl std::error::Error for ProfileError {}

/// Turns a serde error into a specific message. serde only gives English text, so the cases
/// a person editing the file is likely to cause are recognised and given their own keys.
pub(crate) fn from_serde(err: serde_path_to_error::Error<serde_json::Error>, file: &str) -> ProfileError {
    let path = err.path().to_string();
    let inner = err.into_inner();
    let line = inner.line() as f64;
    let column = inner.column() as f64;
    match inner.classify() {
        Category::Syntax | Category::Eof => ProfileError {
            message: Message::new("profile.error.syntax").text("file", file).num("line", line).num("column", column),
        },
        Category::Io => ProfileError { message: Message::new("profile.error.io").text("file", file) },
        Category::Data => {
            let text = inner.to_string();
            let backticked = text.split('`').nth(1).unwrap_or_default().to_owned();
            let join = |base: &str, name: &str| {
                if base == "." || base.is_empty() { name.to_owned() } else { format!("{base}.{name}") }
            };
            if text.starts_with("missing field") {
                ProfileError::new("profile.error.missingField", file, join(&path, &backticked))
            } else if text.starts_with("unknown field") {
                // Unlike a missing field, the path already ends at the unknown field itself.
                ProfileError::new("profile.error.unknownField", file, path)
            } else if text.starts_with("unknown variant") {
                ProfileError::new("profile.error.unknownValue", file, path).with_text("value", &backticked)
            } else {
                ProfileError::new("profile.error.invalidValue", file, path)
            }
        }
    }
}

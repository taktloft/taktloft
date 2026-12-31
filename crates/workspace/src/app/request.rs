// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! A command's arguments, its answer and its failures, and how each host words them.

use serde_json::{Map, Value};

/// A command's arguments: named values (JSON from the desktop app's IPC, the query of a
/// devserver request), and raw bytes (an edit command, a selection, an uploaded file).
///
/// The getters take what either host sends: a number as a number or as text, a flag as a
/// boolean, a number (`0`, `1`) or text. A missing argument and `null` are the same.
pub struct Request<'a> {
    args: &'a Map<String, Value>,
    body: &'a [u8],
}

impl<'a> Request<'a> {
    pub fn new(args: &'a Map<String, Value>, body: &'a [u8]) -> Request<'a> {
        Request { args, body }
    }

    fn value(&self, name: &str) -> Option<&'a Value> {
        self.args.get(name).filter(|v| !v.is_null())
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        number(self.value(name)?)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        match self.value(name)? {
            Value::String(text) => Some(text.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        self.value(name).and_then(truth)
    }

    /// A yes or no that [`Request::grouped`] finds.
    pub fn grouped_flag(&self, group: &str, name: &str) -> Option<bool> {
        self.grouped(group, name).and_then(truth)
    }

    /// An argument inside the object argument `group` (the desktop app sends the amp's knobs
    /// and the export's options that way), else at the top (the devserver's query).
    pub fn grouped(&self, group: &str, name: &str) -> Option<&'a Value> {
        self.value(group)
            .and_then(|g| g.get(name))
            .filter(|v| !v.is_null())
            .or_else(|| self.value(name))
    }

    /// A list of numbers: an array, or text separated by commas.
    pub fn numbers(&self, name: &str) -> Option<Vec<usize>> {
        match self.value(name)? {
            Value::Array(items) => Some(
                items
                    .iter()
                    .filter_map(number)
                    .map(|n| n as usize)
                    .collect(),
            ),
            Value::String(list) => Some(
                list.split(',')
                    .filter_map(|t| t.trim().parse().ok())
                    .collect(),
            ),
            _ => None,
        }
    }

    /// A JSON request as text: the argument `name` (the desktop app), else the body (the
    /// devserver).
    pub fn json_text(&self, name: &str) -> String {
        match self.value(name) {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => String::from_utf8_lossy(self.body).into_owned(),
        }
    }

    pub fn body(&self) -> &'a [u8] {
        self.body
    }
}

/// A number, also given as text or as a flag.
pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// A command's answer.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// Nothing (HTTP 204; `null` over IPC).
    Empty,
    /// One of the engine's binary messages (raw bytes over IPC too).
    Bytes(Vec<u8>),
    /// JSON text. Over IPC the UI gets it as a string and parses it itself.
    JsonText(String),
    /// A value. Over IPC the UI gets the value itself.
    Value(Value),
}

impl Reply {
    /// The body of an HTTP answer: its content type and bytes (none for 204).
    pub fn http(self) -> (u16, &'static str, Vec<u8>) {
        match self {
            Reply::Empty => (204, "text/plain", Vec::new()),
            Reply::Bytes(bytes) => (200, "application/octet-stream", bytes),
            Reply::JsonText(text) => (200, "application/json", text.into_bytes()),
            Reply::Value(value) => (200, "application/json", value.to_string().into_bytes()),
        }
    }
}

/// Why a song couldn't be opened. `kind` is `unreadable` (the file can't be read),
/// `unsupported` (not a Guitar Pro file Taktloft can import) or `newer` (made by a newer
/// version); the UI words the message.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct OpenError {
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
}

/// Why a command failed.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The request makes no sense (HTTP 400; a text error over IPC).
    Invalid(String),
    /// The editor panels' API refused a change (HTTP 422; over IPC its JSON as text):
    /// `{"problem": code, "detail": text}`.
    Refused { problem: u32, detail: String },
    /// No such song, insert or file (HTTP 404).
    NotFound(String),
    /// The song has unsaved changes and the request didn't say to discard them (HTTP 409
    /// `{"kind":"unsaved"}`; `"unsaved"` over IPC).
    Unsaved,
    /// Something else is running (an export; HTTP 409).
    Busy(String),
    /// A song couldn't be opened (HTTP 422 with the error; the error itself over IPC).
    Open(OpenError),
    /// Saving failed (HTTP 422 `{"detail"}`).
    Save(String),
    /// The song has no file yet and the request no name (only from a host without a save
    /// dialog; HTTP 409 `{"needsName":true,"suggest"}`).
    NeedsName(String),
    /// Anything else (HTTP 500).
    Internal(String),
}

impl Failure {
    /// The error of an IPC command.
    pub fn ipc(self) -> Value {
        match self {
            Failure::Refused { problem, detail } => Value::String(
                serde_json::json!({ "problem": problem, "detail": detail }).to_string(),
            ),
            Failure::Unsaved => Value::String("unsaved".into()),
            Failure::Open(error) => serde_json::to_value(error).unwrap_or_default(),
            Failure::Invalid(text)
            | Failure::NotFound(text)
            | Failure::Busy(text)
            | Failure::Save(text)
            | Failure::NeedsName(text)
            | Failure::Internal(text) => Value::String(text),
        }
    }

    /// The HTTP status, content type and body.
    pub fn http(self) -> (u16, &'static str, Vec<u8>) {
        let json =
            |status, value: Value| (status, "application/json", value.to_string().into_bytes());
        let text = |status, text: String| (status, "text/plain", text.into_bytes());
        match self {
            Failure::Invalid(message) => text(400, message),
            Failure::Refused { problem, detail } => json(
                422,
                serde_json::json!({ "problem": problem, "detail": detail }),
            ),
            Failure::NotFound(message) => text(404, message),
            Failure::Unsaved => json(409, serde_json::json!({ "kind": "unsaved", "detail": "" })),
            Failure::Busy(message) => text(409, message),
            Failure::Open(error) => json(422, serde_json::to_value(error).unwrap_or_default()),
            Failure::Save(detail) => json(422, serde_json::json!({ "detail": detail })),
            Failure::NeedsName(suggest) => json(
                409,
                serde_json::json!({ "needsName": true, "suggest": suggest }),
            ),
            Failure::Internal(message) => text(500, message),
        }
    }
}

impl From<engine::Error> for Failure {
    /// A refusal of the editor panels' API keeps its code; anything else is a bad request.
    fn from(error: engine::Error) -> Failure {
        match error {
            engine::Error::Rejected(problem, detail) => Failure::Refused {
                problem: problem as u32,
                detail,
            },
            other => Failure::Invalid(other.to_string()),
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Failure {
        Failure::Invalid(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Failure {
        Failure::Invalid(message.to_string())
    }
}

/// Yes or no, as the desktop app (JSON) or the devserver (text) sends it.
fn truth(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_f64().map(|v| v != 0.0),
        Value::String(s) => Some(!matches!(s.as_str(), "" | "0" | "false")),
        _ => None,
    }
}

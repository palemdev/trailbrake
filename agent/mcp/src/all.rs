//! The protocol between the agent's program and the player's agent: the Model Context Protocol, with tools and nothing else.
//!
//! One message is one line. `Server::answer` takes any line and gives the line to write back, if there is one. The revision
//! of 2026-07-28 has no greeting, and says its version in each request. Older agents begin with `initialize`, and go on without
//! that. Claude Code tries the new way first and falls back to the old one, so both are answered at any time.

#[cfg(test)]
mod tests;

use json::Json;

pub const REVISION: &str = "2026-07-28";
/// Those with a greeting, the newest first. For a server with tools alone they are all the same,
/// but for several messages in one, which only 2025-03-26 has. Hardly any app sends those, and they are refused.
const OLDER: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_FIELD: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER_FIELD: &str = "io.modelcontextprotocol/serverInfo";
/// The tools stay as they are for as long as the program runs, in ms.
const FRESH: f64 = 3_600_000.0;

/// 2^53
const LARGEST_ID: f64 = 9_007_199_254_740_992.0;

const NO_JSON: i32 = -32700;
const NO_REQUEST: i32 = -32600;
const NO_METHOD: i32 = -32601;
const WRONG_PARAMETERS: i32 = -32602;
const OTHER_REVISION: i32 = -32022;

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    /// For the agent: what it is for, and when to use it.
    pub description: &'static str,
    /// Of its arguments, as JSON Schema.
    pub schema: Json,
    /// It changes nothing.
    pub is_reading: bool,
}

pub trait Tools {
    fn list(&self) -> Vec<Tool>;
    /// `name` is one of the list, and `arguments` an object. The words are for the agent, also those of a failure.
    fn call(&mut self, name: &str, arguments: &Json) -> Result<String, String>;
}

pub struct Server {
    pub name: &'static str,
    pub version: String,
    /// How to use all of it, for the agent.
    pub instructions: &'static str,
}

struct Failure {
    code: i32,
    message: String,
    data: Option<Json>,
}

fn failure(code: i32, message: &str) -> Failure {
    Failure { code, message: String::from(message), data: None }
}

impl Server {
    /// What to write back, without the end of the line. `None` if nobody waits for an answer.
    pub fn answer(&self, line: &str, tools: &mut impl Tools) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        let message = match json::read(line) {
            Ok(message) => message,
            Err(error) => {
                let failure = failure(NO_JSON, &format!("This is no JSON: {} at byte {}", error.message, error.at));
                return Some(reply(Json::Null, Err(failure)));
            }
        };
        let id = match message.get("id") {
            Some(id @ Json::Text(_)) => Some(id.clone()),
            // A larger one wouldn't come back as it was, and nobody would know the answer as theirs.
            Some(id @ Json::Number(number)) if number.abs() < LARGEST_ID => Some(id.clone()),
            _ => None,
        };
        let Some(method) = message.get("method").and_then(|method| method.words()) else {
            // An answer to something. This never asks anything, so there is nothing to do with it.
            if message.get("result").is_some() || message.get("error").is_some() {
                return None;
            }
            return Some(reply(id.unwrap_or(Json::Null), Err(failure(NO_REQUEST, "This is no request."))));
        };
        // Without a number it is only news, such as that something is cancelled.
        if message.get("id").is_none() {
            return None;
        }
        let Some(id) = id else { return Some(reply(Json::Null, Err(failure(NO_REQUEST, "The id has to be a text, or a number below 2^53.")))) };
        let nothing = Json::Object(Vec::new());
        Some(reply(id, self.result(method, message.get("params").unwrap_or(&nothing), tools)))
    }

    fn result(&self, method: &str, parameters: &Json, tools: &mut impl Tools) -> Result<Json, Failure> {
        let revision = parameters.get("_meta").and_then(|meta| meta.get(VERSION_FIELD));
        let is_new = revision.is_some() || method == "server/discover";
        if let Some(revision) = revision.filter(|revision| revision.words() != Some(REVISION)) {
            let data = Json::object(vec![("supported", Json::List(vec![Json::of(REVISION)])), ("requested", revision.clone())]);
            return Err(Failure { data: Some(data), ..failure(OTHER_REVISION, "Unsupported protocol version") });
        }
        let info = || Json::object(vec![("name", Json::of(self.name)), ("version", Json::of(&self.version))]);
        let capabilities = || Json::object(vec![("tools", Json::Object(Vec::new()))]);
        let mut fields = match method {
            "initialize" => {
                let wanted = parameters.get("protocolVersion").and_then(|version| version.words());
                let version = OLDER.into_iter().find(|version| Some(*version) == wanted).unwrap_or(OLDER[0]);
                vec![
                    ("protocolVersion", Json::of(version)),
                    ("capabilities", capabilities()),
                    ("serverInfo", info()),
                    ("instructions", Json::of(self.instructions)),
                ]
            }
            "ping" => Vec::new(),
            "server/discover" => vec![
                ("supportedVersions", Json::List(vec![Json::of(REVISION)])),
                ("capabilities", capabilities()),
                ("_meta", Json::object(vec![(SERVER_FIELD, info())])),
                ("instructions", Json::of(self.instructions)),
            ],
            "tools/list" => vec![("tools", Json::List(tools.list().into_iter().map(described).collect()))],
            "tools/call" => called(parameters, tools)?,
            _ => return Err(failure(NO_METHOD, &format!("There is no method {method}."))),
        };
        if is_new {
            fields.push(("resultType", Json::of("complete")));
            if method != "tools/call" {
                fields.push(("ttlMs", Json::Number(FRESH)));
                fields.push(("cacheScope", Json::of("public")));
            }
        }
        Ok(Json::object(fields))
    }
}

fn described(tool: Tool) -> Json {
    // It works on the player's own files and nothing else.
    let hints = vec![("readOnlyHint", Json::Bool(tool.is_reading)), ("destructiveHint", Json::Bool(false)), ("openWorldHint", Json::Bool(false))];
    Json::object(vec![
        ("name", Json::of(tool.name)),
        ("title", Json::of(tool.title)),
        ("description", Json::of(tool.description)),
        ("inputSchema", tool.schema),
        ("annotations", Json::object(hints)),
    ])
}

fn called(parameters: &Json, tools: &mut impl Tools) -> Result<Vec<(&'static str, Json)>, Failure> {
    let Some(name) = parameters.get("name").and_then(|name| name.words()) else {
        return Err(failure(WRONG_PARAMETERS, "`name` has to be the name of a tool."));
    };
    if !tools.list().iter().any(|tool| tool.name == name) {
        return Err(failure(WRONG_PARAMETERS, &format!("Unknown tool: {name}")));
    }
    let nothing = Json::Object(Vec::new());
    let arguments = match parameters.get("arguments") {
        None | Some(Json::Null) => &nothing,
        Some(arguments @ Json::Object(_)) => arguments,
        Some(_) => return Err(failure(WRONG_PARAMETERS, "`arguments` has to be an object.")),
    };
    let (words, is_error) = match tools.call(name, arguments) {
        Ok(words) => (words, false),
        Err(words) => (words, true),
    };
    let content = Json::object(vec![("type", Json::of("text")), ("text", Json::Text(words))]);
    Ok(vec![("content", Json::List(vec![content])), ("isError", Json::Bool(is_error))])
}

fn reply(id: Json, result: Result<Json, Failure>) -> String {
    let what = match result {
        Ok(result) => ("result", result),
        Err(Failure { code, message, data }) => {
            let mut fields = vec![("code", Json::Number(f64::from(code))), ("message", Json::Text(message))];
            if let Some(data) = data {
                fields.push(("data", data));
            }
            ("error", Json::object(fields))
        }
    };
    Json::object(vec![("jsonrpc", Json::of("2.0")), ("id", id), what]).text()
}

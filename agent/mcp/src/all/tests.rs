use super::*;

struct Echo;

impl Tools for Echo {
    fn list(&self) -> Vec<Tool> {
        vec![Tool { name: "echo", title: "Echo", description: "Says it again.", schema: Json::object(vec![("type", Json::of("object"))]), is_reading: true }]
    }

    fn call(&mut self, _: &str, arguments: &Json) -> Result<String, String> {
        arguments.get("say").and_then(|say| say.words()).map(String::from).ok_or(String::from("nothing\nto say"))
    }
}

fn asked(line: &str) -> Option<Json> {
    let server = Server { name: "Test", version: String::from("1"), instructions: "Try it." };
    let answer = server.answer(line, &mut Echo)?;
    assert!(!answer.contains('\n'), "{answer}");
    Some(json::read(&answer).unwrap())
}

fn at<'j>(json: &'j Json, path: &str) -> &'j Json {
    path.split(' ').fold(json, |json, name| match json {
        Json::List(items) => &items[name.parse::<usize>().unwrap()],
        _ => json.get(name).unwrap_or(&Json::Null),
    })
}

/// As Claude Code 2.1 asks, which tries the new way first.
#[test]
fn a_new_agent_is_answered() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let found = asked(&format!(r#"{{"jsonrpc":"2.0","id":"probe-1","method":"server/discover","params":{{{meta}}}}}"#)).unwrap();
    assert_eq!(at(&found, "id"), &Json::of("probe-1"));
    assert_eq!(at(&found, "result supportedVersions 0"), &Json::of("2026-07-28"));
    assert_eq!(at(&found, "result resultType"), &Json::of("complete"));
    assert_eq!(at(&found, "result cacheScope"), &Json::of("public"));
    assert_eq!(at(&found, "result _meta io.modelcontextprotocol/serverInfo name"), &Json::of("Test"));
    let list = asked(&format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{{meta}}}}}"#)).unwrap();
    assert_eq!(at(&list, "result tools 0 name"), &Json::of("echo"));
    assert!(at(&list, "result ttlMs").number().unwrap() > 0.0);
    let call = format!(r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"echo","arguments":{{"say":"a\nb"}},{meta}}}}}"#);
    let call = asked(&call).unwrap();
    assert_eq!(at(&call, "result content 0 text"), &Json::of("a\nb"));
    assert_eq!((at(&call, "result isError"), at(&call, "result resultType")), (&Json::Bool(false), &Json::of("complete")));
    let other = asked(&format!(r#"{{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{{{}}}}}"#, meta.replace("2026", "2031"))).unwrap();
    assert_eq!(at(&other, "error code"), &Json::Number(-32022.0));
    assert_eq!(at(&other, "error data supported 0"), &Json::of("2026-07-28"));
}

#[test]
fn an_older_agent_is_answered() {
    let begin = |version: &str| asked(&format!(r#"{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{{"protocolVersion":"{version}"}}}}"#)).unwrap();
    assert_eq!(at(&begin("2025-06-18"), "result protocolVersion"), &Json::of("2025-06-18"));
    // It offers its own, and the agent decides.
    assert_eq!(at(&begin("1999-01-01"), "result protocolVersion"), &Json::of("2025-11-25"));
    assert_eq!(asked(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#), None);
    let ping = asked(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#).unwrap();
    assert_eq!(at(&ping, "result"), &Json::Object(Vec::new()));
    let list = asked(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap();
    assert_eq!((at(&list, "result tools 0 name"), at(&list, "result resultType")), (&Json::of("echo"), &Json::Null));
}

#[test]
fn what_makes_no_sense_gets_its_error() {
    for (line, code) in [
        ("{", -32700.0),
        ("[]", -32600.0),
        ("{}", -32600.0),
        (r#"{"id":null,"method":"ping"}"#, -32600.0),
        (r#"{"id":{},"method":"ping"}"#, -32600.0),
        (r#"{"id":9007199254740993,"method":"ping"}"#, -32600.0),
        (r#"{"id":1,"method":"prompts/list"}"#, -32601.0),
        (r#"{"id":1,"method":"tools/call"}"#, -32602.0),
        (r#"{"id":1,"method":"tools/call","params":{"name":"rm"}}"#, -32602.0),
        (r#"{"id":1,"method":"tools/call","params":{"name":"echo","arguments":[1]}}"#, -32602.0),
    ] {
        assert_eq!(at(&asked(line).unwrap(), "error code"), &Json::Number(code), "{line}");
    }
    // What a tool can't do is for the agent to read, and no error of the protocol.
    let call = asked(r#"{"id":1,"method":"tools/call","params":{"name":"echo"}}"#).unwrap();
    assert_eq!((at(&call, "result isError"), at(&call, "result content 0 text")), (&Json::Bool(true), &Json::of("nothing\nto say")));
    for line in ["", "  \r", r#"{"id":1,"result":{}}"#, r#"{"method":"notifications/cancelled","params":{"requestId":1}}"#] {
        assert_eq!(asked(line), None, "{line}");
    }
}

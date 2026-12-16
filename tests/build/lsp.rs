//! Exchange literal LSP 3.17 messages with sr. Parse the reply header independently.

use super::{Scratch, exit_of, json::Json, pinned, reaped::Reaped};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    process::Stdio,
    sync::mpsc,
    time::Duration,
};

struct Server {
    child: Reaped,
    replies: mpsc::Receiver<String>,
}

impl Server {
    fn new(root: &Scratch) -> Self {
        let mut child = root
            .command(&["editor", "lsp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (sender, replies) = mpsc::sync_channel(8);
        std::thread::spawn(move || {
            let mut header = String::new();
            while output.read_line(&mut header).unwrap() != 0 {
                let n: usize = header
                    .strip_prefix("Content-Length: ")
                    .unwrap()
                    .strip_suffix("\r\n")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!(n <= 65536);
                header.clear();
                output.read_line(&mut header).unwrap();
                assert_eq!(header, "\r\n");
                header.clear();
                let mut body = vec![0; n];
                output.read_exact(&mut body).unwrap();
                if sender.send(String::from_utf8(body).unwrap()).is_err() {
                    break;
                }
            }
        });
        Self {
            child: Reaped(Some(child)),
            replies,
        }
    }

    fn send(&mut self, body: &str) {
        let input = self.child.0.as_mut().unwrap().stdin.as_mut().unwrap();
        write!(input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }

    fn receive(&self) -> String {
        self.replies.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    fn call(&mut self, method: &str, params: &str) -> Json {
        self.send(&format!(
            r#"{{"jsonrpc":"2.0","method":"{method}","id":"pull","params":{params}}}"#
        ));
        let body = self.receive();
        assert!(!body.contains(r#""error":{"#), "{body}");
        let reply = Json::parse(&body);
        assert_eq!(reply.get("id").text(), "pull");
        reply
    }

    fn notify(&mut self, method: &str, params: &str) {
        self.send(&format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{params}}}"#));
    }

    fn initialize(&mut self, encoding: &str) {
        let capabilities = if encoding == "utf-8" {
            r#"{"general":{"positionEncodings":["utf-8","utf-16"]}}"#
        } else {
            "{}"
        };
        let response = self.call(
            "initialize",
            &format!(r#"{{"processId":null,"rootUri":null,"capabilities":{capabilities}}}"#),
        );
        let caps = response.get("result").get("capabilities");
        assert_eq!(caps.get("positionEncoding").text(), encoding);
        assert_eq!(caps.get("textDocumentSync").get("change"), &Json::Number(2));
        assert_eq!(caps.get("completionProvider"), &Json::Null);
        self.notify("initialized", "{}");
    }

    fn close(mut self) {
        assert_eq!(self.call("shutdown", "null").get("result"), &Json::Null);
        self.notify("exit", "null");
        assert_eq!(exit_of(self.child.0.take().unwrap(), "sr editor lsp").code(), Some(0));
    }
}

fn uri(root: &Scratch, file: &str) -> String {
    let path = root
        .0
        .join(file)
        .display()
        .to_string()
        .replace('\\', "/")
        .replace(' ', "%20");
    format!("file:///{}", path.trim_start_matches('/'))
}

/// The crab takes four UTF-8 bytes and two UTF-16 units. A stale result must never clear or edit a newer draft.
/// The agent must see the saved file while the editor checks version 7 in a nested member.
#[test]
fn draft_and_saved_bytes_follow_the_negotiated_encoding() {
    let root = Scratch(super::scratch::Scratch::new("lsp").unwrap());
    root.write(
        "subrosa.toml",
        &format!(
            "[workspace]\nmembers=['nested']\n[toolchain]\nchannel='{}'\n",
            pinned::channel()
        ),
    );
    root.write("nested/subrosa.toml", "[package]\nname='member'\nedition='2024'\n");
    root.write(
        "subrosa.rules",
        "v1 workspace::handwritten_allow attribute allow => Explain the exception.\n",
    );
    let file = "nested/src/lib.rs";
    let saved = "/*🦀*/ fn f() {}\n";
    root.write(file, saved);
    let uri = uri(&root, file);
    let doc = format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#);
    for (encoding, start, end) in [("utf-16", 7, 26), ("utf-8", 9, 28)] {
        let mut server = Server::new(&root);
        server.initialize(encoding);
        server.notify("textDocument/didOpen",&format!(r#"{{"textDocument":{{"uri":"{uri}","languageId":"rust","version":7,"text":"/*🦀*/ #[allow(dead_code)] fn f() {{}}\n"}}}}"#));
        let first = server.call("textDocument/diagnostic", &doc);
        let report = first.get("result");
        let [item] = report.get("items").items() else {
            panic!("{first:?}")
        };
        assert_eq!(item.get("code").text(), "workspace::handwritten_allow");
        assert_eq!(item.get("severity"), &Json::Number(2));
        assert_eq!(item.get("range").get("start").get("character"), &Json::Number(start));
        assert_eq!(item.get("range").get("end").get("character"), &Json::Number(end));
        let data = item.get("data");
        assert_eq!(data.get("start"), &Json::Number(9));
        assert_eq!(data.get("end"), &Json::Number(28));
        assert_eq!(data.get("version"), &Json::Number(7));
        let previous = report.get("resultId").text();
        let pull = format!(r#"{{"textDocument":{{"uri":"{uri}"}},"previousResultId":"{previous}"}}"#);
        assert_eq!(
            server
                .call("textDocument/diagnostic", &pull)
                .get("result")
                .get("kind")
                .text(),
            "unchanged"
        );
        let (status, output) = root.sr_in(
            "agent",
            &[
                "query",
                "syntax",
                root.0.join(file).to_str().unwrap(),
                "--encoding",
                encoding,
            ],
        );
        assert_eq!(status, Some(0), "{output}");
        let agent = Json::parse(&output);
        assert_eq!(agent.get("member").text(), "nested");
        assert_eq!(agent.get("channel").text(), pinned::channel());
        assert_eq!(agent.get("project"), data.get("project"));
        assert_eq!(agent.get("result").get("items"), &Json::Array(vec![]));
        let format = server.call(
            "textDocument/formatting",
            &format!(r#"{{"textDocument":{{"uri":"{uri}"}},"options":{{"tabSize":4,"insertSpaces":true}}}}"#),
        );
        let edits = format.get("result").items();
        assert_eq!(edits.len(), 2);
        for (edit, at) in edits.iter().zip([start - 1, end]) {
            assert_eq!(edit.get("range").get("start").get("character"), &Json::Number(at));
            assert_eq!(edit.get("range").get("end").get("character"), &Json::Number(at + 1));
            assert_eq!(edit.get("newText").text(), "\n");
        }
        let stop = end + 1;
        server.notify("textDocument/didChange",&format!(r#"{{"textDocument":{{"uri":"{uri}","version":8}},"contentChanges":[{{"range":{{"start":{{"line":0,"character":{start}}},"end":{{"line":0,"character":{stop}}}}},"text":""}}]}}"#));
        let cleared = server.call("textDocument/diagnostic", &pull);
        assert_eq!(cleared.get("result").get("kind").text(), "full");
        assert_eq!(cleared.get("result").get("items"), &Json::Array(vec![]));
        let symbols = server.call("textDocument/documentSymbol", &doc);
        assert_eq!(symbols.get("result").items()[0].get("name").text(), "f");
        server.notify("textDocument/didClose", &doc);
        server.close();
        assert_eq!(fs::read_to_string(root.0.join(file)).unwrap(), saved);
    }
}

/// A malformed request must not consume the next frame. A closed draft cannot supply diagnostics to a new caller.
#[test]
fn rejects_invalid_messages_and_expired_documents() {
    let root = Scratch(super::scratch::Scratch::new("lsp-protocol").unwrap());
    let mut server = Server::new(&root);
    server.send("{");
    assert!(server.receive().contains(r#""code":-32700"#));
    server.send(r#"{"jsonrpc":"2.0","method":"textDocument/diagnostic","id":3}"#);
    assert!(server.receive().contains(r#""code":-32002"#));
    server.initialize("utf-16");
    server.send(r#"{"jsonrpc":"2.0","method":"textDocument/hover","id":7}"#);
    assert!(server.receive().contains(r#""code":-32601"#));
    server.send(r#"{"jsonrpc":"2.0","method":"textDocument/diagnostic","params":{"textDocument":{"uri":"file:///closed.rs"}},"id":9}"#);
    assert!(server.receive().contains(r#""code":-32801"#));
    server.close();
    for bytes in [
        b"Content-Length: 1\r\nContent-Length: 2\r\n\r\n{}".as_slice(),
        b"Content-Length: 4194305\r\n\r\n",
        b"Content-Length: 3\r\n\r\n{}",
    ] {
        assert_eq!(
            subrosa::format::json::frame(&mut &*bytes, 4194304).unwrap_err().kind(),
            if bytes.ends_with(b" 3\r\n\r\n{}") {
                std::io::ErrorKind::UnexpectedEof
            } else {
                std::io::ErrorKind::InvalidData
            }
        );
    }
}

/// A Cargo trial supplies grammar and item spans without import. A changed include site invalidates the same open bytes.
#[test]
fn trial_syntax_tracks_includes_and_multiline_ranges() {
    let root = Scratch(super::scratch::Scratch::new("lsp-trial").unwrap());
    let manifest = "[package]\nname='fixture'\nversion='0.1.0'\nedition='2024'\n";
    root.write("Cargo.toml", manifest);
    root.write("src/lib.rs", "fn a() -> Option<u8> { include!(\"value.rs\") }");
    // A function item is valid at a crate root. It cannot fill an expression include.
    root.write("src/value.rs", "fn a() {}");
    let (status, output) = root.sr_in("trial-reader", &["query", "syntax", "src/value.rs"]);
    assert_eq!(status, Some(0), "{output}");
    let direct = Json::parse(&output);
    assert_eq!(direct.get("trial"), &Json::Bool(true));
    assert_eq!(direct.get("grammar").text(), "expression");
    let error = &direct.get("result").get("items").items()[0];
    assert_eq!(error.get("message").text(), "expected expression");
    assert_eq!(error.get("data").get("end"), &Json::Number(2));
    let file = uri(&root, "src/value.rs");
    let doc = format!(r#"{{"textDocument":{{"uri":"{file}"}}}}"#);
    let mut server = Server::new(&root);
    server.initialize("utf-16");
    server.notify(
        "textDocument/didOpen",
        &format!(r#"{{"textDocument":{{"uri":"{file}","languageId":"rust","version":1,"text":"Some(1)"}}}}"#),
    );
    let clean = server.call("textDocument/diagnostic", &doc);
    assert_eq!(clean.get("result").get("items"), &Json::Array(vec![]));
    let id = clean.get("result").get("resultId").text();
    root.write("src/lib.rs", "fn a() {\r\n    42\r\n}\r\n");
    let changed = server.call(
        "textDocument/diagnostic",
        &format!(r#"{{"textDocument":{{"uri":"{file}"}},"previousResultId":"{id}"}}"#),
    );
    let result = changed.get("result");
    assert_eq!(result.get("kind").text(), "full");
    let first = &result.get("items").items()[0];
    assert_eq!(first.get("code").text(), "syntax");
    assert_eq!(first.get("message").text(), "expected item");
    assert_eq!(first.get("data").get("coverage").text(), "syntax");
    assert_eq!(first.get("data").get("start"), &Json::Number(0));
    assert_eq!(first.get("data").get("end"), &Json::Number(4));
    let uri = uri(&root, "src/lib.rs");
    let doc = format!(r#"{{"textDocument":{{"uri":"{uri}"}}}}"#);
    server.notify("textDocument/didOpen",&format!(r#"{{"textDocument":{{"uri":"{uri}","languageId":"rust","version":2,"text":"fn a() {{\r\n    42\r\n}}\r\n"}}}}"#));
    assert_eq!(
        server
            .call("textDocument/semanticTokens/full", &doc)
            .get("result")
            .get("data"),
        &Json::parse("[0,0,2,0,0,1,4,2,3,0]")
    );
    assert_eq!(
        server.call("textDocument/foldingRange", &doc).get("result"),
        &Json::parse(r#"[{"startLine":0,"endLine":2}]"#)
    );
    let selection = server.call(
        "textDocument/selectionRange",
        &format!(r#"{{"textDocument":{{"uri":"{uri}"}},"positions":[{{"line":1,"character":5}}]}}"#),
    );
    let [number] = selection.get("result").items() else {
        panic!("{selection:?}")
    };
    assert_eq!(
        number.get("range"),
        &Json::parse(r#"{"start":{"line":1,"character":4},"end":{"line":1,"character":6}}"#)
    );
    assert_eq!(
        number.get("parent").get("range"),
        &Json::parse(r#"{"start":{"line":0,"character":7},"end":{"line":2,"character":1}}"#)
    );
    server.close();
    assert_eq!(fs::read_to_string(root.0.join("Cargo.toml")).unwrap(), manifest);
    for path in ["subrosa.toml", "subrosa.lock", "Cargo.lock"] {
        assert!(!root.0.join(path).try_exists().unwrap(), "{path}");
    }
}

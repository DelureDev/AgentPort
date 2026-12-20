//! This test starts the real core. The core starts another copy of this test
//! executable as the fixture, independent of OS shells and scripting runtimes.
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn server() {
    assert!(std::env::var_os("AGENTPORT_MCP_TEST_SENTINEL").is_none());
    let mut initialized = false;
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result = match req["method"].as_str().unwrap() {
            "initialize" => {
                assert_eq!(req["params"]["protocolVersion"], "2025-11-25");
                json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"fixture","version":"1"}})
            }
            "notifications/initialized" => {
                initialized = true;
                continue;
            }
            "tools/list" if initialized => {
                json!({"tools":[{"name":"echo","inputSchema":{"type":"object"}}]})
            }
            "tools/call" if initialized => {
                assert_eq!(req["params"]["name"], "echo");
                json!({"content":[],"structuredContent":{"ok":true}})
            }
            _ => panic!("unexpected fixture request"),
        };
        println!(
            "{}",
            json!({"jsonrpc":"2.0","id":req["id"],"result":result})
        );
    }
}

async fn roundtrip() {
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_agentport-core"))
        .env("AGENTPORT_MCP_TEST_SENTINEL", "synthetic")
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut exchange = async |message: Value| {
        input
            .write_all(format!("{message}\n").as_bytes())
            .await
            .unwrap();
        let reply: Value =
            serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert!(reply.get("error").is_none(), "{reply}");
        reply
    };
    let init = exchange(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "appName":"AgentPort stdio test","protocol":1,"profile":uuid::Uuid::new_v4().to_string()}}),
    )
    .await;
    assert_eq!(init["result"]["capabilities"]["mcp"], true);
    let list = exchange(json!({"jsonrpc":"2.0","id":2,"method":"configure","params":{
        "mcpServers":{"fixture":{"command":std::env::current_exe().unwrap(),"args":["--fixture"]}}}})).await;
    assert_eq!(list["result"]["tools"][0]["name"], "fixture.echo");
    let approval = exchange(json!({"jsonrpc":"2.0","id":3,"method":"callTool","params":{"name":"fixture.echo","arguments":{}}})).await;
    assert_eq!(approval["method"], "approve");
    assert_eq!(approval["params"]["requestId"], 3);
    let result = exchange(json!({"jsonrpc":"2.0","id":approval["id"],"result":true})).await;
    assert_eq!(result["id"], 3);
    assert_eq!(result["result"]["structuredContent"]["ok"], true);
    drop(input);
    assert!(child.wait().await.unwrap().success());
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--fixture")
    {
        server();
        return;
    }
    tokio::time::timeout(std::time::Duration::from_secs(15), roundtrip())
        .await
        .unwrap();
    println!("PASS native MCP stdio handshake, isolated environment, approval and call");
}

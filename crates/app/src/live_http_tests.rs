use super::*;

fn post(server: &Server, host: &str, headers: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(server.address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(stream, "POST /mcp HTTP/1.1\r\nHost: {host}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn local_listener_requires_token_exact_host_and_no_origin() {
    let server = Server::start().unwrap();
    assert_eq!(server.address.ip(), Ipv4Addr::LOCALHOST);
    let host = server.address.to_string();
    let auth = format!("Authorization: Bearer {}\r\n", server.token);
    let initialize = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}"#;
    assert!(post(&server, &host, "", initialize).starts_with("HTTP/1.1 401"));
    assert!(post(&server, "other.test", &auth, initialize).starts_with("HTTP/1.1 403"));
    assert!(post(
        &server,
        &host,
        &format!("{auth}Origin: https://example.invalid\r\n"),
        initialize
    )
    .starts_with("HTTP/1.1 403"));
    assert!(post(
        &server,
        &host,
        &format!("{auth}MCP-Protocol-Version: 2024-11-05\r\n"),
        initialize
    )
    .starts_with("HTTP/1.1 400"));
    let reply = post(&server, &host, &auth, initialize);
    assert!(reply.starts_with("HTTP/1.1 200"));
    assert!(reply.contains(r#""protocolVersion":"2025-11-25""#));
    assert!(!reply.contains("Access-Control-Allow-Origin"));
    assert!(!reply.contains(&server.token));
    assert!(post(
        &server,
        &host,
        &auth,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    )
    .starts_with("HTTP/1.1 202"));
}

#[test]
fn only_two_scoped_tools_and_strict_load_arguments() {
    let list = rpc(br#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#, |_| {
        panic!("dispatched list")
    })
    .unwrap();
    let tools = list["result"]["tools"].as_array().unwrap();
    let names = tools
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(names, ["deck_state", "deck_load"]);
    let call = |name, arguments| {
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":name,"arguments":arguments}}).to_string()
    };
    for (name, args) in [
        ("deck_load", json!({"deck":0,"track_id":25})),
        ("deck_load", json!({"deck":2,"path":"synthetic.wav"})),
        ("deck_load", json!({"deck":2,"track_id":25,"override":true})),
        ("deck_state", json!({"path":"synthetic.wav"})),
        ("score_start", json!({})),
        ("score_cancel", json!({})),
        ("play", json!({"deck":1})),
    ] {
        let reply = rpc(call(name, args).as_bytes(), |_| {
            panic!("invalid tool dispatched")
        })
        .unwrap();
        assert_eq!(reply["error"]["code"], -32602);
    }
    let reply = rpc(
        call("deck_load", json!({"deck":2,"track_id":25})).as_bytes(),
        |action| {
            assert!(matches!(
                action,
                Action::Load {
                    deck: 1,
                    track_id: 25
                }
            ));
            Ok(json!({"status":"pending"}))
        },
    )
    .unwrap();
    assert_eq!(reply["result"]["structuredContent"]["status"], "pending");
}

#[test]
fn invalid_rpc_id_or_notification_never_dispatch_mutation() {
    for id in [json!(null), json!([]), json!({}), json!(true)] {
        let call = json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"deck_load","arguments":{"deck":2,"track_id":25}}}).to_string();
        assert_eq!(
            rpc(call.as_bytes(), |_| panic!("invalid id dispatched")).unwrap()["error"]["code"],
            -32600
        );
    }
    let notification = br#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"deck_load","arguments":{"deck":2,"track_id":25}}}"#;
    assert!(rpc(notification, |_| panic!("notification dispatched")).is_none());
}

#[test]
fn fragmented_unauthorized_body_is_rejected_without_dispatch() {
    let server = Server::start().unwrap();
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"deck_state","arguments":{}}}"#;
    for (headers, status) in [
        (String::new(), "401"),
        (
            format!(
                "Authorization: Bearer {}\r\nOrigin: https://example.invalid\r\n",
                server.token
            ),
            "403",
        ),
    ] {
        let mut s = TcpStream::connect(server.address).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(120)))
            .unwrap();
        write!(s,"POST /mcp HTTP/1.1\r\nHost: {}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",server.address,body.len()).unwrap();
        let mut byte = [0u8; 1];
        assert!(
            matches!(s.read(&mut byte),Err(ref e) if matches!(e.kind(),io::ErrorKind::TimedOut|io::ErrorKind::WouldBlock))
        );
        s.write_all(body.as_bytes()).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut reply = String::new();
        s.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with(&format!("HTTP/1.1 {status}")));
        assert!(server.requests.try_recv().is_err());
    }
}

#[test]
fn dropped_listener_rejects_later_requests_and_authentication_rotation() {
    let server = Server::start().unwrap();
    let address = server.address;
    let old_token = server.token.clone();
    drop(server);
    let deadline = Instant::now() + Duration::from_secs(3);
    while TcpStream::connect(address).is_ok() {
        assert!(Instant::now() < deadline, "listener did not close");
        std::thread::sleep(Duration::from_millis(20));
    }
    let next = Server::start().unwrap();
    assert_ne!(next.token, old_token);
    let reply = post(
        &next,
        &next.address.to_string(),
        &format!("Authorization: Bearer {old_token}\r\n"),
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
    );
    assert!(reply.starts_with("HTTP/1.1 401"));
}

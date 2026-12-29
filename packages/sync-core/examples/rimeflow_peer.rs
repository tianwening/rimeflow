use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rimeflow_protocol::{
    ClipboardContentType, ClipboardPayload, Envelope, MessageKind, Platform, PROTOCOL_VERSION,
};
use rimeflow_sync_core::{
    confirm_invite, create_invite, generate_identity, issue_member_cert, open_envelope,
    seal_envelope, IdentityKeys, PeerPublic, SealParams,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    server: String,
    identity: Option<IdentityKeys>,
    token: String,
    group_id: String,
    peers: Vec<PeerPublic>,
    cursor: u64,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn request(
    server: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> Result<(u16, Value), String> {
    let host_port = server
        .strip_prefix("http://")
        .ok_or("only http:// servers are supported by the test peer")?
        .trim_end_matches('/');
    let address = format!("{host_port}:80");
    let address = if host_port.contains(':') {
        host_port.to_owned()
    } else {
        address
    };
    let socket_addr = address
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or("cannot resolve server address")?;
    let mut stream = TcpStream::connect(socket_addr).map_err(|error| error.to_string())?;
    let body_bytes = match body {
        Some(value) => serde_json::to_vec(value).map_err(|error| error.to_string())?,
        None => Vec::new(),
    };
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\nAccept: application/json\r\n"
    );
    if let Some(token) = token {
        head.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    if body.is_some() {
        head.push_str("Content-Type: application/json\r\n");
        head.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .map_err(|error| error.to_string())?;
    if !body_bytes.is_empty() {
        stream
            .write_all(&body_bytes)
            .map_err(|error| error.to_string())?;
    }
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&response);
    let (headers, body_text) = text
        .split_once("\r\n\r\n")
        .ok_or("malformed HTTP response")?;
    let status = headers
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or("malformed HTTP status")?;
    let value: Value = serde_json::from_str(body_text).unwrap_or_else(|_| json!({}));
    Ok((status, value))
}

fn require_ok(status: u16, value: &Value) -> Result<(), String> {
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(format!("HTTP {status}: {value}"))
    }
}

fn load_state(path: &PathBuf) -> Result<State, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

fn save_state(path: &PathBuf, state: &State) -> Result<(), String> {
    let text = serde_json::to_string_pretty(state).map_err(|error| error.to_string())?;
    fs::write(path, text).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn refresh_peers(state: &mut State) -> Result<Vec<Value>, String> {
    let (status, body) = request(
        &state.server,
        "GET",
        "/api/v1/devices",
        Some(&state.token),
        None,
    )?;
    require_ok(status, &body)?;
    let devices = body
        .get("devices")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    state.peers = devices
        .iter()
        .filter_map(|device| {
            Some(PeerPublic {
                device_id: device.get("device_id")?.as_str()?.to_owned(),
                ed25519_public_key: device.get("ed25519_public_key")?.as_str()?.to_owned(),
                x25519_public_key: device.get("x25519_public_key")?.as_str()?.to_owned(),
            })
        })
        .collect();
    Ok(devices)
}

fn identity(state: &State) -> Result<&IdentityKeys, String> {
    state
        .identity
        .as_ref()
        .ok_or_else(|| "state has no identity; run register first".to_owned())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut state_path = PathBuf::from("./rimeflow-peer-state.json");
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--state" {
            index += 1;
            state_path = PathBuf::from(args.get(index).ok_or("--state requires a path")?);
            index += 1;
        } else {
            break;
        }
    }
    let command = args.get(index).ok_or("missing command")?.as_str();
    let rest: Vec<&String> = args.iter().skip(index + 1).collect();

    match command {
        "register" => {
            let name = rest
                .first()
                .map(|value| value.as_str())
                .unwrap_or("CLI Peer");
            let platform = rest
                .get(1)
                .and_then(|value| Platform::parse(value))
                .unwrap_or(Platform::Macos);
            let server = rest
                .get(2)
                .map(|value| value.as_str())
                .unwrap_or("http://127.0.0.1:8787")
                .trim_end_matches('/')
                .to_owned();
            let keys = generate_identity(name, platform).map_err(|error| error.to_string())?;
            let body = json!({
                "device_id": keys.device_id,
                "display_name": keys.display_name,
                "platform": keys.platform,
                "ed25519_public_key": keys.ed25519_public_key,
                "x25519_public_key": keys.x25519_public_key,
            });
            let (status, value) = request(
                &server,
                "POST",
                "/api/v1/devices/register",
                None,
                Some(&body),
            )?;
            require_ok(status, &value)?;
            let mut state = State {
                server,
                identity: Some(keys),
                token: value
                    .get("token")
                    .and_then(Value::as_str)
                    .ok_or("missing token")?
                    .to_owned(),
                group_id: value
                    .get("group_id")
                    .and_then(Value::as_str)
                    .ok_or("missing group_id")?
                    .to_owned(),
                peers: Vec::new(),
                cursor: 0,
            };
            refresh_peers(&mut state)?;
            save_state(&state_path, &state)?;
            println!(
                "{}",
                json!({
                    "device_id": identity(&state)?.device_id,
                    "group_id": state.group_id,
                    "state": state_path,
                })
            );
        }
        "invite" => {
            let state = load_state(&state_path)?;
            let keys = identity(&state)?;
            let bundle = create_invite(keys, now_ms(), 0).map_err(|error| error.to_string())?;
            let body = json!({
                "invite_id": bundle.invite_id,
                "invite_hash": bundle.invite_hash,
                "invite_payload": bundle.invite_payload,
                "expires_at": bundle.expires_at_unix_ms,
            });
            let (status, value) = request(
                &state.server,
                "POST",
                "/api/v1/pairing/invites",
                Some(&state.token),
                Some(&body),
            )?;
            require_ok(status, &value)?;
            println!(
                "{}",
                json!({
                    "invite_id": bundle.invite_id,
                    "invite_secret": bundle.invite_secret,
                    "invite_payload": bundle.invite_payload,
                    "expires_at_unix_ms": bundle.expires_at_unix_ms,
                })
            );
        }
        "serve-pair" => {
            let invite_id = rest
                .first()
                .ok_or("serve-pair requires invite_id")?
                .as_str();
            let timeout = rest
                .get(1)
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(180);
            let mut state = load_state(&state_path)?;
            let keys = identity(&state)?.clone();
            let started = std::time::Instant::now();
            loop {
                if started.elapsed() > Duration::from_secs(timeout) {
                    return Err("timed out waiting for a pairing request".to_owned());
                }
                let path = format!("/api/v1/pairing/requests?invite_id={invite_id}");
                let (status, value) =
                    request(&state.server, "GET", &path, Some(&state.token), None)?;
                require_ok(status, &value)?;
                let requests = value
                    .get("requests")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if let Some(first) = requests.first() {
                    let request_id = first
                        .get("request_id")
                        .and_then(Value::as_str)
                        .ok_or("missing request_id")?;
                    let joiner_device_id = first
                        .get("device_id")
                        .and_then(Value::as_str)
                        .ok_or("missing device_id")?;
                    let join_payload = first
                        .get("join_payload")
                        .and_then(Value::as_str)
                        .ok_or("missing join_payload")?;
                    let confirm_payload =
                        confirm_invite(&keys, invite_id, &state.group_id, join_payload, now_ms())
                            .map_err(|error| error.to_string())?;
                    let join: rimeflow_protocol::PairingJoinPayload =
                        serde_json::from_str(join_payload).map_err(|error| error.to_string())?;
                    let member_cert = issue_member_cert(
                        &keys,
                        &state.group_id,
                        &PeerPublic {
                            device_id: join.joiner_device_id,
                            ed25519_public_key: join.joiner_ed25519_public_key,
                            x25519_public_key: join.joiner_x25519_public_key,
                        },
                        now_ms(),
                    )
                    .map_err(|error| error.to_string())?;
                    let confirm_body = json!({
                        "confirm_payload": confirm_payload,
                        "member_cert": member_cert,
                    });
                    let confirm_path = format!("/api/v1/pairing/requests/{request_id}/confirm");
                    let (status, value) = request(
                        &state.server,
                        "POST",
                        &confirm_path,
                        Some(&state.token),
                        Some(&confirm_body),
                    )?;
                    require_ok(status, &value)?;
                    let devices = refresh_peers(&mut state)?;
                    save_state(&state_path, &state)?;
                    println!(
                        "{}",
                        json!({
                            "confirmed_device_id": joiner_device_id,
                            "devices": devices.len(),
                        })
                    );
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(500));
            }
        }
        "devices" => {
            let mut state = load_state(&state_path)?;
            let devices = refresh_peers(&mut state)?;
            save_state(&state_path, &state)?;
            println!("{}", Value::Array(devices));
        }
        "send-clipboard" => {
            let text = rest
                .iter()
                .map(|value| value.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if text.is_empty() {
                return Err("send-clipboard requires text".to_owned());
            }
            let mut state = load_state(&state_path)?;
            let devices = refresh_peers(&mut state)?;
            save_state(&state_path, &state)?;
            let keys = identity(&state)?.clone();
            let peers: Vec<PeerPublic> = devices
                .iter()
                .filter(|device| {
                    device.get("device_id").and_then(Value::as_str) != Some(keys.device_id.as_str())
                        && device.get("status").and_then(Value::as_str) == Some("active")
                })
                .filter_map(|device| {
                    Some(PeerPublic {
                        device_id: device.get("device_id")?.as_str()?.to_owned(),
                        ed25519_public_key: device.get("ed25519_public_key")?.as_str()?.to_owned(),
                        x25519_public_key: device.get("x25519_public_key")?.as_str()?.to_owned(),
                    })
                })
                .collect();
            if peers.is_empty() {
                return Err("no active peers".to_owned());
            }
            let digest_sha256 = hex(&Sha256::digest(text.as_bytes()));
            let byte_len = text.len() as u64;
            let payload = ClipboardPayload {
                version: PROTOCOL_VERSION,
                content_type: ClipboardContentType::TextPlain,
                text,
                digest_sha256,
                byte_len,
                copied_at_unix_ms: now_ms(),
                source_app: None,
            };
            let plaintext = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
            let mut sequences = Vec::new();
            for peer in peers {
                let envelope = seal_envelope(
                    &keys,
                    &peer,
                    &SealParams {
                        kind: MessageKind::Clipboard,
                        group_id: &state.group_id,
                        plaintext: &plaintext,
                        now_unix_ms: now_ms(),
                        ttl_ms: 0,
                    },
                )
                .map_err(|error| error.to_string())?;
                let body = serde_json::to_value(&envelope).map_err(|error| error.to_string())?;
                let (status, value) = request(
                    &state.server,
                    "POST",
                    "/api/v1/messages",
                    Some(&state.token),
                    Some(&body),
                )?;
                require_ok(status, &value)?;
                sequences.push(json!({
                    "recipient": peer.device_id,
                    "server_sequence": value.get("server_sequence"),
                }));
            }
            println!("{}", json!({ "sent": sequences }));
        }
        "pull" => {
            let mut state = load_state(&state_path)?;
            refresh_peers(&mut state)?;
            let path = format!("/api/v1/messages/pending?after={}&limit=100", state.cursor);
            let (status, value) = request(&state.server, "GET", &path, Some(&state.token), None)?;
            require_ok(status, &value)?;
            let messages = value
                .get("messages")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let keys = identity(&state)?.clone();
            let mut max_sequence = state.cursor;
            for item in messages {
                let sequence = item
                    .get("server_sequence")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                max_sequence = max_sequence.max(sequence);
                let envelope_value = item.get("envelope").cloned().ok_or("missing envelope")?;
                let envelope: Envelope =
                    serde_json::from_value(envelope_value).map_err(|error| error.to_string())?;
                let Some(sender) = state
                    .peers
                    .iter()
                    .find(|peer| peer.device_id == envelope.sender_device_id)
                    .cloned()
                else {
                    eprintln!("unknown sender {}", envelope.sender_device_id);
                    continue;
                };
                match open_envelope(&keys, &sender, &envelope) {
                    Ok(plaintext) => {
                        let text = String::from_utf8_lossy(&plaintext).into_owned();
                        let payload: Value =
                            serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
                        println!(
                            "{}",
                            json!({
                                "server_sequence": sequence,
                                "message_id": envelope.message_id,
                                "sender_device_id": envelope.sender_device_id,
                                "payload": payload,
                            })
                        );
                    }
                    Err(error) => {
                        eprintln!("failed to open message {sequence}: {error}");
                    }
                }
            }
            if max_sequence > state.cursor {
                let (status, value) = request(
                    &state.server,
                    "POST",
                    "/api/v1/messages/ack",
                    Some(&state.token),
                    Some(&json!({ "server_sequence": max_sequence })),
                )?;
                require_ok(status, &value)?;
                state.cursor = value
                    .get("last_acked_server_sequence")
                    .and_then(Value::as_u64)
                    .unwrap_or(max_sequence);
                save_state(&state_path, &state)?;
            }
        }
        "status" => {
            let state = load_state(&state_path)?;
            let (status, value) = request(
                &state.server,
                "GET",
                "/api/v1/sync/status",
                Some(&state.token),
                None,
            )?;
            require_ok(status, &value)?;
            println!("{value}");
        }
        other => return Err(format!("unknown command: {other}")),
    }
    Ok(())
}

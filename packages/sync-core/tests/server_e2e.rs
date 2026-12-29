use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use rimeflow_sync_core::protocol::Platform;
use rimeflow_sync_core::{
    ClientError, ClientState, JoinPollOutcome, StdHttpTransport, SyncSession,
};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

#[test]
#[ignore = "requires a running RimeFlow server via RIMEFLOW_TEST_SERVER_URL"]
fn session_round_trips_pairing_sync_and_revoke_against_server() {
    let server_url =
        env::var("RIMEFLOW_TEST_SERVER_URL").expect("RIMEFLOW_TEST_SERVER_URL must be set");
    let mut alice = SyncSession::new(ClientState::default(), StdHttpTransport::default())
        .expect("alice session");
    let mut bob =
        SyncSession::new(ClientState::default(), StdHttpTransport::default()).expect("bob session");

    alice
        .register(&server_url, "Win Test", Platform::Windows)
        .expect("alice register");
    let alice_id = alice
        .client
        .state()
        .identity
        .as_ref()
        .expect("alice id")
        .device_id
        .clone();
    let group_id = alice.client.state().group_id.clone();

    let invite = alice
        .create_invite(now_ms(), 60_000)
        .expect("create invite");
    let fetched_payload = bob.client.prepare_get_invite(&invite.invite_id).map(|_| ());
    assert!(fetched_payload.is_err());

    let bob_unauth = SyncSession::new(
        ClientState {
            server_url: server_url.clone(),
            ..ClientState::default()
        },
        StdHttpTransport::default(),
    )
    .expect("bob unauth");
    let invite_payload = bob_unauth
        .fetch_invite_payload(&invite.invite_id)
        .expect("fetch invite payload");
    assert_eq!(invite_payload, invite.invite_payload);

    let attempt = bob
        .join_invite(
            &server_url,
            "Mac Test",
            Platform::Macos,
            &invite.invite_id,
            &invite.invite_secret,
            &invite_payload,
            now_ms(),
        )
        .expect("bob join");

    let requests = alice
        .list_pairing_requests(&invite.invite_id)
        .expect("list pairing requests");
    assert_eq!(requests.len(), 1);
    let alice_peers = alice
        .confirm_request(
            &invite.invite_id,
            &requests[0].request_id,
            &requests[0].join_payload,
            now_ms(),
        )
        .expect("confirm request");
    assert_eq!(alice_peers.len(), 2);

    let outcome = bob.poll_join_status(&attempt).expect("poll join status");
    let bob_id = match outcome {
        JoinPollOutcome::Confirmed {
            device_id,
            group_id: confirmed_group,
            ..
        } => {
            assert_eq!(confirmed_group, group_id);
            device_id
        }
        other => panic!("expected confirmed pairing outcome, got {other:?}"),
    };

    let seqs = alice
        .send_clipboard("synthetic-e2e-win-to-mac", now_ms(), Some("notepad".into()))
        .expect("alice send");
    assert_eq!(seqs.len(), 1);
    let first_seq = seqs[0];
    assert!(first_seq > 0);

    let received = bob.pull_pending(50, now_ms()).expect("bob pull pending");
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].server_sequence, first_seq);
    assert_eq!(received[0].sender_device_id, alice_id);
    assert_eq!(received[0].payload.text, "synthetic-e2e-win-to-mac");
    assert_eq!(bob.client.state().cursor, first_seq);

    let empty = bob.pull_pending(50, now_ms()).expect("bob pull again");
    assert!(empty.is_empty());

    let reverse_seqs = bob
        .send_clipboard("synthetic-e2e-mac-to-win", now_ms() + 2_000, None)
        .expect("bob send");
    assert_eq!(reverse_seqs.len(), 1);
    let alice_received = alice
        .pull_pending(50, now_ms() + 2_100)
        .expect("alice pull");
    assert_eq!(alice_received.len(), 1);
    assert_eq!(alice_received[0].sender_device_id, bob_id);
    assert_eq!(alice_received[0].payload.text, "synthetic-e2e-mac-to-win");

    let status = alice.sync_status().expect("sync status");
    assert_eq!(status["group_epoch"], 1);

    let new_epoch = alice.revoke_device(&bob_id).expect("revoke bob");
    assert_eq!(new_epoch, Some(2));
    let after_revoke = bob.pull_pending(50, now_ms() + 3_000);
    assert!(matches!(after_revoke, Err(ClientError::AuthRevoked(_))));
    assert!(bob.client.status().fatal_auth_error);
    assert_eq!(bob.client.status().phase, "stopped");
}

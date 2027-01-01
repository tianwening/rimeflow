use rimeflow_protocol::{Envelope, MessageKind, PROTOCOL_VERSION};

#[test]
fn envelope_fixture_roundtrips() {
    let fixture = include_str!("../../../tests/protocol/envelope-v1.json");
    let envelope: Envelope = serde_json::from_str(fixture).expect("fixture must deserialize");

    assert_eq!(envelope.protocol_version, PROTOCOL_VERSION);
    assert_eq!(envelope.kind, MessageKind::Clipboard);
    assert_eq!(envelope.message_id, "018f6a8c-0000-7000-8000-000000000001");

    let encoded = serde_json::to_string(&envelope).expect("envelope must serialize");
    let decoded: Envelope =
        serde_json::from_str(&encoded).expect("encoded envelope must deserialize");
    assert_eq!(decoded, envelope);
}

#[test]
fn direct_message_kinds_roundtrip() {
    for (kind, text) in [
        (MessageKind::DirectSignal, "direct_signal"),
        (MessageKind::DirectEndpoint, "direct_endpoint"),
        (MessageKind::GroupRoster, "group_roster"),
    ] {
        assert_eq!(kind.as_str(), text);
        assert_eq!(MessageKind::parse(text), Some(kind));
    }
}

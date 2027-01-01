use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rimeflow_protocol::MessageKind;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::client::{ClientError, OutboxRequest, SyncClient};
use crate::crypto::{IdentityKeys, PeerPublic};
use crate::direct::{DirectError, DirectFrame, DirectSession, RosterStore, DIRECT_CAPABILITIES};

pub const DEFAULT_DIRECT_TCP_PORT: u16 = 49871;
pub const DEFAULT_DIRECT_DISCOVERY_PORT: u16 = 49872;

const ANNOUNCE_MAGIC: &[u8; 4] = b"RFD1";
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(1);
const TARGET_REFRESH_INTERVAL: Duration = Duration::from_secs(5);
const RECONNECT_BACKOFF: Duration = Duration::from_secs(2);
const SESSION_READ_TIMEOUT: Duration = Duration::from_millis(120);
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(80);
const MAX_EVENT_QUEUE: usize = 256;

struct SessionHandle {
    id: u64,
    tx: Sender<DirectFrame>,
    outbound: bool,
}

struct Shared {
    client: Arc<Mutex<SyncClient>>,
    sessions: Mutex<HashMap<String, SessionHandle>>,
    events: Mutex<VecDeque<Value>>,
    connecting: Mutex<HashSet<String>>,
    next_attempt: Mutex<HashMap<String, Instant>>,
    known: Mutex<HashMap<String, SocketAddr>>,
    stop: AtomicBool,
    active_sessions: AtomicUsize,
    next_id: AtomicU64,
    tcp_port: u16,
    discovery_port: u16,
}

pub struct DirectRuntime {
    shared: Arc<Shared>,
    tcp_thread: Option<JoinHandle<()>>,
    discovery_thread: Option<JoinHandle<()>>,
    pub tcp_port: u16,
    pub discovery_port: u16,
}

impl DirectRuntime {
    pub fn start(
        client: Arc<Mutex<SyncClient>>,
        tcp_port: u16,
        discovery_port: i32,
    ) -> Result<Self, String> {
        {
            let client = lock(&client);
            let state = client.state();
            if !state.sync_clipboard {
                return Err("sync_disabled".to_owned());
            }
            if state.identity.is_none() {
                return Err("missing_identity".to_owned());
            }
            if state.group_id.is_empty() {
                return Err("missing_group_id".to_owned());
            }
            let owner = state
                .group_owner
                .as_ref()
                .ok_or_else(|| "missing_group_owner".to_owned())?;
            if state
                .roster_store
                .verified_current(owner, &state.group_id)
                .is_err()
            {
                return Err("roster_missing".to_owned());
            }
        }

        let listener = TcpListener::bind(("0.0.0.0", tcp_port))
            .map_err(|error| format!("tcp_bind_failed_{:?}", error.kind()))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("tcp_config_failed_{:?}", error.kind()))?;
        let actual_tcp_port = listener
            .local_addr()
            .map_err(|error| format!("tcp_addr_failed_{:?}", error.kind()))?
            .port();

        let (udp, actual_discovery_port) = if discovery_port < 0 {
            (None, 0u16)
        } else {
            let requested = if discovery_port == 0 {
                DEFAULT_DIRECT_DISCOVERY_PORT
            } else {
                discovery_port as u16
            };
            let socket = UdpSocket::bind(("0.0.0.0", requested))
                .map_err(|error| format!("discovery_bind_failed_{:?}", error.kind()))?;
            let _ = socket.set_broadcast(true);
            let _ = socket.set_read_timeout(Some(Duration::from_millis(150)));
            let port = socket
                .local_addr()
                .map_err(|error| format!("discovery_addr_failed_{:?}", error.kind()))?
                .port();
            (Some(socket), port)
        };

        let shared = Arc::new(Shared {
            client,
            sessions: Mutex::new(HashMap::new()),
            events: Mutex::new(VecDeque::new()),
            connecting: Mutex::new(HashSet::new()),
            next_attempt: Mutex::new(HashMap::new()),
            known: Mutex::new(HashMap::new()),
            stop: AtomicBool::new(false),
            active_sessions: AtomicUsize::new(0),
            next_id: AtomicU64::new(1),
            tcp_port: actual_tcp_port,
            discovery_port: actual_discovery_port,
        });

        let listener_shared = shared.clone();
        let tcp_thread = thread::spawn(move || listener_loop(listener_shared, listener));
        let discovery_thread = udp.map(|socket| {
            let discovery_shared = shared.clone();
            thread::spawn(move || discovery_loop(discovery_shared, socket))
        });

        Ok(Self {
            shared,
            tcp_thread: Some(tcp_thread),
            discovery_thread,
            tcp_port: actual_tcp_port,
            discovery_port: actual_discovery_port,
        })
    }

    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        lock(&self.shared.sessions).clear();
        if let Some(handle) = self.tcp_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.discovery_thread.take() {
            let _ = handle.join();
        }
    }

    pub fn drain_events(&self, limit: usize) -> Vec<Value> {
        let mut events = lock(&self.shared.events);
        let count = limit.min(events.len());
        events.drain(..count).collect()
    }

    pub fn connected_peers(&self) -> Vec<String> {
        let mut peers: Vec<String> = lock(&self.shared.sessions).keys().cloned().collect();
        peers.sort();
        peers
    }

    pub fn active_connections(&self) -> usize {
        self.shared.active_sessions.load(Ordering::SeqCst)
    }

    pub fn connect_manual(
        &self,
        device_id: &str,
        host: &str,
        port: u16,
    ) -> Result<SocketAddr, String> {
        if device_id.is_empty() || host.is_empty() || port == 0 {
            return Err("invalid_input".to_owned());
        }
        let known_peer = {
            let client = lock(&self.shared.client);
            client
                .state()
                .peers
                .iter()
                .any(|peer| peer.device_id == device_id && peer.is_active())
        };
        if !known_peer {
            return Err("unknown_peer".to_owned());
        }
        let addr = (host, port)
            .to_socket_addrs()
            .map_err(|_| "invalid_address".to_owned())?
            .next()
            .ok_or_else(|| "invalid_address".to_owned())?;
        lock(&self.shared.known).insert(device_id.to_owned(), addr);
        spawn_connect(&self.shared, device_id.to_owned(), addr, true);
        Ok(addr)
    }

    pub fn dispatch_clipboard(
        &self,
        text: &str,
        now_unix_ms: i64,
        source_app: Option<String>,
    ) -> Result<(Vec<String>, Vec<OutboxRequest>), ClientError> {
        let envelopes = {
            let mut client = lock(&self.shared.client);
            client.prepare_direct_clipboard_envelopes(text, now_unix_ms, source_app)?
        };

        let mut delivered = Vec::new();
        let mut fallback = Vec::new();
        {
            let sessions = lock(&self.shared.sessions);
            for envelope in envelopes {
                let Some(recipient) = envelope.recipient_device_id.clone() else {
                    fallback.push(envelope);
                    continue;
                };
                let sent = if let Some(handle) = sessions.get(&recipient) {
                    handle
                        .tx
                        .send(DirectFrame::Envelope {
                            envelope: envelope.clone(),
                        })
                        .is_ok()
                } else {
                    false
                };
                if sent {
                    delivered.push(recipient);
                } else {
                    fallback.push(envelope);
                }
            }
        }
        let requests = if fallback.is_empty() {
            Vec::new()
        } else {
            let mut client = lock(&self.shared.client);
            client.queue_envelopes_for_relay(fallback, now_unix_ms)?
        };
        Ok((delivered, requests))
    }
}

impl Drop for DirectRuntime {
    fn drop(&mut self) {
        self.stop();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn announce_tag(device_id: &str) -> [u8; 8] {
    let digest = Sha256::digest(format!("rimeflow-direct-announce-v1:{device_id}").as_bytes());
    let mut tag = [0u8; 8];
    tag.copy_from_slice(&digest[..8]);
    tag
}

fn push_event(shared: &Shared, event: Value) {
    let mut events = lock(&shared.events);
    events.push_back(event);
    while events.len() > MAX_EVENT_QUEUE {
        events.pop_front();
    }
}

fn own_device_id(shared: &Shared) -> Option<String> {
    let client = lock(&shared.client);
    client
        .state()
        .identity
        .as_ref()
        .map(|identity| identity.device_id.clone())
}

struct DirectContext {
    identity: IdentityKeys,
    group_id: String,
    owner: PeerPublic,
    roster_store: RosterStore,
}

fn context_from_client(client: &SyncClient) -> Result<DirectContext, DirectError> {
    let state = client.state();
    let identity = state.identity.clone().ok_or(DirectError::NotMember)?;
    let owner = state
        .group_owner
        .clone()
        .ok_or(DirectError::RosterMissing)?;
    if state.group_id.is_empty() {
        return Err(DirectError::GroupMismatch);
    }
    Ok(DirectContext {
        identity,
        group_id: state.group_id.clone(),
        owner,
        roster_store: state.roster_store.clone(),
    })
}

fn listener_loop(shared: Arc<Shared>, listener: TcpListener) {
    while !shared.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let session_shared = shared.clone();
                thread::spawn(move || {
                    if let Err(error) = accept_stream(session_shared.clone(), stream) {
                        push_event(
                            &session_shared,
                            json!({
                                "type": "direct_error",
                                "direction": "accept",
                                "code": error.as_code(),
                            }),
                        );
                    }
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
}

fn accept_stream(shared: Arc<Shared>, stream: TcpStream) -> Result<(), DirectError> {
    stream.set_nonblocking(false)?;
    let mut context = {
        let client = lock(&shared.client);
        context_from_client(&client)?
    };
    let session = DirectSession::accept_stream(
        stream,
        &context.identity,
        &mut context.roster_store,
        &context.group_id,
        &context.owner,
        DIRECT_CAPABILITIES,
    )?;
    {
        let mut client = lock(&shared.client);
        client.adopt_roster_store(context.roster_store);
    }
    let peer_id = session.peer().device_id.clone();
    run_session(shared, session, peer_id, false);
    Ok(())
}

fn spawn_connect(shared: &Arc<Shared>, device_id: String, addr: SocketAddr, manual: bool) {
    {
        if lock(&shared.sessions).contains_key(&device_id) {
            return;
        }
        if !manual {
            if let Some(next) = lock(&shared.next_attempt).get(&device_id) {
                if Instant::now() < *next {
                    return;
                }
            }
        }
        let mut connecting = lock(&shared.connecting);
        if !connecting.insert(device_id.clone()) {
            return;
        }
    }

    let attempt_shared = shared.clone();
    thread::spawn(move || {
        let result = connect_and_run(&attempt_shared, &device_id, addr);
        lock(&attempt_shared.connecting).remove(&device_id);
        lock(&attempt_shared.next_attempt)
            .insert(device_id.clone(), Instant::now() + RECONNECT_BACKOFF);
        if let Err(error) = result {
            if error.as_code() != "io_error" && error.as_code() != "tls_error" {
                push_event(
                    &attempt_shared,
                    json!({
                        "type": "direct_error",
                        "direction": "connect",
                        "peer_device_id": device_id,
                        "code": error.as_code(),
                    }),
                );
            }
        }
    });
}

fn connect_and_run(
    shared: &Arc<Shared>,
    device_id: &str,
    addr: SocketAddr,
) -> Result<(), DirectError> {
    let mut context = {
        let client = lock(&shared.client);
        context_from_client(&client)?
    };
    let peer = {
        let client = lock(&shared.client);
        client
            .state()
            .peers
            .iter()
            .find(|peer| peer.device_id == device_id)
            .cloned()
            .ok_or(DirectError::NotMember)?
    };
    if !peer.is_active() {
        return Err(DirectError::Revoked);
    }
    let session = DirectSession::connect(
        addr,
        &context.identity,
        &mut context.roster_store,
        &peer.to_peer_public(),
        &context.group_id,
        &context.owner,
        DIRECT_CAPABILITIES,
    )?;
    {
        let mut client = lock(&shared.client);
        client.adopt_roster_store(context.roster_store);
    }
    let peer_id = session.peer().device_id.clone();
    run_session(shared.clone(), session, peer_id, true);
    Ok(())
}

fn run_session(shared: Arc<Shared>, mut session: DirectSession, peer_id: String, outbound: bool) {
    let (tx, rx) = mpsc::channel::<DirectFrame>();
    let session_id = shared.next_id.fetch_add(1, Ordering::SeqCst);
    let own_id = own_device_id(&shared).unwrap_or_default();
    let preferred_outbound = own_id < peer_id;
    let mut replaced = None;
    let mut first_connection = false;
    {
        let mut sessions = lock(&shared.sessions);
        let existing_outbound = sessions.get(&peer_id).map(|handle| handle.outbound);
        match existing_outbound {
            Some(existing_outbound) => {
                if existing_outbound == outbound || outbound != preferred_outbound {
                    drop(sessions);
                    let _ = session.send_bye(Some("duplicate_connection"));
                    return;
                }
                replaced = sessions.insert(
                    peer_id.clone(),
                    SessionHandle {
                        id: session_id,
                        tx,
                        outbound,
                    },
                );
            }
            None => {
                sessions.insert(
                    peer_id.clone(),
                    SessionHandle {
                        id: session_id,
                        tx,
                        outbound,
                    },
                );
                first_connection = true;
            }
        }
    }
    drop(replaced);
    shared.active_sessions.fetch_add(1, Ordering::SeqCst);
    if first_connection {
        push_event(
            &shared,
            json!({
                "type": "peer_connected",
                "device_id": peer_id,
                "capabilities": session.capabilities().to_vec(),
            }),
        );
    }
    let pending = {
        let mut client = lock(&shared.client);
        client.take_pending_direct_envelopes(&peer_id, now_unix_ms())
    };
    for envelope in pending {
        if session.send_envelope(&envelope).is_err() {
            break;
        }
    }
    let _ = session.set_read_timeout(Some(SESSION_READ_TIMEOUT));

    'session: loop {
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        loop {
            match rx.try_recv() {
                Ok(frame) => {
                    if session.send_frame(&frame).is_err() {
                        break 'session;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => break 'session,
            }
        }
        match session.read_frame() {
            Ok(frame) => {
                if !handle_session_frame(&shared, &mut session, &peer_id, frame) {
                    break;
                }
            }
            Err(error) if error.is_timeout() => continue,
            Err(_) => break,
        }
    }

    shared.active_sessions.fetch_sub(1, Ordering::SeqCst);
    let removed = {
        let mut sessions = lock(&shared.sessions);
        if sessions
            .get(&peer_id)
            .is_some_and(|handle| handle.id == session_id)
        {
            sessions.remove(&peer_id);
            true
        } else {
            false
        }
    };
    if removed {
        push_event(
            &shared,
            json!({ "type": "peer_disconnected", "device_id": peer_id }),
        );
    }
}

fn handle_session_frame(
    shared: &Arc<Shared>,
    session: &mut DirectSession,
    peer_id: &str,
    frame: DirectFrame,
) -> bool {
    match frame {
        DirectFrame::Envelope { envelope } => {
            let message_id = envelope.message_id.clone();
            let result = {
                let mut client = lock(&shared.client);
                client.process_direct_envelope(&envelope, now_unix_ms())
            };
            match result {
                Ok(clipboard) => {
                    let _ = session.send_receipt(std::slice::from_ref(&message_id));
                    if let Some(item) = clipboard {
                        push_event(shared, json!({ "type": "clipboard", "item": item }));
                    } else if envelope.kind == MessageKind::GroupRoster {
                        push_event(shared, json!({ "type": "roster_updated" }));
                    }
                    true
                }
                Err(error) => {
                    push_event(
                        shared,
                        json!({
                            "type": "direct_error",
                            "peer_device_id": peer_id,
                            "code": error.as_code(),
                        }),
                    );
                    true
                }
            }
        }
        DirectFrame::Receipt { message_ids } => {
            let removed = {
                let mut client = lock(&shared.client);
                client.ack_direct_messages(&message_ids)
            };
            push_event(
                shared,
                json!({
                    "type": "receipt",
                    "device_id": peer_id,
                    "message_ids": message_ids,
                    "pending_removed": removed,
                }),
            );
            true
        }
        DirectFrame::Ping { nonce } => {
            let _ = session.send_pong(nonce);
            true
        }
        DirectFrame::Pong { .. } => true,
        DirectFrame::Bye { .. } | DirectFrame::Error { .. } | DirectFrame::Hello { .. } => false,
    }
}

fn discovery_loop(shared: Arc<Shared>, socket: UdpSocket) {
    let mut targets = broadcast_targets(shared.discovery_port);
    let mut last_target_refresh = Instant::now();
    let mut last_announce = Instant::now() - ANNOUNCE_INTERVAL;
    let mut buffer = [0u8; 128];

    while !shared.stop.load(Ordering::SeqCst) {
        if last_target_refresh.elapsed() >= TARGET_REFRESH_INTERVAL {
            last_target_refresh = Instant::now();
            targets = broadcast_targets(shared.discovery_port);
        }
        if last_announce.elapsed() >= ANNOUNCE_INTERVAL {
            last_announce = Instant::now();
            if let Some(device_id) = own_device_id(&shared) {
                let mut packet = Vec::with_capacity(14);
                packet.extend_from_slice(ANNOUNCE_MAGIC);
                packet.extend_from_slice(&announce_tag(&device_id));
                packet.extend_from_slice(&shared.tcp_port.to_be_bytes());
                for target in &targets {
                    let _ = socket.send_to(&packet, target);
                }
            }
        }
        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => handle_announce(&shared, &buffer[..length], source),
            Err(error)
                if error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut => {}
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

fn handle_announce(shared: &Arc<Shared>, packet: &[u8], source: SocketAddr) {
    if packet.len() != 14 || &packet[..4] != ANNOUNCE_MAGIC {
        return;
    }
    let tag = &packet[4..12];
    let port = u16::from_be_bytes([packet[12], packet[13]]);
    if port == 0 {
        return;
    }
    let IpAddr::V4(source_ip) = source.ip() else {
        return;
    };
    let addr = SocketAddr::new(IpAddr::V4(source_ip), port);
    let candidate = {
        let client = lock(&shared.client);
        let state = client.state();
        let Some(identity) = state.identity.as_ref() else {
            return;
        };
        if announce_tag(&identity.device_id).as_slice() == tag {
            return;
        }
        state
            .peers
            .iter()
            .find(|peer| peer.is_active() && announce_tag(&peer.device_id).as_slice() == tag)
            .map(|peer| peer.device_id.clone())
    };
    let Some(device_id) = candidate else {
        return;
    };
    lock(&shared.known).insert(device_id.clone(), addr);
    spawn_connect(shared, device_id, addr, false);
}

fn broadcast_targets(port: u16) -> Vec<SocketAddr> {
    let mut targets = Vec::new();
    for ip in interface_broadcasts() {
        let addr = SocketAddr::from((ip, port));
        if !targets.contains(&addr) {
            targets.push(addr);
        }
    }
    let limited = SocketAddr::from(([255, 255, 255, 255], port));
    if !targets.contains(&limited) {
        targets.push(limited);
    }
    targets
}

fn subnet_broadcast(ip: Ipv4Addr, netmask: Ipv4Addr) -> Option<Ipv4Addr> {
    if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast() {
        return None;
    }
    let host_bits = !u32::from(netmask);
    if host_bits <= 1 {
        return None;
    }
    let broadcast = Ipv4Addr::from(u32::from(ip) | host_bits);
    if broadcast == ip || broadcast.is_broadcast() {
        return None;
    }
    Some(broadcast)
}

#[cfg(unix)]
fn interface_broadcasts() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut cursor = head;
        while !cursor.is_null() {
            let entry = &*cursor;
            cursor = entry.ifa_next;
            if entry.ifa_addr.is_null() || entry.ifa_netmask.is_null() {
                continue;
            }
            if (*entry.ifa_addr).sa_family != libc::AF_INET as libc::sa_family_t {
                continue;
            }
            let flags = entry.ifa_flags as u32;
            if flags & (libc::IFF_UP as u32) == 0 || flags & (libc::IFF_BROADCAST as u32) == 0 {
                continue;
            }
            let addr = &*(entry.ifa_addr as *const libc::sockaddr_in);
            let mask = &*(entry.ifa_netmask as *const libc::sockaddr_in);
            let ip_bytes = addr.sin_addr.s_addr.to_ne_bytes();
            let mask_bytes = mask.sin_addr.s_addr.to_ne_bytes();
            let ip = Ipv4Addr::new(ip_bytes[0], ip_bytes[1], ip_bytes[2], ip_bytes[3]);
            let netmask = Ipv4Addr::new(mask_bytes[0], mask_bytes[1], mask_bytes[2], mask_bytes[3]);
            if let Some(broadcast) = subnet_broadcast(ip, netmask) {
                if !out.contains(&broadcast) {
                    out.push(broadcast);
                }
            }
        }
        libc::freeifaddrs(head);
    }
    out
}

#[cfg(windows)]
fn netmask_from_prefix(prefix: u8) -> Option<Ipv4Addr> {
    if prefix == 0 || prefix > 32 {
        return None;
    }
    let mask = if prefix == 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - prefix)
    };
    Some(Ipv4Addr::from(mask))
}

#[cfg(windows)]
fn interface_broadcasts() -> Vec<Ipv4Addr> {
    use windows_sys::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_FRIENDLY_NAME, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let mut out = Vec::new();
    let flags = GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER
        | GAA_FLAG_SKIP_FRIENDLY_NAME;
    let mut size: u32 = 16 * 1024;
    for _ in 0..4 {
        let mut buffer: Vec<u64> = vec![0; (size as usize).div_ceil(8)];
        let result = unsafe {
            GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                std::ptr::null(),
                buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>(),
                &mut size,
            )
        };
        if result == ERROR_BUFFER_OVERFLOW {
            continue;
        }
        if result != 0 {
            return out;
        }
        unsafe {
            let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
            while !adapter.is_null() {
                let current = &*adapter;
                if current.OperStatus == IfOperStatusUp {
                    let mut unicast = current.FirstUnicastAddress;
                    while !unicast.is_null() {
                        let entry = &*unicast;
                        let sockaddr = entry.Address.lpSockaddr;
                        if !sockaddr.is_null() && (*sockaddr).sa_family == AF_INET {
                            let sin = &*(sockaddr.cast::<SOCKADDR_IN>());
                            let bytes = sin.sin_addr.S_un.S_addr.to_ne_bytes();
                            let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
                            if let Some(netmask) = netmask_from_prefix(entry.OnLinkPrefixLength) {
                                if let Some(broadcast) = subnet_broadcast(ip, netmask) {
                                    if !out.contains(&broadcast) {
                                        out.push(broadcast);
                                    }
                                }
                            }
                        }
                        unicast = entry.Next;
                    }
                }
                adapter = current.Next;
            }
        }
        break;
    }
    out
}

#[cfg(not(any(unix, windows)))]
fn interface_broadcasts() -> Vec<Ipv4Addr> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant};

    use rimeflow_protocol::{MemberCertificate, Platform};

    use super::*;
    use crate::client::{ClientState, PeerRecord};
    use crate::crypto::{generate_identity, issue_member_cert};
    use crate::direct::{issue_group_roster, GroupRosterPayload, RosterStore};

    fn wait_until(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if predicate() {
                return true;
            }
            thread::sleep(Duration::from_millis(25));
        }
        predicate()
    }

    fn make_clients() -> (Arc<Mutex<SyncClient>>, Arc<Mutex<SyncClient>>) {
        let alice = generate_identity("Alice Mac", Platform::Macos).expect("alice");
        let bob = generate_identity("Bob Win", Platform::Windows).expect("bob");
        let group_id = "grp_lan_node";
        let bob_cert =
            issue_member_cert(&alice, group_id, &bob.to_peer(), 1_000).expect("bob cert");
        let bob_cert_parsed: MemberCertificate =
            serde_json::from_str(&bob_cert).expect("parse cert");
        let payload = GroupRosterPayload {
            version: 1,
            group_id: group_id.to_owned(),
            owner_device_id: alice.device_id.clone(),
            roster_version: 1,
            active_member_certs: vec![bob_cert_parsed],
            revoked_device_ids: Vec::new(),
            issued_at_unix_ms: 1_000,
        };
        let roster = issue_group_roster(&alice, &payload).expect("roster");
        let mut roster_store = RosterStore::default();
        roster_store
            .apply(&roster, &alice.to_peer(), group_id)
            .expect("apply roster");
        let alice_peer = PeerRecord {
            device_id: alice.device_id.clone(),
            display_name: alice.display_name.clone(),
            platform: "macos".to_owned(),
            ed25519_public_key: alice.ed25519_public_key.clone(),
            x25519_public_key: alice.x25519_public_key.clone(),
            status: "active".to_owned(),
            member_cert: None,
        };
        let bob_peer = PeerRecord {
            device_id: bob.device_id.clone(),
            display_name: bob.display_name.clone(),
            platform: "windows".to_owned(),
            ed25519_public_key: bob.ed25519_public_key.clone(),
            x25519_public_key: bob.x25519_public_key.clone(),
            status: "active".to_owned(),
            member_cert: Some(bob_cert),
        };
        let peers = vec![alice_peer.clone(), bob_peer.clone()];
        let owner = alice.to_peer();
        let alice_state = ClientState {
            server_url: "http://127.0.0.1:1".to_owned(),
            identity: Some(alice),
            token: "tok_alice_lan".to_owned(),
            group_id: group_id.to_owned(),
            group_owner: Some(owner.clone()),
            peers: peers.clone(),
            sync_clipboard: true,
            roster_store: roster_store.clone(),
            ..ClientState::default()
        };
        let bob_state = ClientState {
            server_url: "http://127.0.0.1:1".to_owned(),
            identity: Some(bob),
            token: "tok_bob_lan".to_owned(),
            group_id: group_id.to_owned(),
            group_owner: Some(owner),
            peers,
            sync_clipboard: true,
            auto_write: false,
            roster_store,
            ..ClientState::default()
        };

        (
            Arc::new(Mutex::new(
                SyncClient::new(alice_state).expect("alice client"),
            )),
            Arc::new(Mutex::new(SyncClient::new(bob_state).expect("bob client"))),
        )
    }

    #[test]
    fn runtime_connects_manually_and_delivers_clipboard_both_ways() {
        let (alice_client, bob_client) = make_clients();
        let alice_id = lock(&alice_client)
            .state()
            .identity
            .as_ref()
            .expect("alice id")
            .device_id
            .clone();
        let bob_id = lock(&bob_client)
            .state()
            .identity
            .as_ref()
            .expect("bob id")
            .device_id
            .clone();

        let alice_runtime =
            DirectRuntime::start(Arc::clone(&alice_client), 0, -1).expect("alice runtime");
        let bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime");
        alice_runtime
            .connect_manual(&bob_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("queue connect");

        let connected = wait_until(Duration::from_secs(5), || {
            alice_runtime.connected_peers().contains(&bob_id)
                && bob_runtime.connected_peers().contains(&alice_id)
        });
        if !connected {
            eprintln!(
                "alice events: {:?}\nbob events: {:?}",
                alice_runtime.drain_events(16),
                bob_runtime.drain_events(16)
            );
        }
        assert!(connected);

        let now = now_unix_ms();
        let (delivered, requests) = alice_runtime
            .dispatch_clipboard("lan-direct-payload", now, None)
            .expect("dispatch");
        assert_eq!(delivered, vec![bob_id.clone()]);
        assert!(requests.is_empty());

        let mut received = Vec::new();
        assert!(wait_until(Duration::from_secs(3), || {
            received.extend(bob_runtime.drain_events(16));
            received
                .iter()
                .any(|event| event.get("type").and_then(Value::as_str) == Some("clipboard"))
        }));
        let clipboard_event = received
            .iter()
            .find(|event| event.get("type").and_then(Value::as_str) == Some("clipboard"))
            .expect("clipboard event");
        assert_eq!(
            clipboard_event["item"]["payload"]["text"],
            "lan-direct-payload"
        );
        assert_eq!(clipboard_event["item"]["sender_device_id"], alice_id);
    }

    #[test]
    fn roster_issue_is_idempotent_and_round_trips() {
        let (alice_client, _) = make_clients();
        let mut client = lock(&alice_client);
        let first = client.issue_group_roster(2_000).expect("first roster");
        let second = client.issue_group_roster(3_000).expect("second roster");
        assert_eq!(first, second);
        let status = client.status();
        assert!(status.has_roster);
        assert!(status.is_owner);
        assert!(!status.roster_conflict);
    }

    #[test]
    fn subnet_broadcast_derives_directed_addresses() {
        assert_eq!(
            subnet_broadcast(
                Ipv4Addr::new(192, 168, 1, 158),
                Ipv4Addr::new(255, 255, 255, 0)
            ),
            Some(Ipv4Addr::new(192, 168, 1, 255))
        );
        assert_eq!(
            subnet_broadcast(Ipv4Addr::new(10, 20, 3, 4), Ipv4Addr::new(255, 255, 0, 0)),
            Some(Ipv4Addr::new(10, 20, 255, 255))
        );
        assert_eq!(
            subnet_broadcast(Ipv4Addr::new(127, 0, 0, 1), Ipv4Addr::new(255, 0, 0, 0)),
            None
        );
        assert_eq!(
            subnet_broadcast(
                Ipv4Addr::new(192, 168, 1, 1),
                Ipv4Addr::new(255, 255, 255, 255)
            ),
            None
        );
        assert_eq!(
            subnet_broadcast(
                Ipv4Addr::new(192, 168, 1, 1),
                Ipv4Addr::new(255, 255, 255, 254)
            ),
            None
        );
        assert_eq!(
            subnet_broadcast(Ipv4Addr::new(169, 254, 1, 2), Ipv4Addr::new(255, 255, 0, 0)),
            None
        );
    }

    #[cfg(windows)]
    #[test]
    fn netmask_from_prefix_matches_ipv4_masks() {
        assert_eq!(
            netmask_from_prefix(24),
            Some(Ipv4Addr::new(255, 255, 255, 0))
        );
        assert_eq!(
            netmask_from_prefix(32),
            Some(Ipv4Addr::new(255, 255, 255, 255))
        );
        assert_eq!(netmask_from_prefix(0), None);
        assert_eq!(netmask_from_prefix(33), None);
    }

    #[test]
    fn simultaneous_dial_keeps_one_session_per_peer() {
        let (alice_client, bob_client) = make_clients();
        let alice_id = lock(&alice_client)
            .state()
            .identity
            .as_ref()
            .expect("alice id")
            .device_id
            .clone();
        let bob_id = lock(&bob_client)
            .state()
            .identity
            .as_ref()
            .expect("bob id")
            .device_id
            .clone();

        let alice_runtime =
            DirectRuntime::start(Arc::clone(&alice_client), 0, -1).expect("alice runtime");
        let bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime");
        alice_runtime
            .connect_manual(&bob_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("alice dial");
        bob_runtime
            .connect_manual(&alice_id, "127.0.0.1", alice_runtime.tcp_port)
            .expect("bob dial");

        assert!(
            wait_until(Duration::from_secs(8), || {
                alice_runtime.connected_peers().contains(&bob_id)
                    && bob_runtime.connected_peers().contains(&alice_id)
                    && alice_runtime.active_connections() == 1
                    && bob_runtime.active_connections() == 1
            }),
            "alice sessions={} bob sessions={}",
            alice_runtime.active_connections(),
            bob_runtime.active_connections()
        );
        thread::sleep(Duration::from_millis(300));
        assert_eq!(alice_runtime.active_connections(), 1);
        assert_eq!(bob_runtime.active_connections(), 1);

        let (delivered, requests) = alice_runtime
            .dispatch_clipboard("dedup-check", now_unix_ms(), None)
            .expect("dispatch");
        assert_eq!(delivered, vec![bob_id.clone()]);
        assert!(requests.is_empty());
        let mut events = Vec::new();
        assert!(wait_until(Duration::from_secs(3), || {
            events.extend(bob_runtime.drain_events(32));
            events.iter().any(|event| {
                event.get("type").and_then(Value::as_str) == Some("clipboard")
                    && event["item"]["payload"]["text"] == "dedup-check"
            })
        }));
    }

    #[test]
    fn pending_direct_clipboard_delivers_on_reconnect_and_clears_after_receipt() {
        let (alice_client, bob_client) = make_clients();
        let bob_id = lock(&bob_client)
            .state()
            .identity
            .as_ref()
            .expect("bob id")
            .device_id
            .clone();

        let alice_runtime =
            DirectRuntime::start(Arc::clone(&alice_client), 0, -1).expect("alice runtime");
        let (delivered, _) = alice_runtime
            .dispatch_clipboard("outbox-lan", now_unix_ms(), None)
            .expect("dispatch");
        assert!(delivered.is_empty());
        assert_eq!(lock(&alice_client).state().pending_outbox.len(), 1);

        let mut bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime");
        alice_runtime
            .connect_manual(&bob_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("connect");
        let mut events = Vec::new();
        assert!(
            wait_until(Duration::from_secs(5), || {
                events.extend(bob_runtime.drain_events(32));
                events.iter().any(|event| {
                    event.get("type").and_then(Value::as_str) == Some("clipboard")
                        && event["item"]["payload"]["text"] == "outbox-lan"
                }) && lock(&alice_client).state().pending_outbox.is_empty()
            }),
            "events={events:?} pending={}",
            lock(&alice_client).state().pending_outbox.len()
        );

        let (delivered, _) = alice_runtime
            .dispatch_clipboard("reconnect-lan", now_unix_ms(), None)
            .expect("dispatch second");
        assert_eq!(delivered, vec![bob_id.clone()]);
        let mut events = Vec::new();
        assert!(wait_until(Duration::from_secs(5), || {
            events.extend(bob_runtime.drain_events(32));
            events.iter().any(|event| {
                event.get("type").and_then(Value::as_str) == Some("clipboard")
                    && event["item"]["payload"]["text"] == "reconnect-lan"
            }) && lock(&alice_client).state().pending_outbox.is_empty()
        }));

        lock(&alice_client)
            .prepare_direct_clipboard_envelopes("retry-after-reconnect", now_unix_ms(), None)
            .expect("queue pending");
        assert_eq!(lock(&alice_client).state().pending_outbox.len(), 1);

        bob_runtime.stop();
        assert!(wait_until(Duration::from_secs(3), || {
            alice_runtime.connected_peers().is_empty() && alice_runtime.active_connections() == 0
        }));

        let bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime restart");
        alice_runtime
            .connect_manual(&bob_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("reconnect");
        let mut events = Vec::new();
        assert!(
            wait_until(Duration::from_secs(5), || {
                events.extend(bob_runtime.drain_events(32));
                events.iter().any(|event| {
                    event.get("type").and_then(Value::as_str) == Some("clipboard")
                        && event["item"]["payload"]["text"] == "retry-after-reconnect"
                }) && lock(&alice_client).state().pending_outbox.is_empty()
            }),
            "events={events:?} pending={}",
            lock(&alice_client).state().pending_outbox.len()
        );
    }

    #[test]
    fn serverless_lan_pairing_and_direct_sync_without_server() {
        let alice = generate_identity("Alice LAN", Platform::Macos).expect("alice");
        let bob = generate_identity("Bob LAN", Platform::Windows).expect("bob");
        let alice_client = Arc::new(Mutex::new(
            SyncClient::new(ClientState::default()).expect("alice client"),
        ));
        let bob_client = Arc::new(Mutex::new(
            SyncClient::new(ClientState::default()).expect("bob client"),
        ));

        lock(&alice_client)
            .init_local_owner(alice.clone(), 1_000)
            .expect("init owner");
        let (_invite, invite_uri) = lock(&alice_client)
            .create_lan_invite(1_000, 0)
            .expect("create lan invite");
        assert!(invite_uri.starts_with("rimeflow://lan-pair?data="));

        let (_join_payload, join_uri) = lock(&bob_client)
            .accept_lan_invite(bob.clone(), &invite_uri, 2_000)
            .expect("accept lan invite");
        assert!(join_uri.starts_with("rimeflow://lan-pair-join?data="));

        let info = lock(&alice_client)
            .inspect_lan_join(&join_uri)
            .expect("inspect join");
        assert_eq!(info.device_id, bob.device_id);
        assert_eq!(info.display_name, "Bob LAN");

        let (confirm_uri, peers) = lock(&alice_client)
            .confirm_lan_join(&join_uri, 3_000)
            .expect("confirm lan join");
        assert!(confirm_uri.starts_with("rimeflow://lan-pair-confirm?data="));
        assert_eq!(peers.len(), 2);
        assert!(lock(&alice_client)
            .confirm_lan_join(&join_uri, 3_000)
            .is_err());

        let bob_peers = lock(&bob_client)
            .finish_lan_join(&confirm_uri, 4_000)
            .expect("finish lan join");
        assert_eq!(bob_peers.len(), 2);
        assert!(lock(&alice_client).status().has_roster);
        assert!(lock(&bob_client).status().has_roster);
        assert!(lock(&alice_client).state().server_url.is_empty());
        assert!(lock(&bob_client).state().token.is_empty());

        lock(&alice_client).set_sync_clipboard(true);
        lock(&bob_client).set_sync_clipboard(true);
        let alice_runtime =
            DirectRuntime::start(Arc::clone(&alice_client), 0, -1).expect("alice runtime");
        let bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime");
        alice_runtime
            .connect_manual(&bob.device_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("connect");
        assert!(wait_until(Duration::from_secs(5), || {
            bob_runtime.connected_peers().contains(&alice.device_id)
        }));

        let (delivered, requests) = alice_runtime
            .dispatch_clipboard("serverless-lan", now_unix_ms(), None)
            .expect("dispatch");
        assert_eq!(delivered, vec![bob.device_id.clone()]);
        assert!(requests.is_empty());
        let mut events = Vec::new();
        assert!(wait_until(Duration::from_secs(3), || {
            events.extend(bob_runtime.drain_events(32));
            events.iter().any(|event| {
                event.get("type").and_then(Value::as_str) == Some("clipboard")
                    && event["item"]["payload"]["text"] == "serverless-lan"
            })
        }));
    }

    #[test]
    fn third_member_is_learned_from_roster_and_syncs_directly() {
        let alice = generate_identity("Alice LAN", Platform::Macos).expect("alice");
        let bob = generate_identity("Bob LAN", Platform::Windows).expect("bob");
        let carol = generate_identity("Carol LAN", Platform::Macos).expect("carol");
        let alice_client = Arc::new(Mutex::new(
            SyncClient::new(ClientState::default()).expect("alice client"),
        ));
        let bob_client = Arc::new(Mutex::new(
            SyncClient::new(ClientState::default()).expect("bob client"),
        ));
        let carol_client = Arc::new(Mutex::new(
            SyncClient::new(ClientState::default()).expect("carol client"),
        ));

        lock(&alice_client)
            .init_local_owner(alice.clone(), 1_000)
            .expect("init owner");

        let (_invite, invite_uri) = lock(&alice_client)
            .create_lan_invite(1_000, 0)
            .expect("invite b");
        let (_join, join_uri) = lock(&bob_client)
            .accept_lan_invite(bob.clone(), &invite_uri, 2_000)
            .expect("accept b");
        let (confirm_uri, _) = lock(&alice_client)
            .confirm_lan_join(&join_uri, 3_000)
            .expect("confirm b");
        lock(&bob_client)
            .finish_lan_join(&confirm_uri, 4_000)
            .expect("finish b");

        let (_invite_c, invite_uri_c) = lock(&alice_client)
            .create_lan_invite(5_000, 0)
            .expect("invite c");
        let (_join_c, join_uri_c) = lock(&carol_client)
            .accept_lan_invite(carol.clone(), &invite_uri_c, 6_000)
            .expect("accept c");
        let (confirm_uri_c, alice_peers) = lock(&alice_client)
            .confirm_lan_join(&join_uri_c, 7_000)
            .expect("confirm c");
        assert_eq!(alice_peers.len(), 3);
        let carol_peers = lock(&carol_client)
            .finish_lan_join(&confirm_uri_c, 8_000)
            .expect("finish c");
        assert_eq!(carol_peers.len(), 3);
        assert!(carol_peers
            .iter()
            .any(|peer| peer.device_id == bob.device_id));
        assert!(lock(&carol_client)
            .active_recipient_peers()
            .expect("carol peers")
            .iter()
            .any(|peer| peer.device_id == bob.device_id));

        for client in [&alice_client, &bob_client, &carol_client] {
            lock(client).set_sync_clipboard(true);
        }
        let alice_runtime =
            DirectRuntime::start(Arc::clone(&alice_client), 0, -1).expect("alice runtime");
        let bob_runtime =
            DirectRuntime::start(Arc::clone(&bob_client), 0, -1).expect("bob runtime");
        let carol_runtime =
            DirectRuntime::start(Arc::clone(&carol_client), 0, -1).expect("carol runtime");

        alice_runtime
            .connect_manual(&bob.device_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("connect owner");
        assert!(wait_until(Duration::from_secs(5), || {
            lock(&bob_client)
                .state()
                .peers
                .iter()
                .any(|peer| peer.device_id == carol.device_id)
        }));
        assert!(lock(&bob_client)
            .active_recipient_peers()
            .expect("bob peers")
            .iter()
            .any(|peer| peer.device_id == carol.device_id));

        carol_runtime
            .connect_manual(&bob.device_id, "127.0.0.1", bob_runtime.tcp_port)
            .expect("connect carol");
        assert!(wait_until(Duration::from_secs(5), || {
            bob_runtime.connected_peers().contains(&carol.device_id)
                && carol_runtime.connected_peers().contains(&bob.device_id)
        }));

        let (delivered, requests) = carol_runtime
            .dispatch_clipboard("three-device-lan", now_unix_ms(), None)
            .expect("dispatch");
        assert!(delivered.contains(&bob.device_id));
        assert!(requests.is_empty());

        let mut events = Vec::new();
        assert!(wait_until(Duration::from_secs(3), || {
            events.extend(bob_runtime.drain_events(32));
            events.iter().any(|event| {
                event.get("type").and_then(Value::as_str) == Some("clipboard")
                    && event["item"]["payload"]["text"] == "three-device-lan"
            })
        }));
    }
}

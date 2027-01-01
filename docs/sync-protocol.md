# RimeFlow 同步协议 v1（Phase 1 实现）

## 1. 状态

本文描述实现于 `packages/protocol`、`packages/sync-core` 和 `server/` 的协议 v1。
Phase 1 已实现设备注册、一次性邀请配对、设备管理/撤销、端到端加密信封、离线队列、
ACK 游标和 WebSocket 实时转发；Phase 2 在 Android 端通过 JNI 调用同一 Rust 密码核心。
词库同步（Phase 3）尚未实现，`/api/v1/meta` 中 `rime_dictionary_sync` 仍为 `false`。

## 2. 密码套件

固定套件标识：`x25519-xchacha20poly1305-sha256-v1`。客户端只使用 Rust 公共核心的
成熟原语实现，不自行设计算法：

- 设备身份：Ed25519 签名密钥对（32 字节 seed）。`device_id = "dev_" + hex(SHA-256("rimeflow-device-id-v1:" || ed25519_pub)[0..16])`。
- 配对加密密钥：每台设备一组静态 X25519 密钥对。
- 两两会话密钥（pairwise key）：
  `HKDF-SHA256(ikm = X25519(own_sk, peer_pk), salt = "rimeflow-pairwise-salt-v1", info = "rimeflow-pairwise-v1|" + min(deviceA, deviceB) + "|" + max(deviceA, deviceB))`。
  双端推导同一密钥；全零共享密钥被拒绝。
- 信封加密：XChaCha20-Poly1305，每条消息 24 字节随机 nonce，不重用。
- 编码：公钥/私钥/签名/nonce/密文均为无填充 Base64URL；邀请哈希为 64 位小写 hex。
- 消息按接收设备逐一加密（fan-out），因此服务器无需组密钥即可转发，同时不接触明文。

## 3. 配对流程

1. 邀请方 A 本地生成随机 32 字节 `invite_secret` 与 `invite_id = "inv_" + hex(16 随机字节)`。
   `invite_hash = hex(SHA-256("rimeflow-invite-v1:" + invite_secret))`。
   `invite_payload` 为 JSON：版本、邀请 ID、A 的设备 ID/名称/平台/Ed25519 公钥/X25519 公钥、创建与过期时间。
2. A 调用 `POST /api/v1/pairing/invites`（Bearer 鉴权）登记邀请；有效期 ≤ 15 分钟，默认 10 分钟。
3. 加入方 B 通过二维码/链接或手工输入获得 `invite_id`、`invite_secret`、`invite_payload`。
   B 本地生成自己的身份（不预先注册到服务器），校验证书与有效期后用 Ed25519 对
   `rimeflow-pair-join-v1\n{invite_id}\n{joiner_device_id}\n{joiner_ed25519_pub}\n{joiner_x25519_pub}\n{nonce}\n{sent_at}` 签名，生成 `join_payload`。
4. B 调用 `POST /api/v1/pairing/invites/:invite_id/join`，提交设备字段、`invite_secret`、`join_payload`。
   服务端校验邀请哈希、有效期与状态，创建 `pending` 请求，返回 `request_id` 和一次性 `request_secret`。
5. A 调用 `GET /api/v1/pairing/requests?invite_id=...` 查看请求；确认前必须验证 `join_payload` 签名
   （`rimeflow_core_confirm_invite` 内部完成）。A 对
   `rimeflow-pair-confirm-v1\n{invite_id}\n{group_id}\n{inviter_device_id}\n{joiner_device_id}\n{inviter_ed25519_pub}\n{inviter_x25519_pub}\n{confirmed_at}` 签名生成 `confirm_payload`，调用
   `POST /api/v1/pairing/requests/:request_id/confirm`，并在同一请求体中提交群主签发的 `member_cert`。
6. 服务端在事务内创建 B 的设备记录与访问令牌、持久化 `member_cert` 并消费该邀请。
7. B 轮询 `GET /api/v1/pairing/requests/:request_id?secret=...`；`confirmed` 时一次性取得 `token`、
   `group_id` 与确认载荷，用 A 在邀请中的公钥验证确认签名；后续设备列表同步返回各设备的
   `member_cert`，B 会用 A 的公钥校验成员证书后才会信任该设备。令牌交付后再次轮询不再返回。
8. 未确认、过期、已消费邀请和跨组请求均被拒绝。`invite_secret` 会经 HTTPS 发送给服务端用于兑换邀请，
   因此它是一次性邀请凭证；不得作为长期密钥。低熵人工短码配对（PAKE）属于后续增强项。
9. **群主权限与成员证书（`owner_only`）**：设备组创建者（`device_groups.owner_device_id`）是群主。
   服务端仅允许群主创建配对邀请、确认/拒绝加入请求、撤销成员设备；普通成员调用这些接口返回
   `403 {"error":"owner_only"}`。客户端状态机同样在 `prepare_create_invite`、
   `prepare_confirm_request`、`prepare_revoke_device` 中校验群主身份并返回 `owner_only`。
   桌面端/移动端在确认加入前必须展示并核对加入方 Ed25519 公钥（或指纹），由用户显式批准。

### 3.1 MemberCertificate

成员证书为 UTF-8 JSON（`MemberCertificate`，`packages/protocol`）：

| 字段 | 说明 |
| --- | --- |
| `version` | 协议版本，当前为 `1` |
| `group_id` | 设备组 ID |
| `owner_device_id` | 签发者（群主）设备 ID |
| `device_id` | 成员设备 ID（须等于由 `ed25519_public_key` 推导的 `dev_...`） |
| `ed25519_public_key` / `x25519_public_key` | 成员设备公钥（无填充 Base64URL） |
| `issued_at_unix_ms` | 签发时间（毫秒） |
| `signature` | 群主 Ed25519 对证书 transcript 的签名 |

签名输入为：
`rimeflow-member-cert-v1\n{group_id}\n{owner_device_id}\n{device_id}\n{ed25519_public_key}\n{x25519_public_key}\n{issued_at_unix_ms}`。

校验（`verify_member_cert`）检查版本、`group_id`、签发者与成员设备 ID/公钥绑定、设备 ID 推导以及
群主签名；群主自身以 `group_owner` 公钥固定，不需成员证书。服务端仅存储与下发证书字符串
（确认接口限制 ≤ 16 KiB，非法值返回 `invalid_member_cert`），不持有群主私钥；证书在
`GET /api/v1/devices` 中以 `member_cert` 字段返回，并随设备持久化。

## 4. 信封与签名

`Envelope`（`packages/protocol/src/lib.rs`）字段：

| 字段 | 说明 |
| --- | --- |
| `protocol_version` | `1` |
| `message_id` | `msg_` + 32 位 hex 随机数；幂等键 |
| `kind` | `clipboard`、`keepalive`、`ack`、`dictionary_revision` 等；v1 可选扩展：`direct_signal`、`direct_endpoint`、`group_roster`（需能力协商，客户端当前仅消费/发送 `group_roster`） |
| `sender_device_id` / `recipient_device_id` | 发送与目标设备；Phase 1 始终定向到单台设备 |
| `device_group_id` | 私有设备组 ID |
| `sent_at_unix_ms` / `expires_at_unix_ms` | 时间戳（默认 TTL 7 天，最大 30 天） |
| `body` | `cipher_suite`、`nonce`、`ciphertext`、可选 `associated_data` |
| `signature` | Ed25519，对下述签名输入签名；服务端原样存储 |

规范 AAD（UTF-8）：
`rimeflow-envelope-v1\n{protocol_version}\n{message_id}\n{kind}\n{sender_device_id}\n{recipient_device_id}\n{device_group_id}\n{sent_at_unix_ms}\n{expires_at_unix_ms}`（缺失字段以空串占位）。

签名输入：`rimeflow-envelope-sig-v1\n{AAD}\n{ciphertext_b64}`，由发送设备 Ed25519 私钥签名。
接收端校验：协议版本、发送者与目标设备 ID、发送者签名、套件标识、AEAD 解密。任何元数据或密文篡改
均被拒绝（`invalid_signature` / `authentication_failed`）。

剪贴板明文为 UTF-8 JSON（`ClipboardPayload`）：
`{version:1, content_type:"text_plain", text, digest_sha256, byte_len, copied_at_unix_ms, source_app?}`。

## 5. HTTP API

除 `/healthz`、`/readyz`、`/api/v1/meta`、注册和配对查询外均需
`Authorization: Bearer <device_token>`。错误统一为 JSON `{ "error": "code" }`。

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/healthz`、`/readyz` | 存活与 SQLite 就绪检查 |
| GET | `/api/v1/meta` | `phase: "phase-1"`，能力声明 |
| POST | `/api/v1/devices/register` | 创建新设备组与首台设备，返回 `token`/`group_id` |
| GET | `/api/v1/devices` | 列出同组设备（含公钥、状态与 `member_cert`，不含令牌） |
| PATCH | `/api/v1/devices/:id` | 修改显示名称 |
| DELETE | `/api/v1/devices/:id` | 撤销同组其他设备：状态置 revoked、清理其消息、`group_epoch+1`、关闭其在线连接 |
| POST | `/api/v1/pairing/invites` | 创建邀请（仅群主；普通成员 `403 owner_only`） |
| GET | `/api/v1/pairing/invites/:id` | 查询邀请状态与载荷 |
| POST | `/api/v1/pairing/invites/:id/join` | 兑换邀请并创建待确认请求 |
| GET | `/api/v1/pairing/requests?invite_id=` | 邀请方查看待确认请求（需鉴权） |
| POST | `/api/v1/pairing/requests/:id/confirm` | 群主确认并创建加入设备，提交并持久化 `member_cert`（仅群主） |
| POST | `/api/v1/pairing/requests/:id/reject` | 群主拒绝（仅群主） |
| GET | `/api/v1/pairing/requests/:id?secret=` | 加入方轮询确认结果并一次性取回令牌 |
| POST | `/api/v1/messages` | 提交加密信封；同一发送者重复 `message_id` 幂等返回原 `server_sequence` |
| GET | `/api/v1/messages/pending?after=&limit=` | 拉取游标之后、未过期、目标为本人或组广播的他方消息 |
| POST | `/api/v1/messages/ack` | `{server_sequence}` 单调推进游标 |
| GET | `/api/v1/sync/status` | `latest_sequence`、`cursor`、`pending`、`group_epoch` |

服务端限制与校验：信封 ≤ 256 KiB、剪贴板密文字段上限、邀请 TTL ≤ 15 分钟、待确认请求 TTL 10 分钟、
每设备 300 条/分钟限流、发送者/设备组必须与认证设备一致、收件人必须为同组 active 设备。
过期消息/邀请与待确认请求由定时清理（每 5 分钟）移除。`/api/v1/meta` 的
`capabilities` 额外声明 `direct_signal`、`direct_endpoint`、`group_roster` 布尔能力；
旧服务端缺失字段按不支持处理。

## 6. WebSocket 帧

入口 `GET /ws`。连接后 10 秒内首帧必须为：
`{"type":"hello","protocol_version":1,"token":"...","capabilities":["..."]}`；其中
`capabilities` 可选，为长度 ≤ 32 的字符串数组（元素匹配 `^[a-z0-9][a-z0-9._-]{0,63}$`），
缺失等同空数组，重复项去重，非法值返回 `invalid_capabilities` 并以 `1008` 关闭。
鉴权失败以 `1008` 关闭并返回 `{"type":"error","code":"unauthorized_device"}`。

服务端 → 客户端：

- `hello_ok`：`device_id`、`group_id`、`latest_sequence`、`group_epoch`、`cursor`；
  以及 `server_capabilities`（当前为 `direct.signal.v1`、`direct.endpoint.v1`、
  `group_roster.v1`）与 `peer_capabilities`（按同组在线 active 设备 ID 汇总的已声明能力）。
  旧服务端不返回这两个字段，客户端按空处理。
- `message`：`server_sequence`、`envelope`（仅转发给同组其他 active 设备；定向消息只发给收件人）。
- `pending_result`：`messages`、`latest_sequence`、`cursor`、`acknowledged_sequence`。
- `sent`：`message_id`、`server_sequence`、`duplicate`。
- `acked`：`last_acked_server_sequence`。
- `pong`：`server_time_unix_ms`。
- `error`：`code` 与可选 `status`。

客户端 → 服务端：`hello`、`send`（`envelope`）、`pending`（`after?`/`limit?`）、`ack`（`server_sequence`）、`ping`。
每帧重新校验设备仍为 active；设备被撤销时连接立即收到 `device_revoked` 并以 `1008` 关闭。
单帧上限 300 KiB。日志不记录令牌、明文或密文内容。当前客户端 `hello` 只声明
`group_roster.v1`；`direct_signal` / `direct_endpoint` 已进入服务端白名单与能力声明，
但尚无客户端发送方或消费方，不得在未协商成功时发送。

## 7. 投递、ACK 与排序

- `server_sequence` 单调递增；`device_cursors` 持久化每台设备已确认游标。
- 至少一次投递 + 客户端幂等：客户端以 `message_id` 去重，剪贴板历史按文本合并更新时间。
- 重连后发送 `hello` → `pending`（从本地已确认游标开始）→ 按序处理 → ACK 最高序号。
- 离线消息默认 7 天过期；过期条目在拉取前过滤并由清理任务删除。
- 业务顺序以 `copied_at_unix_ms` 与本地策略判断，不依赖服务器投递顺序。
- 发送端始终通过 HTTPS POST 提交消息（幂等、可重试），WebSocket 负责实时接收与在线状态。

## 8. 平台接入与边界

- 服务端无法解密 `ciphertext`；可见元数据为设备 ID、类型、长度、时间戳与路由。
- **同步默认关闭**：`ClientState.sync_clipboard` 与 `auto_write` 的默认值均为 `false`。关闭
  同步时，`SyncClient::start` 返回 `sync_disabled`，不会启动同步连接；入站剪贴板消息帧
  不会解密、入历史或触发远端自动写入，只确认传输游标而不应用内容；唯一的例外是群主
  签名的 `group_roster` 名单控制消息仍会校验并更新本地名单（不涉及剪贴板内容）。未发送
  队列在关闭时清空，重新开启不会补发关闭期间捕获的剪贴板。自动写入只有在剪贴板同步
  开启时才允许为真。
- 协议 v1 的中继传输仍为 HTTPS/WebSocket；局域网直连作为同一 `Envelope` 的另一种传输
  已实现并通过 Mac↔Windows 真机 C ABI 验证：`packages/sync-core/src/direct.rs` 提供
  Ed25519 钉扎 TLS 1.3、`GroupRoster`、4 字节长度前缀 JSON 帧、`Envelope`/`Receipt`/
  控制帧与 ALPN `rimeflow-direct/1`；`direct_node.rs` 提供 TCP 49871 监听、UDP 49872
  同子网广播发现（`RFD1`，只含设备标签哈希与端口，不是 mDNS）、手动连接、双连接去重、
  直连出站持久化与重连补发。C ABI `rimeflow_client_direct_*` 已导出，macOS/Windows
  客户端已接入；JNI 直连与手动地址 UI 尚未实现；设计见
  [lan-direct-sync.md](lan-direct-sync.md)。
- **无服务器局域网配对（已实现）**：不经过服务端 token/HTTP，复用现有
  invite/join/confirm 签名与 `GroupRoster`，通过三个 URL-safe base64（无填充）JSON
  `{"v":1,...}` 链接在带外交换：
  - `rimeflow://lan-pair?data=...`：群主邀请（`invite_id`、`invite_secret`、
    `invite_payload`，默认 10 分钟有效）；群主首次调用 `init_local_owner` 生成本地
    `group_id`、自身 peer 与初始 `GroupRoster`（不写 server_url/token）。
  - `rimeflow://lan-pair-join?data=...`：加入方 `accept_lan_invite` 生成并签名的 join
    payload（同时带回邀请材料供群主校验）。
  - `rimeflow://lan-pair-confirm?data=...`：群主 `confirm_lan_join` 校验邀请哈希、有效期、
    join 签名后签发 `MemberCertificate`、更新 `GroupRoster` 并返回
    `invite_payload` + `confirm_payload` + `roster`；邀请一次性消费。
  加入方 `finish_lan_join` 校验 confirm 签名、群主身份、名单版本与自身成员证书后才写入
  `group_owner`/`group_id`/peers/roster。C ABI 对应 `rimeflow_client_init_local_owner`、
  `rimeflow_client_create_lan_invite`、`rimeflow_client_accept_lan_invite`、
  `rimeflow_client_inspect_lan_join`、`rimeflow_client_confirm_lan_join`、
  `rimeflow_client_finish_lan_join`；全流程无服务器时也能启动直连并收发剪贴板信封。
- 直连投递与中继共用 `pending_outbox`：发送前先持久化；对端回 `receipt` 后按
  `message_id` 移除；重连时仅重发同一对端尚未确认且未过期的信封，复用原 `message_id`
  与密文，接收端按 `message_id` 去重并仍回执。局域网直连优先，无直连时按现有中继路径
  生成待发送请求；不提供官方公共中继。
- 客户端本地持久化：
  - Android 使用 Android Keystore 加密存储敏感同步状态（AES-GCM；API 21–22 使用 Keystore RSA
    包裹 AES 密钥后以 AES-GCM 加密），普通 `SharedPreferences` 仅保存非敏感开关与显示字段；
    敏感凭据已从云备份与设备迁移规则中排除。Debug 构建允许明文 HTTP 用于本地调试，Release
    禁用 `usesCleartextTraffic`（生产必须使用 HTTPS/WSS）。日志不得输出 token、私钥、邀请密钥
    或剪贴板明文。
  - macOS 使用 Keychain（`kSecClassGenericPassword`，独立 service 标识
    `io.github.tianwening.rimeflow.sync`，`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`）
    保存 `ClientState` JSON；HTTP/WSS 使用 `URLSession`/`URLSessionWebSocketTask`，剪贴板监听
    使用 `NSPasteboard.general.changeCount` 低频轮询，二者均运行在独立工作队列，不阻塞 IMK
    输入线程；自动写入默认关闭。
  - Windows 同步服务使用当前用户作用域 DPAPI（`CryptProtectData`/`CryptUnprotectData`）保存
    `ClientState`（含持久化发件箱），以 `AddClipboardFormatListener` + `WM_CLIPBOARDUPDATE`
    与 `GetClipboardSequenceNumber` 防回环，已接入 `WeaselServer` 工程、生命周期、托盘菜单
    与配对/设备/剪贴板历史对话框；剪贴板复制先进入持久化发件箱，在启动、重连及 15 秒定时
    轮询时通过共享 HTTP 传输补发，配对链接仅写本机剪贴板而不参与同步。
    `rimeflow_sync_core.dll` 由 `scripts/build-windows-sync-core.ps1` 构建并随 RimeFlow 安装包
    分发；已在 Windows 11 主机上用 MSVC 编译 `rimeflow_sync_core.dll` 与 `WeaselServer.exe`，
    并完成 Mac↔Windows 的直连 C ABI 真机联调（自动发现、双向剪贴板、回执、离线入队重连
    补发、双连接去重；中继关闭、无中继请求）。**尚未**打包、安装新版客户端做完整 UI
    端到端验证。
- 配对展示与公钥核对：桌面端配对以 `rimeflow://pair?invite_id=...&invite_secret=...&invite_payload=...&server_url=...`
  链接/二维码传递一次性邀请；无服务器局域网配对使用上述 `rimeflow://lan-pair*` 三步
  链接/二维码，群主在确认前逐字展示加入方设备名、平台、设备 ID 与完整 Ed25519 公钥并要求
  显式确认。`scripts/pair-desktop.py` 仍可辅助自建中继配对生成二维码或配对链接。Android
  当前使用 ZXing 扫描中继 `rimeflow://pair` 二维码并提交加入请求；`lan-pair*` 的 Android
  扫码流程尚未接入。

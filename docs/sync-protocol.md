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
| `kind` | `clipboard`、`keepalive`、`ack` 等枚举字符串 |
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
过期消息/邀请与待确认请求由定时清理（每 5 分钟）移除。

## 6. WebSocket 帧

入口 `GET /ws`。连接后 10 秒内首帧必须为：
`{"type":"hello","protocol_version":1,"token":"..."}`。
鉴权失败以 `1008` 关闭并返回 `{"type":"error","code":"unauthorized_device"}`。

服务端 → 客户端：

- `hello_ok`：`device_id`、`group_id`、`latest_sequence`、`group_epoch`、`cursor`。
- `message`：`server_sequence`、`envelope`（仅转发给同组其他 active 设备；定向消息只发给收件人）。
- `pending_result`：`messages`、`latest_sequence`、`cursor`、`acknowledged_sequence`。
- `sent`：`message_id`、`server_sequence`、`duplicate`。
- `acked`：`last_acked_server_sequence`。
- `pong`：`server_time_unix_ms`。
- `error`：`code` 与可选 `status`。

客户端 → 服务端：`hello`、`send`（`envelope`）、`pending`（`after?`/`limit?`）、`ack`（`server_sequence`）、`ping`。
每帧重新校验设备仍为 active；设备被撤销时连接立即收到 `device_revoked` 并以 `1008` 关闭。
单帧上限 300 KiB。日志不记录令牌、明文或密文内容。

## 7. 投递、ACK 与排序

- `server_sequence` 单调递增；`device_cursors` 持久化每台设备已确认游标。
- 至少一次投递 + 客户端幂等：客户端以 `message_id` 去重，剪贴板历史按文本合并更新时间。
- 重连后发送 `hello` → `pending`（从本地已确认游标开始）→ 按序处理 → ACK 最高序号。
- 离线消息默认 7 天过期；过期条目在拉取前过滤并由清理任务删除。
- 业务顺序以 `copied_at_unix_ms` 与本地策略判断，不依赖服务器投递顺序。
- 发送端始终通过 HTTPS POST 提交消息（幂等、可重试），WebSocket 负责实时接收与在线状态。

## 8. 平台接入与边界

- 服务端无法解密 `ciphertext`；可见元数据为设备 ID、类型、长度、时间戳与路由。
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
    分发；该端已通过 MinGW `-fsyntax-only` 静态检查，尚未在 Windows 主机上进行 MSVC 编译、
    打包与实机联调。
- 配对展示与公钥核对：桌面端配对以 `rimeflow://pair?invite_id=...&invite_secret=...&invite_payload=...&server_url=...`
  链接/二维码传递一次性邀请；`scripts/pair-desktop.py` 可生成二维码或配对链接。Android 使用
  ZXing 扫描该二维码并提交加入请求；群主端在确认前核对加入方 Ed25519 公钥并显式批准。

# RimeFlow 同步协议

## 1. 状态与目标

本文定义协议 v1 的设计边界和当前骨架字段。**Phase 0 尚未实现配对、认证、加密、消息路由或
离线同步**；`rimeflow-protocol` 中的类型只用于后续开发和兼容性测试。

目标：

- 设备组之间进行私有同步，不要求用户注册账号。
- 服务端可验证设备身份、组权限和路由，但无法读取业务明文。
- 支持实时 WebSocket、断线重连、离线消息、幂等 ACK 和旧消息过期。
- 协议可独立版本化，客户端升级后能与受支持的服务端互操作。
- 元数据最小化，日志不包含载荷明文。

## 2. 传输

- 基础连接：HTTPS，WebSocket 使用 WSS。
- 当前服务端入口：
  - `GET /healthz`：进程存活。
  - `GET /readyz`：SQLite 可用性。
  - `GET /api/v1/meta`：服务/协议版本和当前能力声明。
  - `GET /ws`：WebSocket 入口；Phase 0 接收后立即以 `1008` 关闭并返回未实现错误。
- 正式协议在 `/api/v1` 下增加配对、设备、密钥和同步端点；端口和路径可配置，不写死到客户端。

## 3. 信封

当前 Rust 结构位于 `packages/protocol/src/lib.rs`：

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `protocol_version` | `u16` | 当前为 `1` |
| `message_id` | string | 全局唯一随机/有序 ID，用于去重与 ACK |
| `kind` | enum | `pairing_invite`、`pairing_accept`、`pairing_confirm`、`clipboard`、`dictionary_revision`、`ack`、`keepalive` |
| `sender_device_id` | string | 发送设备稳定 ID |
| `recipient_device_id` | string/null | 定向消息的目标设备；组广播可为空 |
| `device_group_id` | string/null | 私有设备组 ID；配对完成前可为空 |
| `sent_at_unix_ms` | int64 | 客户端记录的发送时间 |
| `expires_at_unix_ms` | int64/null | 服务端和客户端都应执行的过期时间 |
| `body` | object | `cipher_suite`、`nonce`、`ciphertext`、可选 `associated_data` |

`nonce`、`ciphertext`、`associated_data` 使用无填充 Base64URL 编码。`cipher_suite` 标识后续
确认的成熟算法套件，不因字段名或服务端配置而临时改变语义。

辅助类型：

- `ClipboardMetadata`：内容类型、SHA-256 摘要、字节长度、可选来源应用。
- `RimeSyncMetadata`：数据集类型、名称、设备安装标识、修订、tick、长度和摘要。
- `ClientHello`：协议版本、客户端名称/版本、平台和能力列表。

## 4. 安全边界

- `EncryptedBody` 的业务明文只能在已配对设备中解密；服务端不得保存明文、会话密钥或可解密
  密钥材料。
- `associated_data` 必须绑定至少：协议版本、消息类型、设备组、发送设备、接收设备、消息 ID
  和过期时间。具体编码在密码实现前固定并加入测试向量。
- 服务端可检查路由元数据、大小、过期时间和重复 ID，但不得把时间戳当作唯一认证机制。
- 消息在入队、转发、重试和离线存储时都保持密文。
- `message_id` 用于幂等；重复投递不得产生重复历史、二次写入或重复 ACK 状态。

## 5. 配对流程（待实现）

建议流程：

1. 已授权设备 A 生成高熵、短有效期的一次性邀请，并把邀请包装为二维码或短码。
2. 新设备 B 读取邀请，验证邀请格式和有效期，生成自己的设备身份并提交加入请求。
3. A 本地显示 B 的设备名称、平台和密钥指纹，要求用户明确确认。
4. A、B 通过经过审查的密钥交换完成相互认证；二维码或设备确认提供带外验证，防止中间人。
5. 服务端创建组内成员关系，分配设备 ID；未确认、过期、已使用或来自其他组的邀请一律拒绝。
6. 客户端保存组授权状态和本地私钥句柄，用户可随时撤销。

一次性短码如保留人工输入形式，应使用 PAKE 或等价抗离线暴力猜测机制，不能把低熵短码直接
当普通口令哈希。具体协议和库在 Phase 1 安全验证后确定。

## 6. 剪贴板消息

1. 设备 A 本地产生新 clipboard event，生成随机 `message_id` 和内容摘要。
2. 根据用户开关与设备权限，对明文进行敏感内容检查和大小限制。
3. 为每个目标设备构造加密载荷，元数据放入 `ClipboardMetadata`。
4. 服务端验证 A 属于目标设备组且有权发送到目标设备；保存密文离线消息并推送。
5. 设备 B 收到后验证版本、组、发送者、接收者、有效期、重放状态和密文认证。
6. B 幂等写入历史并返回 ACK；根据用户设置和冲突策略决定是否自动写入系统剪贴板。

详细去重、循环保护、排序和自动写入策略见 [clipboard-sync.md](clipboard-sync.md)。

## 7. Rime 词库消息

1. 客户端在本机安全执行 Rime 备份，得到只含用户数据的快照/清单。
2. `RimeSyncMetadata` 描述数据集、安装标识、修订/ tick、摘要和长度，内容被分块加密。
3. 服务端只保存加密块和路由元数据，不解析 YAML 或用户词库。
4. 接收端校验版本、摘要、分块完整性和空间限制，再写入隔离暂存区。
5. 客户端只调用 Rime 快照合并机制并入本地用户库，不覆盖正在使用的 LevelDB 文件。
6. 合并结果、失败、冲突和备份状态通过 ACK/状态消息返回。

详细兼容性见 [rime-dictionary-sync.md](rime-dictionary-sync.md)。

## 8. 投递、ACK 与离线

- 语义：至少一次投递 + 幂等接收，达到业务上的只处理一次。
- 服务端为每个设备组/设备分配单调递增的游标 `server_sequence`。
- 客户端确认游标以前的消息后才允许服务端清理离线副本。
- 离线消息带 TTL，过期后返回明确过期错误，不静默当成功。
- 重连后先认证、交换游标、拉取缺失消息，再恢复实时流。
- 网络重试使用指数退避和抖动；客户端在收到永久错误（如设备被移除、密钥版本过低）时停止
  无意义重试。
- 服务端重启不能导致游标回退；关键状态在 SQLite 事务中提交。

## 9. 顺序与冲突

- 服务端游标只保证传输顺序，不代表业务数据的因果新旧。
- 剪贴板事件使用带设备 ID 的逻辑时钟（HLC 或等价全序）比较，禁止仅依赖墙钟。
- 同一事件的重复、乱序与延迟副本只能更新历史记录，不能自动覆盖更新的本地系统剪贴板。
- Rime 用户词典保留每台设备的安装标识和快照，合并交给 librime 的 `UserDbMerger`。
- 配置类数据的结构化三方合并属于 Phase 3，不能在协议层默认为“最后写入覆盖”。

## 10. 错误模型

后续 C ABI、服务端 JSON 和客户端状态使用稳定代码：

- `unauthorized_device`
- `device_revoked`
- `group_mismatch`
- `pairing_expired`
- `pairing_already_used`
- `unsupported_protocol_version`
- `unsupported_cipher_suite`
- `message_expired`
- `message_too_large`
- `replay_detected`
- `rate_limited`
- `temporary_unavailable`

面向用户的文案可本地化，但日志和指标不得包含载荷明文。

## 11. 兼容策略

- `protocol_version` 只在大版本不兼容时递增；兼容新增字段必须可忽略。
- 服务端通过 `/api/v1/meta` 声明能力和支持版本，客户端启动时协商。
- v1 新客户端在旧服务端缺少必需能力时，应保持本地离线输入和历史正常，并显示明确升级提示。
- 新客户端遇到未知 `kind` 时忽略具体业务并保留诊断状态，不执行未知行为。
- 每个协议变更都要更新 `tests/protocol` fixture 和兼容性测试。

## 12. 待安全评审项

- 密码套件和成熟密码库选择。
- 设备身份、配对、组密钥/配对密钥分发和轮换流程。
- 元数据最小化及是否支持隐藏发送者/内容类型。
- 分块与压缩顺序，防止压缩侧信道。
- 服务端游标清理、TTL、配额与限流参数。
- 协议模糊测试、重放测试和跨语言消息向量。

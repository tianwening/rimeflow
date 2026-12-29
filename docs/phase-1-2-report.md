# Phase 1 / Phase 2 实施与验证报告

日期：2026-12-29（本机时间）

## 1. 本轮完成内容

### 服务端（`server/`，TypeScript + Hono + SQLite）

- 新增 Migration v2：`device_groups`、`devices`、`pairing_invites`、`pairing_requests`、
  `messages`、`device_cursors`。
- 新增 `auth.ts`（Bearer 令牌哈希查询、常量时间比较、鉴权中间件）、`validation.ts`
  （信封字段、大小、TTL、类型校验）、`pairing.ts`（一次性邀请/加入/确认/拒绝/轮询）、
  `devices.ts`（列表、重命名、撤销与 epoch 递增）、`sync.ts`（消息发送、幂等去重、
  待领取查询、ACK 游标、状态统计、每设备 300 条/分钟限流）、`hub.ts`（同组在线连接、
  定向/广播路由、撤销时踢下线）、`messages.ts`（HTTP 路由）、`ws.ts`（首帧 hello 鉴权、
  send/pending/ack/ping、错误码、10 秒握手超时）。
- `/api/v1/meta` 更新为 `phase: "phase-1"`，能力：`pairing: true`、`clipboard_sync: true`、
  `rime_dictionary_sync: false`。
- 定时清理（5 分钟）：过期消息、未消费过期邀请及其待确认请求。
- 安全：服务端只存储密文信封与路由元数据；不记录令牌/密文；跨组读写全部拒绝。

### Rust 公共核心（`packages/sync-core`、`packages/protocol`）

- 协议结构扩展：`PairingInvitePayload`、`PairingJoinPayload`、`PairingConfirmPayload`、
  `ClipboardPayload`、`Envelope.signature`。
- 新密码实现（`crypto.rs`）：Ed25519 设备身份/签名、X25519 静态 ECDH + HKDF-SHA256
  两两密钥、XChaCha20-Poly1305、规范 AAD、配对签名与验证、
  `seal_envelope` / `open_envelope`。
- C ABI（`ffi.rs` + `include/rimeflow_core.h`）：`rimeflow_core_free_string` 以及
  `generate_identity`、`create_invite`、`accept_invite`、`confirm_invite`、`verify_confirm`、
  `seal_envelope`、`open_envelope` 的 JSON 接口；错误码 JSON 输出；`catch_unwind` 防护。
- Android JNI（`jni_bridge.rs`，仅 `target_os = "android"` 编译）：7 个 Kotlin 可调用
  native 方法。
- 示例 CLI 对端（`examples/rimeflow_peer.rs`）：register/invite/serve-pair/devices/
  send-clipboard/pull/status，用于端到端联调（也作为桌面端参考实现）。
- 单元测试 14 项（身份、加解密往返、nonce 唯一、篡改拒绝、错误收件人/发送者、
  配对签名绑定、过期、邀请哈希、FFI 往返）+ 协议 1 项。

### Android（`clients/android`，Trime Fork）

- 新包 `com.osfans.trime.rimeflow`：
  - `RimeFlowNative.kt`：加载 `librimeflow_sync_core.so` 的 JNI 声明。
  - `RimeFlowStore.kt`：应用私有 SharedPreferences（服务器、身份、令牌、设备组、游标、
    设备列表、待确认加入状态、同步开关）。
  - `RimeFlowApi.kt`：基于 `HttpURLConnection` 的 REST 客户端（不使用额外 JSON 库）。
  - `RimeFlowPairing.kt`：初始化/注册、邀请、加入、轮询确认、确认请求。
  - `RimeFlowSyncManager.kt`：OkHttp WebSocket（hello/pending/ack/重连退避、鉴权失败停止）、
    HTTP 发送信封、逐设备扇出加密、`message_id` 去重、自动写入系统剪贴板（带回环抑制）、
    远端历史写入 Trime `clipboard.db`、状态回调。
  - `RimeFlowActivity.kt`：原生程序化 UI（服务器/设备名、注册、创建邀请、查询/确认请求、
    加入/轮询、同步开关、自动写入开关、发送测试剪贴板、状态与设备信息；支持 intent
    extras 与 `rimeflow://pair?...` 查询参数预填）。
- 与上游最小集成：`ClipboardHelper` 增加 `insertRemote` 并在本地剪贴板采集后回调
  `RimeFlowSyncManager.onLocalClipboard`；`TrimeApplication` 初始化 store/manager；
  `TrimeInputMethodService` 生命周期通知；`AndroidManifest.xml` 增加 INTERNET 权限、
  `usesCleartextTraffic="true"`（开发/自托管说明见下）与 `RimeFlowActivity`；`MainFragment`
  增加“RimeFlow 同步”入口；`libs.versions.toml`/`app/build.gradle.kts` 增加 OkHttp 4.12.0。
- 构建脚本：`scripts/build-android-sync-core.sh`（cargo-ndk 生成 `jniLibs/<abi>/librimeflow_sync_core.so`）。

## 2. 实际验证结果

以下结果均为本机实际执行所得；未执行的项目明确标注。

| 项目 | 结果 | 说明 |
| --- | --- | --- |
| `pnpm --dir server typecheck` | 通过 | TypeScript strict |
| `pnpm --dir server test` | 13/13 通过 | 注册/鉴权/配对/隔离/撤销/信封校验/清理/限流/WebSocket |
| `pnpm --dir server build` | 通过 | 输出 `server/dist` |
| `cargo fmt --all` | 通过 | Rust 1.100.1 |
| `cargo clippy --all-targets -- -D warnings` | 通过 | 无告警 |
| `cargo test --workspace` | 15/15 通过 | 协议 1 + sync-core 14 |
| `scripts/verify-macos-ffi.sh` | 通过 | arm64+x86_64 通用静态/动态库；Swift 调用新 C ABI 完成 Ed25519/X25519/XChaCha20 加解密往返 |
| `cargo ndk -t arm64-v8a build --release` | 通过 | 产物含 16KB 对齐段（`0x4000`），939 KB |
| Trime `:app:assembleDebug`（全部 ABI） | 失败（上游/NDK 30） | `armeabi-v7a` 下 `lua5.4/liolib.c` 的 `fseeko/ftello` 未声明；与 RimeFlow 改动无关 |
| Trime `:app:assembleDebug -Pandroid.injected.build.abi=arm64-v8a` | 通过 | 生成 21 MB Debug APK，内含 `lib/arm64-v8a/librimeflow_sync_core.so` 与 `librime_jni.so` |
| 模拟器安装 + 默认输入法设置 | 通过 | `emulator-5554`，Android 15 (API 35, google_apis arm64)；`adb install -r -t` 成功；`ime enable/set com.osfans.trime.debug/...TrimeInputMethodService` 成功 |
| RimeFlowActivity 渲染 | 通过 | uiautomator 输出全部控件与设备信息 |
| Android 注册设备（JNI + HTTP） | 通过 | 生成 `dev_018ab...`、`grp_8081...`；服务器设备列表 1 台 |
| 双端配对（CLI 邀请/Android 加入） | 通过 | Android 提交 join → CLI `serve-pair` 签名确认 → Android 轮询验证 confirm 并取得 token；CLI 输出 `confirmed_device_id`、`devices: 2` |
| WebSocket 连接 | 通过 | Android 状态显示“已连接”，`hello_ok` 后拉取 pending |
| CLI → Android 剪贴板 | 通过 | CLI 发送 seq=1；Android 状态“已同步来自 CLI Mac 的剪贴板”（JNI 解密成功） |
| Android → CLI 剪贴板 | 通过 | 点击测试按钮；CLI `pull` 解密得到 seq=2、文本与 SHA-256 摘要 |
| 自动写入系统剪贴板 | 通过 | 开启开关后 CLI 发送 `AutoWrite check 888`；在 EditText 执行粘贴得到该文本 |
| 离线补发/重连/撤销踢下线 | 仅服务端单测通过 | 模拟器端未做断电/杀进程/撤销后的端到端复测 |
| Trime 原版输入与九宫格/全键盘 | 未验证 | 未在模拟器完成 Rime 部署、方案加载与实际键入验证；需后续人工/自动化验证 |
| macOS Squirrel 客户端集成 | 未完成 | 仅完成 Rust 核心 macOS FFI 验证；Squirrel App 内的剪贴板监听、菜单、设置与 UI 未接入 |
| Windows Weasel 客户端集成 | 未完成 | Windows 主机已关机，无法远程构建/验证；客户端同步模块未编写 |

## 3. 模拟器端到端证据（可复现路径）

1. 启动服务端：`RIMEFLOW_DATA_DIR=/tmp/rimeflow-dev-data node server/dist/index.js`
   （监听 `127.0.0.1:8787`；模拟器经 `10.0.2.2:8787` 访问）。
2. 编译核心与对端：`cargo build --example rimeflow_peer -p rimeflow-sync-core`。
3. 启动模拟器（AVD `rimeflow_api35`，system image `android-35;google_apis;arm64-v8a`）。
4. `scripts/build-android-sync-core.sh arm64-v8a`，构建 APK：
   `./gradlew :app:assembleDebug -Pandroid.injected.build.abi=arm64-v8a`。
5. `adb install -r -t app/build/intermediates/apk/debug/com.osfans.trime-v3.3.13-2-g1232fe14-arm64-v8a-debug.apk`。
6. CLI：`rimeflow_peer --state /tmp/state.json register "CLI Mac" macos http://127.0.0.1:8787`；
   `invite`；`serve-pair <invite_id> 240`。
7. 模拟器启动 `RimeFlowActivity` 并传入 `invite_id/invite_secret/invite_payload`
   （或手工输入/二维码链接），点击“提交加入请求”→“查询配对结果”→ 打开“启用 RimeFlow 同步”。
8. CLI `send-clipboard "..."` → 模拟器状态更新并写入剪贴板历史；模拟器点“发送测试剪贴板文本”→
   CLI `pull` 输出解密后的 `ClipboardPayload`。

## 4. 已知限制与风险

1. **Android 明文 HTTP**：`usesCleartextTraffic="true"` 以便模拟器访问本地服务端；生产自托管应使用
   HTTPS/WSS 反向代理，后续应改为仅调试构建允许或网络安全配置白名单。
2. **Android 本地秘密存储**：身份私钥与设备令牌当前保存在应用私有 SharedPreferences（未加密备份），
   尚未用 Android Keystore 包裹；需在后续安全加固中处理并关闭备份。
3. **Android 32 位 ABI 构建**：librime-lua 的 `fseeko/ftello` 在 NDK 30 + armeabi-v7a 下编译失败；
   本轮只验证 arm64-v8a。需向上游确认或提供 patch 后再构建全 ABI。
4. **Trime 实际输入体验未验证**：未验证九宫格/全键盘、Rime 部署与候选；仅验证安装、默认输入法、
   RimeFlow 模块与剪贴板同步。
5. **离线/重连/撤销端到端**：服务端有单测覆盖；Android 端重连与离线补发仅实现，未做模拟器断网复测。
6. **自动写入冲突**：当前策略是收到远端内容时如开启开关则写入系统剪贴板，并以 1.5 秒文本去重与
   ignore marker 防止回环；尚缺“本地更新复制优先/时间戳比较”的细化冲突策略。
7. **配对传输机密性**：`invite_secret` 经 HTTPS 提交给服务器兑换；服务器可见邀请凭证但不接触业务明文。
8. **密钥轮换**：设备撤销会递增 `group_epoch` 并清理该设备消息；尚未实现自动重新协商/轮换所有历史两两密钥。
9. **桌面客户端（macOS/Windows）未接入**：Phase 1 的桌面端 UI、系统剪贴板监听、菜单入口尚待完成。

## 5. Phase 1/2 剩余工作

- macOS：接入 Rust 核心（C ABI 已可用），轮询 `NSPasteboard.general.changeCount`，Keychain 存储身份/令牌，
  `URLSessionWebSocketTask` 重连，Squirrel 菜单中的配对/历史/开关入口，以及独立设置窗口。
- Windows：Weasel 侧独立同步模块（剪贴板监听、DPAPI、WinHTTP/WebSocket、托盘/Deployer 入口），
  待 Windows 主机可用后编译并实机验证。
- Android 待办：全 ABI 构建修复、Keystore 存储加固、九宫格/全键盘真机回归、断网/重连/撤销复测、
  键盘工具栏中的剪贴板来源展示、二维码扫描、Release Keystore 签名。
- Phase 3：Rime 用户词库/词频/配置同步（原生 sync 机制、雾凇拼音与九宫格兼容性、冲突合并）。

## 6. 后续更新：Android 同步状态机统一到 Rust 核心（2026-12-29）

上述报告中的 `RimeFlowApi.kt` 与 Kotlin 版 `RimeFlowSyncManager` 状态机已移除，Android
改为通过 JNI 直接驱动与 macOS / Windows 相同的 `RimeFlowClient`（`rimeflow_client_*`）：

- `packages/sync-core/src/jni_bridge.rs`：新增 36 个 `client*` JNI 方法（与 C ABI 一一对应），
  重编 `librimeflow_sync_core.so`（arm64-v8a，43 个导出符号）。
- Android：新增 `RimeFlowCore.kt`（句柄、同步调用、状态快照持久化）与 `RimeFlowHttp.kt`
  （执行核心返回的 `HttpRequest`）；`RimeFlowSyncManager.kt` 仅保留 OkHttp WebSocket/HTTP
  传输、剪贴板与历史写入、状态文案；`RimeFlowPairing.kt` 只执行核心构建的配对请求；
  `RimeFlowStore.kt` 新增 `client_state_json` 快照并兼容折叠旧版分散字段；删除 `RimeFlowApi.kt`。
- 模拟器实测（Android 15 API 35 / `emulator-5554`，`/tmp/rimeflow-dev-data` 服务端 +
  Rust CLI 对端）：新配对流程成功（`prepareRegister`/`prepareJoinInvite`/`applyJoin`/
  `applyJoinStatus`/`refreshPeers`）；WebSocket 连接、双向剪贴板同步（游标 1、2、3、4、5）、
  自动写入系统剪贴板与回环抑制、断线检测（`连接断开，重试中…`）与重连恢复（`已连接`）、
  设备撤销（`设备未授权，请重新配对`）均通过；重装后从 `client_state_json` 恢复状态、以及
  删除 `client_state_json` 仅保留旧字段的迁移路径均验证通过。
- 构建与检查：`cargo clippy -p rimeflow-sync-core -- -D warnings`、`cargo test -p rimeflow-sync-core`
  （24 passed）、`cargo fmt --check`、`spotlessCheck`、`:app:testDebugUnitTest`、
  `:app:assembleDebug -Pandroid.injected.build.abi=arm64-v8a` 全部通过。

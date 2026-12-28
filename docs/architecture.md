# RimeFlow 总体架构

## 1. 架构原则

1. **原生输入优先**：Windows、macOS、Android 分别使用原生输入法框架，不引入 Flutter、
   Electron 或 React Native 替换主体。
2. **统一引擎**：三端保留 librime，不在 Phase 0 修改其核心源码。
3. **公共逻辑下沉**：同步状态、设备身份接口、加密边界、协议和重连逻辑放在 Rust 公共核心。
4. **平台能力留在原生层**：系统剪贴板、权限、输入法生命周期、安全存储、UI 和后台调度由
   各平台原生适配层负责。
5. **关键输入链路隔离**：网络、加密、磁盘整理和同步调度运行在独立任务或进程中，不阻塞输入线程。
6. **可更新与可复现**：客户端是独立 Fork，主仓库固定 commit，公共模块按版本发布。

## 2. 总体结构

```mermaid
flowchart LR
    subgraph Clients[原生客户端]
        W[Windows Weasel\nC++ / TSF / librime]
        M[macOS Squirrel\nSwift / IMKit / librime]
        A[Android Trime\nKotlin / IME Service / JNI / librime]
        WA[原生适配层\n剪贴板 / 菜单 / 设置 / 安全存储]
        W --> WA
        M --> WA
        A --> WA
    end

    subgraph Public[RimeFlow 公共模块]
        CORE[Rust Sync Core]
        PROTO[rimeflow-protocol\n版本化数据结构]
        PROTO --> CORE
    end

    subgraph Server[自托管服务端]
        API[Hono HTTP API\n设备认证 / 配对 / 限流]
        WS[WebSocket\n消息路由 / ACK]
        DB[(SQLite\n设备 / 组 / 加密离线消息)]
        API --> DB
        WS --> DB
    end

    WA -->|C ABI / Swift FFI / JNI| CORE
    CORE -->|HTTPS / WSS| API
    CORE -->|WSS| WS
```

## 3. 客户端模块

### 3.1 Windows（Weasel）

已核实的上游模块：

- `WeaselTSF`：TSF 文本服务、按键接收和文本提交。
- `WeaselIPC` / `WeaselIPCServer`：输入法客户端与后台服务间 IPC。
- `WeaselServer`：常驻服务、系统托盘、部署与维护任务协调。
- `WeaselDeployer`：方案、样式设置、词库管理与 Rime 用户数据同步入口。
- `WeaselUI`：候选窗口及绘制。
- `WeaselSetup`：TSF 注册、安装选项和卸载辅助。
- `RimeWithWeasel`：librime 与 Weasel 的桥接。

建议的 RimeFlow 接入点：

- 设置入口复用 `WeaselDeployer` 的原生资源/对话框体系，增加独立“RimeFlow”页面。
- 剪贴板同步运行在独立后台进程或受控服务边界内；不要让 TSF 按键回调直接调用网络或加密。
- 通过本地 IPC/共享状态把历史查询和配对状态提供给 Tray/Deployer。
- TSF 注册必须有独立 CLSID、Profile GUID、注册表路径、服务名和用户目录，避免覆盖原版 Weasel。

### 3.2 macOS（Squirrel）

已核实的上游模块：

- `SquirrelInputController`：`IMKInputController`，负责按键、候选、输入上下文和输入法菜单。
- `SquirrelApplicationDelegate`：Rime 初始化、设置、部署、同步、通知与更新生命周期。
- `SquirrelPanel` / `SquirrelView` / `SquirrelTheme`：候选面板原生绘制。
- `InputSource`：输入源注册、启用和选择。
- `Main`：输入法服务启动与命令行入口。

建议的 RimeFlow 接入点：

- 输入法菜单增加 RimeFlow 子菜单或“设置/剪贴板历史”入口。
- 原生设置窗口使用 Swift/AppKit；公共核心只暴露状态与动作 API。
- 剪贴板监听放在独立同步 service/helper 中，避免 `IMKInputController` 与网络生命周期绑定。
- 保留现有更新机制前先隔离 RimeFlow 自己的 Feed URL、Bundle ID、连接名和输入源 ID。

### 3.3 Android（Trime）

已核实的上游模块：

- `ime/core/TrimeInputMethodService.kt`：输入法服务生命周期与输入视图。
- `ime/core/InputView.kt`、`ime/bar`、`ime/keyboard`、`ime/candidates`：键盘与候选 UI。
- `daemon/RimeDaemon.kt`：管理 librime 会话与维护任务。
- `ime/window/BoardWindowManager`：剪贴板、候选、分段等面板窗口。
- `data/db/ClipboardHelper.kt`：现有本地剪贴板监听、去重和历史落库。
- `data/prefs/AppPrefs.kt`：`PreferenceDelegate` 配置系统。
- `ui/main/settings`：基于 AndroidX Preference 的设置页面。
- `app/src/main/jni/librime_jni`：C++ JNI 桥。

建议的 RimeFlow 接入点：

- 通过 JNI 加载 Rust Sync Core 静态库/动态库，Kotlin 协程只处理异步状态。
- 配对、设备管理和同步设置使用现有 Fragment/Preference 体系，不直接重写整个设置架构。
- 剪贴板面板复用 `BoardWindow`，远端记录通过独立字段/来源显示。
- 后台同步由 WorkManager 与输入法可见生命周期共同驱动，不假设进程常驻。

## 4. Rust 公共核心

### 4.1 职责

- 设备身份和密钥句柄（密钥实际持久化交给原生安全存储）。
- 配对状态机与一次性邀请处理。
- 对载荷加解密、认证和密钥轮换的接口。
- WebSocket 会话、指数退避、心跳、去重与 ACK。
- 离线出站队列、服务器游标、数据版本和冲突策略。
- 剪贴板记录排序/过滤和 Rime 快照同步调度。
- 稳定错误码、取消和超时；不依赖任何平台 UI 框架。

### 4.2 当前 Phase 0 骨架

- `packages/protocol`：`Envelope`、`MessageKind`、`ClipboardMetadata`、`RimeSyncMetadata` 等类型。
- `packages/sync-core`：`CoreConfig`、`Core`、`SyncSnapshot`、`CryptoProvider` 抽象。
- `packages/sync-core/src/ffi.rs`：最小 C ABI 版本查询与调用方缓冲区测试。
- 当前 `SyncPhase` 恒为 `Stopped`，`CryptoProvider` 无实现，不包含网络或业务同步。

### 4.3 FFI 设计

- 所有跨语言边界使用固定宽度整数、明确 UTF-8 长度和稳定的错误码。
- 核心拥有对象生命周期；原生层调用显式 create/free API，禁止跨越 ABI 传递 Rust 分配器释放的指针。
- 异步操作由核心事件队列返回，原生层在自己的主/后台线程消费，核心不回调平台 UI 线程。
- 错误信息不改写业务错误码；敏感数据不放入错误字符串。
- C++ 使用静态库或动态库；Swift 通过 Clang module/C ABI；Android 通过 JNI 包装层加载 `.so`。

## 5. 协议与数据

`rimeflow-protocol` 只定义传输元数据与版本化信封。敏感业务载荷在 `EncryptedBody` 中，服务端
只看到路由与过期所需的最小元数据。字段与消息流程见
[sync-protocol.md](sync-protocol.md)。

## 6. 服务端

服务端由 HTTP API、WebSocket 路由和 SQLite 组成：

- Phase 0 只监听 `/healthz`、`/readyz`、`/api/v1/meta`，`/ws` 明确返回未实现错误。
- SQLite 采用 `better-sqlite3`，Phase 0 只有 `schema_migrations` 与 `server_metadata`。
- 所有业务表须在协议和威胁模型确定后通过版本化迁移加入，优先保存密文与最少元数据。
- 运行容器使用非 root 用户、只读根文件系统、独立数据卷和最小权限。

## 7. 同步拓扑、云端与数据边界

### 7.1 什么数据会离开本机

RimeFlow 是输入法，不是云端键盘记录器。必须明确区分：

- **不上传**：原始按键记录、候选生成过程、输入法组合串、未确认输入、未开启同步时的任何输入内容。
- **默认仅本地**：剪贴板历史、Rime 用户词库、用户词频、自造词、自定义短语和配置。
- **开启同步后上传**：用户明确允许的剪贴板复制事件（Phase 1 仅纯文本），以及 Phase 3 的
  Rime 用户数据快照。两者都在客户端完成端到端加密后才离开设备。
- **服务端可见信息**：设备 ID、设备组、消息类型、时间、密文大小、TTL 和路由所需的少量元数据。
  服务端不能解密剪贴板正文或用户词库明文。
- **云端不是主数据源**：历史主副本保存在各设备本地。服务端只做认证、实时转发和有 TTL 的
  密文离线邮箱；服务端不可用或清空离线队列，不会让本地历史、输入能力或已送达数据丢失。

### 7.2 部署形态

同一套客户端协议支持以下部署形态，服务端地址由用户在设置中配置，不写死官方域名：

| 形态 | 适用场景 | 说明 |
| --- | --- | --- |
| 纯本地模式 | 单机、离线或只需要本地历史 | 不启动同步，不需要任何服务器；输入法完整可用 |
| 用户自托管 VPS / 云服务器 | 跨网络、多设备 7x24 在线 | Phase 1 的一等方案；Docker Compose + Caddy/Nginx TLS |
| NAS / 家庭服务器 / 旧电脑 | 不想租 VPS、设备在家庭或私有网络 | 同一容器部署；无公网 IP 时可通过私有组网或隧道暴露 HTTPS/WSS |
| 纯局域网直连（Phase 5） | 同一局域网设备间离线同步 | mDNS 发现 + 直连 WSS；不依赖公网，跨网段不可用 |
| 可选官方托管或第三方兼容实例（未来） | 不想自行运维的用户 | 同一套自托管代码的可选实例；不强制账号，不是协议前提 |
| 其他同步后端（Phase 5） | 异步备份或词库快照 | 如 WebDAV；不适合实时剪贴板，通过传输抽象按需接入 |

结论：**跨互联网实时同步至少需要一台双方可达的中继/邮箱节点**，但不一定由 RimeFlow 官方
提供，也不一定必须是公网 VPS。个人自用最直接的方案是低配置 VPS 或家里常开设备；仅局域网
场景可以没有云端；完全离线使用则完全不需要服务器。

客户端核心应只依赖一个可配置的 `SyncTransport` 接口（WebSocket 中继为 Phase 1 实现），
避免把服务端地址、部署方式或官方实例写死到协议和业务逻辑中。

## 8. 公共模块版本化与客户端依赖

子模块不能通过 `../../packages` 引用主仓库工作区，否则 Fork 脱离主仓库后无法构建，且结果不
可复现。采用以下双层方案：

1. **正式/集成构建**：主仓库从同一 commit 构建 Rust 库，生成带版本与 SHA-256 的
   `rimeflow-sync-core` 平台产物和头文件，客户端锁文件固定版本。
2. **独立客户端构建**：默认不启用 RimeFlow 集成，直接走上游构建；需要集成时从锁定的
   构建产物目录获取库。只有在主仓库统一构建脚本中才允许通过环境变量注入本地产物。

平台接入建议：

- Windows：CMake/MSBuild 可选项目或独立同步进程链接 `rimeflow_sync_core.lib`。
- macOS：Xcode build phase 嵌入静态库或辅助可执行文件，并对产物签名。
- Android：JNI 包装编译/链接 `lib rimeflow_sync_core.a` 或加载对应 ABI 的 `.so`。

## 9. 性能与线程模型

- **输入路径**：仅做本地状态读取；禁止网络、加密大载荷、Rime 重新部署和同步数据库扫描。
- **剪贴板采样**：Windows/macOS/Android 各自使用系统推荐的轻量监听；macOS 使用低频
  `changeCount` 检查并在应用切换/可见状态时调整频率。
- **同步工作线程**：串行化加密、压缩、网络队列；限制历史扫描和批量快照大小。
- **数据库**：独立连接/线程，短事务；不持有锁跨越网络请求。
- **Rime 部署**：合并后延迟、批量、空闲时触发；同一时刻只允许一个维护者。
- **后台唤醒**：Android 用 WorkManager 约束和输入法可见事件，不依赖常驻进程。

## 10. 故障隔离

- 服务端不可用不影响本地输入；同步状态独立显示并退避重试。
- 加密失败、协议版本不兼容和损坏消息进入隔离状态，不覆盖本地历史或词库。
- Rime 用户词库只通过快照和 `UserDbMerger` 合并；配置冲突保留备份并要求明确策略。
- 客户端升级采用协议版本协商，未知消息类型可忽略并上报本地状态，不导致输入法崩溃。

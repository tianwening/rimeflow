# RimeFlow 路线图与开发任务清单

## Phase 0：初始化及技术验证

| # | 任务 | 状态 | 说明 |
| --- | --- | --- | --- |
| 1 | 检查本地开发环境 | 已完成 | macOS arm64；完整 Xcode 27.3 位于 `/Applications/Xcode.app`（通过 `DEVELOPER_DIR` 使用）；缺少 Docker、Java/Android SDK |
| 2 | 检查 Git 及 GitHub CLI | 已完成 | `gh` 已登录 `tianwening` |
| 3 | 关联 RimeFlow 主仓库 | 已完成 | `origin` 指向 GitHub 主仓库 |
| 4 | 创建三个官方上游 Fork | 已完成 | 独立 Fork，保留完整历史/标签 |
| 5 | 配置 origin 和 upstream | 已完成 | 子模块与脚本可复现配置 |
| 6 | 建立 Git Submodule | 已完成 | 三个客户端递归固定 |
| 7 | 固定初始上游版本及 commit | 已完成 | Weasel 0.18.0 / Squirrel 1.1.2 / Trime 3.3.13；三端 librime 统一到 1.19.0 |
| 8 | 核查上游许可证 | 已完成 | 见 `licensing.md` |
| 9 | 初始化 Rust Sync Core 骨架 | 已完成 | 仅结构、状态、CryptoProvider 边界和 C ABI 版本接口 |
| 10 | 初始化通信协议模块骨架 | 已完成 | 版本化信封和元数据测试 |
| 11 | 初始化 Hono 服务端骨架 | 已完成 | 健康、就绪、元信息；未实现同步 |
| 12 | 建立 Docker Compose 配置骨架 | 已完成 | 非 root、只读根文件系统、数据卷 |
| 13 | 建立初始化和构建脚本 | 已完成 | bootstrap/remotes/pins/build helpers |
| 14 | 建立上游更新脚本 | 已完成 | 仅准备分支，不自动合并/推送 |
| 15 | 建立 GitHub Actions 工作流 | 已完成 | 完整性和三端构建、安全、草稿发布 |
| 16 | 验证 Weasel 原版构建 | 已完成 | CI run `52229807324` 构建通过；另在 Windows 11 实机完成 librime 1.19.0 本地构建、NSIS 打包、固定签名、安装、TSF 输入（`nihao`→`你好`）、卸载和官方 0.18.0 恢复；signed CI `52324039182` 通过，其签名安装包已在 Windows 11 实机完成同样的安装/TSF/卸载/恢复复验；品牌图标签名包（CI `52464474667`）已覆盖安装并在交互会话 1 复验 `nihao`→`你好` 与内置图标资源；带 MOTW 的 SmartScreen 交互、重启后 TSF 持久化、托盘/任务栏可见截图与独立 RimeFlow 标识共存待验证 |
| 17 | 验证 Squirrel 原版构建 | 已完成 | CI run `52231722879` 构建通过；另在本地 Xcode 27.3 完成固定签名 universal 构建、PKG 校验、隔离部署和独立 `RimeFlow.app` 系统安装；独立标识 signed CI `52329148171` 通过；品牌图标签名包 CI `52466292438` 产出的 `RimeFlow-1.1.2.pkg` 已系统安装，并在内建屏 TextEdit 中与官方 Squirrel 分别完成 `nihao`→`你好`；干净注销重登后 TIS/系统设置仍保留输入源，首次真实按键时按需自动拉起并通过输入与共存复测；安装收尾首次使用仍需手动注册/拉起，全新安装首次自动注册与 Gatekeeper/TCC/Keychain 继承待验证 |
| 18 | 验证 Trime 原版构建 | 已完成 | CI run `52230578638`：librime 1.19.0 + 调试链接兼容、4 个 ABI Debug APK 构建通过；真机运行未测 |
| 19 | 验证 Trime 九宫格及全键盘 | 部分完成 | 全键盘 preset 已确认；官方标签无九宫格，RimeFlow 适配的 `rimeflow_t9` 已实现并在 Android 15 模拟器完成基础输入、预编辑拼音化与候选上屏验证；真机与其他 ABI 待测 |
| 20 | 分析设置页面及扩展入口 | 已完成 | 三端入口和原生技术体系已记录 |
| 21 | 分析各平台剪贴板能力 | 已完成 | API、限制和现有实现已记录 |
| 22 | 分析后台服务及生命周期 | 已完成 | Windows/macOS/Android 生命周期约束已记录 |
| 23 | 验证 librime 版本及词库合并兼容性 | 部分完成 | 三端已统一 librime 1.19.0 同一 commit；跨端实际合并仍待 Phase 3 测试 |
| 24 | 验证 Rust FFI/JNI 接入方案 | 部分完成 | 最小 C ABI 与测试已建；macOS arm64/x86_64 通用 `.a`/`.dylib` 已构建，本地 Swift arm64 运行态（静态/动态）与 x86_64 链接通过；CI `macos-ffi`（run `52329585724`，`macos-15-intel`）通过（x86_64 运行态 + arm64 交叉链接）；Squirrel 工程集成与 Android JNI 待 Phase 1/2 |
| 25 | 验证无商业签名安装/运行 | 部分完成 | macOS 生产证书、Secrets、独立钥匙串、DR 稳定性、本地签名构建、signed CI、品牌图标签名包系统安装与干净注销重登回归均通过；Windows 生产证书、Secrets、固定签名、签名安装、TSF 输入与恢复已完成，signed CI 与品牌图标签名包产物均已实机验证；macOS 全新安装首次自动注册、Gatekeeper 图形提示/升级权限继承，Windows 带 MOTW 的 SmartScreen 交互/重启持久化/托盘可见图标，以及 Android Release 签名仍待验证 |
| 26 | 分析共存及迁移方案 | 部分完成 | macOS 已实现独立 Bundle/Input Source/连接名/数据目录，`RimeFlow.app` 已与官方 Squirrel 共存安装在系统目录；Windows 独立 CLSID/GUID、Android applicationId、配置迁移和升级/卸载完善仍未完成 |
| 27 | 建立完整项目文档 | 已完成 | `docs/` 及根文档 |
| 28 | 建立 AGENTS.md | 已完成 | 包含安全、依赖和禁止批量删除规范 |
| 29 | 建立开发任务清单 | 已完成 | 本文件 |
| 30 | 输出技术验证及风险报告 | 已完成 | `docs/phase-0-report.md` |

## Phase 1：桌面端剪贴板同步（进行中）

目标：在 Windows 与 macOS 两个桌面上，通过自托管服务端完成从配对到加密、实时/离线、
自动写入和原生 UI 的完整闭环。

### 1. 安全与协议基线

- 完成正式威胁模型、数据流和密钥生命周期评审。
- 选定并固定成熟密码库/算法套件，建立测试向量和失败向量。
- 定义配对、设备认证、组密钥/设备密钥、撤销与轮换协议。
- 定义协议 v1 错误码、ACK、游标、TTL、大小限制和兼容策略。
- 对端到端加密和服务端授权做独立复核。

### 2. Rust Sync Core

- 设备身份存储适配接口、配对状态机、会话认证。
- 加密/解密、随机数/nonce、AAD 绑定、密钥轮换和撤销。
- WebSocket 客户端、心跳、重连、退避、游标、持久化出站队列。
- 消息去重、重放防护、过期、分块、状态事件和跨平台 C ABI。
- 不阻塞的异步运行时与 FFI 事件桥；单元、属性、模糊和互操作测试。

### 3. 服务端

- SQLite 版本化模型：设备、组、配对邀请、令牌、密文消息、游标、撤销。
- 设备认证、组权限和防 IDOR；配对一次性消费与 TTL。
- WSS 路由、离线密文存储、ACK、清理、限流和配额。
- 日志脱敏、备份/恢复、健康指标和 Docker 部署加固。
- 越权、重放、资源耗尽和数据库泄露测试。

### 4. Windows

- 独立同步进程/模块与安全存储集成。
- 系统剪贴板监听、循环抑制、自动写入和冲突处理。
- WeaselDeployer/托盘中的 RimeFlow 设置、配对、状态和历史面板。
- 全局快捷键、日志/诊断和卸载清理。
- TSF 输入延迟、内存、CPU 和断网基准。

### 5. macOS

- 同步 helper/进程与 Keychain 集成。
- `NSPasteboard.changeCount` 低频监听、权限/隐私提示和自动写入。
- 输入法菜单和原生设置/历史窗口。
- 全局快捷键、日志/诊断和卸载清理。
- 复用已落地的 `RIMEFLOW_BUILD=1` 独立标识与 `~/Library/RimeFlow`，完成 arm64、x86_64
  系统安装、输入源启用、升级后的 TCC/Keychain 行为和与官方鼠须管共存验证。

### 6. 验收和发布门禁

- 两桌面端配对、撤销、密钥轮换和越权测试。
- 文本同步、去重、回环、旧消息、并发、过期、离线恢复测试。
- 服务端 1 核 1 GB / 2 核 2 GB 压测与资源报告。
- 原版输入能力、候选延迟和安装/卸载回归。
- Windows 固定自签名已完成接入、本地与 signed CI 验证，CI 产物已在实机复验；macOS 输入源启用、系统设置可见及干净注销重登回归已通过，继续完成全新安装首次自动注册、系统信任/签名安装说明和更新后的权限继承验证；Android Release 签名未接入前不得发布正式版本。

## Phase 2：Android 接入（进行中）

- Rust Core 的 Android ABI 构建、JNI 包装和安全存储适配。
- Trime 配对、设备管理、设置页面和键盘状态入口。
- 复用并扩展剪贴板 Room 模型、`ClipboardWindow` 和来源显示。
- 可见输入法生命周期、WorkManager、进程被杀后的恢复与补发。
- Android 10+ 剪贴板限制、默认输入法权限和各厂商生命周期真机测试。
- Windows、macOS、Android 三端双向同步、离线、冲突和耗电测试。

## 同步传输增强（默认关闭、局域网优先、自建中继）

这一组工作优先于跨公网无中继 P2P，不改变“同步默认关闭、本地优先”的产品前提：

- **默认关闭（已实现核心语义）**：`ClientState`、Android、macOS、Windows 均改为新状态默认
  不启用剪贴板同步和自动写入；核心关闭时拒绝启动、清空未发送队列、不接收并写入远端内容。
  核心单元测试已覆盖，客户端编译/真机验证状态见“最新进度”。
- **用户自建跨网络中继（已实现并补齐一键交付）**：保留现有自托管 Server 协议 v1，新增
  `scripts/deploy-server.sh`、`deploy/compose.yaml`、`deploy/Caddyfile` 和仓库级
  `.agents/skills/rimeflow-server/SKILL.md`；支持公网域名自动 HTTPS、`--local-only`
  隧道/私有网络接入。真实 VPS/NAS 部署待目标主机实测。
- **局域网直连（核心、桌面配对与直连已实现，完整 UI 验收待完成）**：同一 Wi-Fi 下已
  开启同步的已配对设备通过 UDP 49872 同子网广播发现、TCP 49871 直连，复用现有加密信封、
  回执与待发送队列；双拨号去重、离线入队重连补发和 `receipt` 清理已实现。无服务器配对
  通过 `rimeflow://lan-pair*` 三步带外链接（复用 invite/join/confirm 签名与
  `GroupRoster`）与离线二维码完成，macOS/Windows 配对窗口与状态文案已接入；Mac↔Windows
  真机完成共享核心/C ABI 验证（无服务器配对、自动发现、双向剪贴板、无中继流量）。
  Windows 安装脚本已加入仅 `Private` 配置的 TCP 49871 / UDP 49872 入站规则与卸载清理。
  **尚未完成/验证**：mDNS/DNS-SD、手动地址兜底 UI、Android JNI 直连、`仅局域网`开关、
  安装包实际安装后的防火墙规则与完整点击式 UI 端到端验收。技术方案与验收见
  [lan-direct-sync.md](lan-direct-sync.md)。
- **跨公网无中继 P2P（可选远期的评估）**：仅在至少一侧公网可达或可打洞时有条件可用，
  不替代自建中继，见 [p2p-direct-sync.md](p2p-direct-sync.md)。

## Phase 3：用户词库及词频同步

- 定义可同步数据白名单、安装标识映射、清单和加密分块。
- 接入三端 Rime 原生备份/同步/合并；绝不覆盖实时数据库。
- 词频、自造词、自定义短语、用户配置、方案补丁和 Lua 的冲突策略。
- 计划任务/空闲同步、合并部署节流、备份和恢复。
- 基于统一 librime 1.19.0 进行三端词库快照交叉合并测试。
- 雾凇拼音全拼与九宫格 `t9` 方案适配、处理器/键盘验证和用户库策略。
- 坚果云/WebDAV 检测、迁移、单写者切换和回退。

## Phase 4：产品体验及发布

- Android 九宫格键盘、全键盘切换和候选交互优化。
- Android 大屏兼容（**必做**）：兼容平板、电视端等大屏设备，提供与手机端不同的独立布局与交互适配；详见[Android 大屏兼容设计](android-large-screen.md)。
- 三端品牌、Logo、图标、独立标识、配置目录和共存安装。
- 原生设置、历史面板、主题/无障碍/国际化统一体验。
- 性能优化、安装包体积、电量、安全审计和跨平台集成测试。
- 自签名 CI Secrets、Android Release Keystore、签名轮换备份、安装/升级/卸载和发布文档。
- SBOM、第三方许可证和人工发布审批。

## Phase 5：后续扩展

- iOS 客户端。
- AI 语音输入、本地/云端识别、润色、翻译、纠错和智能短语；分层与在线优先/可选离线边界见[语音输入方案](voice-input-plan.md)。
- Android 手写识别（To Do）：支持在键盘内手写识别文字。
- Android 翻译功能（To Do）：例如输入或说中文，直接转换为英文。
- Android 键盘内 AI 提问（To Do）：接入 AI 能力，允许用户手动填写模型 API Key 并在键盘内直接提问。
- 图片、文件、富文本和结构化剪贴板。
- 主题皮肤、自动更新、跨公网直连（无中继 P2P，规划见
  [p2p-direct-sync.md](p2p-direct-sync.md)）、WebDAV 后端和自定义 AI 模型。

这些能力不得提前引入到 Phase 0/1 的复杂架构中。

## 最新进度（2026-12-29 至 2026-12-30）

- Phase 0：已完成初始化、仓库/子模块、上游原版构建与签名/FFI 验证（见 `phase-0-report.md`）。
- 主干基线 `f23f20f`：已完成群主 `MemberCertificate` 签发/校验、服务端 `owner_only` 权限与
  `member_cert` 持久化、Android ZXing 扫码配对、`scripts/pair-desktop.py`。
- 同步核心与服务端（**已实现并经自动化测试**）：Rust `rimeflow-protocol` / `rimeflow-sync-core`
  已实现协议 v1 与 `SyncClient` 状态机 C ABI；`cargo fmt --check`、`cargo clippy -D warnings`、
  `cargo test` 通过；服务端 `typecheck`、15 项测试与 `build` 通过，覆盖注册、配对、
  `owner_only` / `member_cert`、消息去重/ACK、WebSocket 离线分页补收与撤销。同步核心新增
  持久化已处理消息 ID、远端写入时间、分页 pending 补收和最多 64 条密文发件箱，
  已验证重启去重、延迟旧消息保留历史、离线复制后重连补发和自动写入开关。
- Android（P1-A + P2-B，**部分已实测**）：
  - 已实现 Android Keystore 加密存储敏感同步状态（AES-GCM；API 21–22 使用 Keystore RSA
    包裹 AES 密钥的兼容路径），并从云备份/设备迁移规则中排除；
    旧版明文敏感键在初始化时迁移并清除。
  - Release 默认 `usesCleartextTraffic="false"`，仅 Debug manifest overlay 允许明文本地调试。
  - 针对 32 位 Android（API < 24）librime-lua `fseeko`/`ftello` 编译冲突，已在
    `clients/android/app/src/main/jni/cmake/Rime.cmake` 为 `rime-lua-objs` 目标追加
    `_FILE_OFFSET_BITS=32`（不修改 librime 核心源码）；实际 `armeabi-v7a` 构建尚待验证。
  - 已实测通过：`./gradlew spotlessApply`、`:app:testDebugUnitTest --tests
    'com.osfans.trime.rimeflow.RimeFlowStoreTest'`、`:app:assembleDebug
    -Pandroid.injected.build.abi=arm64-v8a`（注入 ABI 构建的 Debug APK 产物位于
    `clients/android/app/build/intermediates/apk/debug/`，包内仅含 `arm64-v8a` JNI 库）。
  - 2026-12-30 补录：重建 `arm64-v8a` `librimeflow_sync_core.so` 并接入持久化发件箱；
    JNI 导出与 APK 内打包已核对。Android 15 arm64 模拟器完成服务端停止后的离线复制、
    密文落盘无明文泄漏、服务端重启后自动补发及 macOS 测试对端接收；`RimeFlowStoreTest`
    与 `assembleDebug` 通过。
  - 未验证：真机 Keystore 加解密/备份排除回归、`armeabi-v7a` 实际编译、Release APK 签名与构建、
    全 ABI 测试。
- macOS（P0-A，**已实现代码并接入工程，运行态联调见下**）：
  - 已新增 `RimeFlowSyncCore.swift` / `RimeFlowSyncManager.swift` / `RimeFlowSyncStore.swift` /
    `RimeFlowSyncUI.swift` 并加入 `Squirrel.xcodeproj` 与 `Copy RimeFlow sync core` 构建阶段；
    `SquirrelInputController.menu()` 增加「RimeFlow 同步」子菜单；`Main.swift` 启动与
    `SquirrelApplicationDelegate.deploy()` 后触发生命周期刷新。
  - 已实现 Keychain 持久化 `ClientState`、`URLSession`/`URLSessionWebSocketTask` 重连、
    pending 拉取与 ACK、`NSPasteboard.changeCount` 轮询、防回环、自动写入默认关闭；
    所有网络/加解密/剪贴板轮询在专用工作队列执行，不进入 IMK 输入线程。
  - 子菜单按配对状态展示：未配对时只包含添加设备（二维码/配对链接与公钥核对）、
    通过配对链接加入和同步设置入口；配对后包含设备列表/撤销、剪贴板历史、
    自动写入开关、重连与重置。
  - **已实测（Xcode 27.3，2026-12-29 补录）**：`scripts/verify-macos-ffi.sh` 通过（universal
    `librimeflow_sync_core.a/.dylib` 与 arm64 Swift FFI 动态/静态探针）；首次完整
    Release 构建暴露 `Copy RimeFlow sync core` 未声明脚本输出导致 Xcode 脚本沙盒拒绝写入，
    已在 `Squirrel.xcodeproj` 补 `outputPaths` 并改为仅在 `Frameworks` 目录缺失时创建；
    随后 `xcodebuild clean` + `RIMEFLOW_BUILD=1 ARCHS="arm64 x86_64" make package`
    与 `make archive` 以生产固定证书 `RimeFlow Stable Signing` 完成构建/重签/打包：
    `RimeFlow-1.1.2.pkg` 55,849,618 bytes，SHA-256
    `96f8a05ea3bc880b093cf2bfbeea1fe5887bb6cc6b5d5a694a45fff77a1016a4`，
    `.pkg.sha256` 校验通过；`RimeFlow.app`（x86_64+arm64，CDHash
    `679131e569bdb75d8ca9b2211d7f23e8e1604df1`）与内嵌
    `librimeflow_sync_core.dylib`（x86_64+arm64，CDHash
    `626ff84f9d60da95f850d61f12610073aeb826c7`）均为 `flags=0x0(none)`、
    `Authority=RimeFlow Stable Signing`、DR 绑定固定 leaf
    `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`；`codesign --verify --deep --strict`、
    `scripts/verify-macos-app.sh`、`lipo -archs` 与 `RimeFlow --help` 冒烟均通过
    （已启用 `network.client` 与 `disable-library-validation` entitlements）。同时修复旧
    `package/RimeFlow.pkg` 存在时 `make package` 跳过签名 recipe 的问题（包目标改 `.PHONY`），
    并为 `RIMEFLOW_BUILD=1` 增加签名守卫，缺少签名身份时失败而非静默产出 ad-hoc 包。
    本地未设置 `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE`，故该次 `make archive` 跳过 Appcast 生成；
    增量构建目录残留旧 `Rime.icns` 会触发校验失败，已通过干净构建规避。
  - **尚未验证**：将本轮新包实际安装到输入法目录后的 IMK 输入/候选延迟回归、真实 Keychain
    权限与升级继承、带 Secret 的 Appcast 生成本地复测、x86_64 运行态；本轮未改动系统已安装
    `/Library/Input Methods/RimeFlow.app`。
  - 2026-12-30 双架构改造：RimeFlow 的 `make package` / `make archive` 按
    `RIMEFLOW_ARCHS="arm64 x86_64"` 分别构建；`package/thin_app` 在签名前将 app 内
    13 个 Mach-O 全部裁剪为目标架构（含 librime、插件、Sparkle、rime 工具和 Sync Core）。
    已生成并通过严格签名、逐 Mach-O 架构及解包载荷验证的安装包：
    `RimeFlow-1.1.2-arm64.pkg`（68,706,289 bytes，SHA-256
    `fc539415f19298440daebbd5404e31f32a426b60950a000b8512b4a3330d6f5a`）与
    `RimeFlow-1.1.2-x86_64.pkg`（69,014,693 bytes，SHA-256
    `b7b5ec8fc7b0440f1a0e16f1d550ed70ca83e6463ba2f966bbbafb99d4520ec9`）。
    `install-macos.sh` 按原生硬件选择包并支持 `--arch`，两个包 dry-run 均通过；
    `postinstall` 在架构不匹配时明确失败。
  - App 内 `SUFeedURL` 与 `make_archive` 改为架构专属 `appcast-arm64.xml` /
    `appcast-x86_64.xml`；已在临时目录用正式 `make_archive` 流程和本地 Sparkle 私钥
    生成两份 appcast，并由 `sign_update --verify` 与包 SHA-256 校验通过。旧 universal
    包读取的 `appcast.xml` 不再指向新架构包，切换到分架构包需手动重装一次。
  - **尚未验证**：两个新包尚未安装到 `/Library/Input Methods`（仍需管理员授权）；x86_64
    运行态未在本机执行（本机无 Rosetta，待 `macos-15-intel` CI 或 Intel Mac）；真实 Keychain
    继承与系统安装后的 IMK 回归仍待验证。
- Windows（P0-B，**已接线，未编译/未联测**）：同步服务（WinHTTP/WebSocket、DPAPI 状态、
  `AddClipboardFormatListener`/`WM_CLIPBOARDUPDATE` 监听、自动写入系统剪贴板）已加入
  `WeaselServer.vcxproj` 并接入 `WeaselServerApp` 生命周期；已接入 Rust 核心的持久化发件箱
  （`rimeflow_client_queue_clipboard_send` / `rimeflow_client_prepare_outbox_flush` /
  `rimeflow_client_apply_outbox_response`）：剪贴板复制先入 DPAPI 持久化队列，启动、重连及
  15 秒定时器与 WebSocket 连接成功时触发补发，发送线程通过共享 HTTP 传输执行，重启/断网后恢复。
  托盘「RimeFlow 同步」子菜单包含带待发送数量的状态、添加设备（创建邀请）、通过配对链接
  加入、设备与剪贴板历史、剪贴板同步开关、自动写入开关、立即重连，以及
  「按应用输入规则…」入口。新增 `RimeFlowSyncDialogs`：创建/批准一次性邀请并核对 Ed25519
  公钥、粘贴链接加入并显示本机公钥、设备列表/撤销、剪贴板历史/立即拉取/复制所选；配对
  链接只写本机剪贴板，不进入同步。`WeaselDeployer` 新增 `/apprules`，修复
  `std::max<int>` 编译错误，并为 `RIMEFLOW_BUILD=1` 增加 `/utf-8`。
  `scripts/build-windows-sync-core.ps1` 构建
  x64/Win32 `rimeflow_sync_core.dll`，`client-weasel.yml` 在 `RIMEFLOW_BUILD=1` 时调用它，
  `install.nsi` 把 DLL 随安装包分发，签名脚本也纳入该 DLL。同步服务、对话框和
  `AppRulesDialog` 已通过 MinGW 交叉编译器的 `-fsyntax-only` 静态检查、工程 XML 校验与
  `verify-pins.mjs`；Windows 主机当前离线，**尚未经过 MSVC 编译、安装包构建与实机联测**。
- `scripts/pair-desktop.py` 可生成桌面端配对二维码/链接（依赖见
  `scripts/pair-desktop-requirements.txt`；当前主环境未安装 `qrcode`）。
- 按应用输入规则（macOS/Windows，**代码已实现，macOS 已构建验证，Windows 待编译**）：
  进入应用时按本机规则切换 RimeFlow 内部 `ascii_mode`，不持续锁定；手动切换会记录为应用
  覆盖值，优先级为「手动覆盖 > 应用规则 > 全局默认（跟随当前/中文/英文）」。规则仅本地
  保存、不参与同步，Android 不实现。macOS 新增输入菜单入口、原生 AppKit 设置面板与
  `UserDefaults` 存储，并通过 `RIMEFLOW_BUILD=0/1` Debug 构建、规则优先级测试及内建屏
  真实窗口渲染检查；Windows 新增 WeaselDeployer 设置入口与 `/apprules`、托盘入口、
  HKCU 注册表存储、键鼠/托盘手动切换记录，并已用 C++17 内存注册表桩验证规则逻辑，
  但 Windows 主机当前离线，尚需 MSVC 编译与实机联测。
- macOS 皮肤与外观设置（**代码、隔离存储与 librime 配置/会话验证通过；系统安装后的
  真实验证待执行**）：内置宣纸/墨夜、海盐/深海、青岚/松夜、霞光/暮紫、原生蓝/暗夜蓝
  5 组成对浅深皮肤，始终只读保存在应用包内。输入菜单新增「外观与皮肤」子菜单，可快速
  切换跟随系统/浅色/深色、皮肤与横竖排；「管理皮肤…」窗口支持预览、复制、编辑、删除
  用户主题及 3–9 候选数量（默认横向 7）。用户主题仅写入
  `~/Library/RimeFlow/themes/*.yaml`，由 `squirrel.custom.yaml` 的 `__include` 引用；
  当前选择、横竖排写入 `squirrel.custom.yaml`，候选数量写入 `default.custom.yaml`，
  外观模式写入 `rimeflow.yaml`。内置 scheme ID 为保留命名，用户配置里的内置覆盖会在
  写回或重新部署前清理，自定义需复制为用户主题。写入为原子替换，限制在当前用户
  RimeFlow 目录，拒绝符号链接目标，只管理 RimeFlow 自有键，保留其他字段、嵌套映射和
  注释；内置文件哈希不变，损坏的用户配置不会改动内置 `squirrel.yaml`/`default.yaml`。
  隔离测试覆盖内置只读、删除/编辑保护、伪造源路径拒绝、符号链接拒绝、保留覆盖清理、
  损坏主题跳过、未知字段保留、嵌套 patch 保序/覆盖和损坏配置原样保留；librime 1.19.0
  隔离会话已确认
  用户主题 `__include` 可读、`menu/page_size=9` 时 `rime_ice` 上下文返回 9 个候选，且
  损坏 `squirrel.custom.yaml` 仍回退到内置 `rimeflow_ink_light`；可由
  `clients/macos/scripts/verify-theme-rime.sh` 重复执行。系统安装后的真实菜单、编辑窗口
  和候选窗仍待内建屏人工验证。
- P2-A（librime 1.19.0 `.userdb.txt` 快照交叉合并验证）：**同机双实例基础验证完成，
  真实跨平台合并待验证**。macOS arm64 上以两个合成 `installation_id` 运行
  `scripts/verify-rime-dict-sync.sh`，覆盖双方新增、同词学习、重复恢复/导入幂等与
  损坏快照；测试仅使用合成词库，不代表 macOS/Android/Windows 实机互传结果。
- macOS 额外推进：未更改系统已安装 `/Library/Input Methods/RimeFlow.app`，未使外接显示器参与测试。
- 安装/卸载硬化（2026-12-29 补录）：Windows 新增 `uninstall-windows.ps1`、修复
  `install.nsi` 残留问题并让 NSIS 在打包期签名卸载器；新固定签名包
  `weasel-0.18.0.4.a0e70af-installer.exe`（SHA-256 `aefbb91d…`）完成升级→卸载→重装
  与交互会话 `nihao`→「你好」完整回归（用户数据/词库哈希保持）。macOS 移除强制注销、
  修复 `postinstall` 注册/启用重试并新增 `uninstall-macos.sh`，新固定签名
  `RimeFlow-1.1.2.pkg`（SHA-256 `4b883e1f…`）完成静态/dry-run 校验；真实卸载→重装→
  输入回归待用户回到 Mac 内建屏授权管理员后执行。详见 `desktop-validation-2026-12-29.md`
  第 10 节与 `install-uninstall.md`。
- 2026-12-30 收尾复核与提交：复跑 `clients/macos/scripts/verify-theme-store.sh`、
  `verify-theme-rime.sh`、`verify-version-policy.sh` 全部通过（主题存储、librime 1.19.0
  会话与版本策略）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、
  `cargo test --workspace`（36 项）、服务端 `typecheck`/15 项测试/`build`、
  Android `RimeFlowStoreTest` 与 `spotlessCheck` 均通过。macOS、Android、Windows 子模块
  的本地改动已分主题提交并更新 `.github/upstream-pins.json`（Windows 新增持久化发件箱
  与配对/设备/历史对话框提交 `e59b729`）。Windows 代码已通过 MinGW `-fsyntax-only` 静态
  检查和工程 XML 校验，但仍**未经过 MSVC 编译、打包和实机联测**。
- 2027-01-01 同步默认关闭、混合理念与自托管交付：
  - **默认关闭语义（已实现并验证核心）**：`ClientState` 的 `sync_clipboard` 与
    `auto_write` 默认改为 `false`；关闭时不启动连接、不发送队列、不接收并应用远端剪贴板，
    关闭时清空未发送队列，自动写入必须服从剪贴板同步开关。macOS、Android、Windows
    客户端均补上相同门控与状态展示。`cargo fmt --check`、`cargo clippy --all-targets --
    -D warnings`、`cargo test --workspace` 通过（sync-core 37 项、protocol 1 项；server_e2e
    需外部服务端未跑）。
  - **客户端验证边界**：macOS 通用同步核心已重建并通过 `verify-macos-ffi.sh`（arm64 运行态、
    arm64+x86_64 链接），`RIMEFLOW_BUILD=1` arm64 Debug 构建成功并内嵌新核心；Android
    `RimeFlowStoreTest`（含默认关闭断言）与 `spotlessCheck` 通过、`compileDebugKotlin`
    通过；Windows `RimeFlowSyncService.cpp`、`RimeFlowSettingsClipboard.cpp`、
    `RimeFlowSettingsWindow.cpp` 通过 MinGW `-fsyntax-only` 静态检查，`WeaselTrayIcon.cpp`/
    `WeaselServerApp.cpp`、MSVC、安装包和真机仍**未验证**。本轮未打包或替换系统已安装客户端。
  - **自托管交付**：新增 `deploy/compose.yaml`、`deploy/Caddyfile`、
    `scripts/deploy-server.sh`（公网域名 Caddy 自动 HTTPS 或 `--local-only` 隧道模式）与
    `.agents/skills/rimeflow-server/SKILL.md`。脚本通过 `bash -n`、参数/安全校验、dry-run
    与 YAML 解析检查；当前开发机无 Docker，真实 Compose/Caddy 启动、证书签发、备份和
    外部访问仍**未实测**。服务端 16 项测试、typecheck 与 build 复跑通过。
  - **局域网直连**：无服务器二维码配对、mDNS/手动地址兜底、直连 TLS/现有加密信封和
    “局域网优先、自建中继回退”设计落于 [lan-direct-sync.md](lan-direct-sync.md)。L1
    共享核心已部分实现并验证：`packages/sync-core/src/direct.rs` 提供 Ed25519 自签证书
    钉扎 TLS 1.3 双向会话、`GroupRoster` 签发/校验/冲突处理、300 KiB 帧编解码、`receipt`
    与控制帧，sync-core 45 项单测通过，macOS 通用库/Android/Windows(MinGW) 目标构建通过；
    该条为上轮状态；后续 C ABI、平台监听/发现与桌面接线进展见下方 2027-01-01 条目。
    服务端已实现 `direct_signal`/`direct_endpoint`/`group_roster` 白名单、`/meta`
    能力声明、WebSocket `hello` 可选 `capabilities` 与 `hello_ok` 的
    `server_capabilities`/`peer_capabilities`；客户端中继名单传播与冲突检测单测通过。
  - **文档与网站教程**：新增 [sync-guide.md](sync-guide.md)、重写
    [deployment.md](deployment.md)，同步架构、协议、安全、剪贴板与 README，明确区分
    已实现、已测、设计与未验证。
  - **局域网直连跨机验证（2027-01-01）**：共享核心新增后台监听/发现线程、双连接去重、
    直连出站持久化与重连补发、`receipt` 清理；C ABI `rimeflow_client_direct_*` 导出；
    macOS 与 Windows 客户端已接入。Windows 11 上 MSVC 编译 `rimeflow_sync_core.dll`
    与 `WeaselServer.exe` 成功；Mac↔Windows 真机验证自动发现、双向剪贴板、回执、离线
    入队重连补发、双向同时拨号只保留单连接，且无中继请求；sync-core 单测 50 项通过。
    **未验证/未完成**：无服务器配对、mDNS、手动地址 UI、JNI/Android、安装器防火墙
    自动化、安装版客户端 UI 端到端同步与正式安装包。
  - **无服务器配对、桌面 UI 与安装器规则（2027-01-01）**：`sync-core` 新增
    `init_local_owner` / `create_lan_invite` / `accept_lan_invite` / `inspect_lan_join` /
    `confirm_lan_join` / `finish_lan_join` 与对应 C ABI；macOS/Windows 客户端接入本地
    建组、三步链接/二维码配对、状态摘要（局域网直连/自建中继/等待同一 Wi-Fi）与本地
    设备列表刷新；macOS `Info-RimeFlow.plist` 加入本地网络权限说明（含多语言）；
    Windows `install.nsi` 添加/卸载仅 `Private` 配置的 TCP 49871、UDP 49872 规则；
    `qrcodegen`（MIT）离线生成二维码，confirm 链接过长时降级为复制完整链接。
    验证：Rust `rimeflow-sync-core` 51 项测试、clippy `-D warnings` 通过；macOS Debug
    构建（含通用同步核心）成功；Windows MSVC x64 Release `WeaselServer.exe` 构建成功；
    `makensis /PPO`（RIMEFLOW_BUILD=1）预处理通过；Mac↔Windows 真机 C ABI 完成无服务器
    配对 + 双向直连剪贴板 + 回执，`fallback_request_count=0`。**未验证**：点击式 UI
    端到端、正式安装包与实际防火墙状态、Android、mDNS/手动地址。
- 详细结果与风险见 [phase-1-2-report.md](phase-1-2-report.md)。

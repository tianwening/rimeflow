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
- 三端品牌、Logo、图标、独立标识、配置目录和共存安装。
- 原生设置、历史面板、主题/无障碍/国际化统一体验。
- 性能优化、安装包体积、电量、安全审计和跨平台集成测试。
- 自签名 CI Secrets、Android Release Keystore、签名轮换备份、安装/升级/卸载和发布文档。
- SBOM、第三方许可证和人工发布审批。

## Phase 5：后续扩展

- iOS 客户端。
- AI 语音输入、本地/云端识别、润色、翻译、纠错和智能短语；分层与在线优先/可选离线边界见[语音输入方案](voice-input-plan.md)。
- 图片、文件、富文本和结构化剪贴板。
- 主题皮肤、自动更新、局域网发现/直连、WebDAV 后端和自定义 AI 模型。

这些能力不得提前引入到 Phase 0/1 的复杂架构中。

## 最新进度（2026-12-29 夜）

- Phase 0：已完成初始化、仓库/子模块、上游原版构建与签名/FFI 验证（见 `phase-0-report.md`）。
- 主干基线 `f23f20f`：已完成群主 `MemberCertificate` 签发/校验、服务端 `owner_only` 权限与
  `member_cert` 持久化、Android ZXing 扫码配对、`scripts/pair-desktop.py`。
- 同步核心与服务端（**已实现并经自动化测试**）：Rust `rimeflow-protocol` / `rimeflow-sync-core`
  已实现协议 v1 与 `SyncClient` 状态机 C ABI；`cargo fmt --check`、`cargo clippy -D warnings`、
  `cargo test` 通过；服务端 `typecheck`、14 项测试与 `build` 通过，覆盖注册、配对、
  `owner_only` / `member_cert`、消息去重/ACK、WebSocket 与撤销。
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
  - 子菜单包含添加设备（二维码/配对链接与公钥核对）、设备列表/撤销、剪贴板历史、
    自动写入开关和状态/重连。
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
- Windows（P0-B，**未完成，顺延**）：已生成同步服务草稿（WinHTTP/WebSocket、DPAPI 存储、
  `AddClipboardFormatListener`/`WM_CLIPBOARDUPDATE` 监听、托盘入口设计），但**尚未接入
  `WeaselServer`/托盘菜单/工程文件，未编译、未联测**。Windows 主机当前关机离线，
  下次开机后继续接线、VS 构建与 CLI 对端联测。
- `scripts/pair-desktop.py` 可生成桌面端配对二维码/链接（依赖见
  `scripts/pair-desktop-requirements.txt`；当前主环境未安装 `qrcode`）。
- P2-A（librime 1.19.0 `.userdb.txt` 快照交叉合并验证）：**未开始 / 未验证**。
- macOS 额外推进：未更改系统已安装 `/Library/Input Methods/RimeFlow.app`，未使外接显示器参与测试。
- 安装/卸载硬化（2026-12-29 补录）：Windows 新增 `uninstall-windows.ps1`、修复
  `install.nsi` 残留问题并让 NSIS 在打包期签名卸载器；新固定签名包
  `weasel-0.18.0.4.a0e70af-installer.exe`（SHA-256 `aefbb91d…`）完成升级→卸载→重装
  与交互会话 `nihao`→「你好」完整回归（用户数据/词库哈希保持）。macOS 移除强制注销、
  修复 `postinstall` 注册/启用重试并新增 `uninstall-macos.sh`，新固定签名
  `RimeFlow-1.1.2.pkg`（SHA-256 `4b883e1f…`）完成静态/dry-run 校验；真实卸载→重装→
  输入回归待用户回到 Mac 内建屏授权管理员后执行。详见 `desktop-validation-2026-12-29.md`
  第 10 节与 `install-uninstall.md`。
- 详细结果与风险见 [phase-1-2-report.md](phase-1-2-report.md)。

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

## Phase 1：桌面端剪贴板同步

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

## Phase 2：Android 接入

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

## 最新进度（2026-12-29）

- Phase 0：已完成初始化、仓库/子模块、上游原版构建与签名/FFI 验证（见 `phase-0-report.md`）。
- Phase 1：服务端、Rust 公共核心已完成并通过测试；Android 侧接入完成（提前到 Phase 2 范围）；
  macOS/Windows 桌面客户端接入尚未完成。
- Phase 2：Android JNI、配对、WebSocket 同步、剪贴板历史与自动写入已在模拟器验证；
  RimeFlow 九键输入与预编辑拼音化已在模拟器验证；中文分段选词等更深交互、全 ABI 构建、
  断网/重连真机复测待办。
- 安装/卸载硬化（2026-12-29 补录）：Windows 新增 `uninstall-windows.ps1`、修复
  `install.nsi` 残留问题并让 NSIS 在打包期签名卸载器；新固定签名包
  `weasel-0.18.0.4.a0e70af-installer.exe`（SHA-256 `aefbb91d…`）完成升级→卸载→重装
  与交互会话 `nihao`→「你好」完整回归（用户数据/词库哈希保持）。macOS 移除强制注销、
  修复 `postinstall` 注册/启用重试并新增 `uninstall-macos.sh`，新固定签名
  `RimeFlow-1.1.2.pkg`（SHA-256 `4b883e1f…`）完成静态/dry-run 校验；真实卸载→重装→
  输入回归待用户回到 Mac 内建屏授权管理员后执行。详见 `desktop-validation-2026-12-29.md`
  第 10 节与 `install-uninstall.md`。
- 详细结果与风险见 [phase-1-2-report.md](phase-1-2-report.md)。

# RimeFlow Phase 0 技术验证报告

报告日期：2026-12-28

主仓库：<https://github.com/tianwening/rimeflow>

## 0. 结论摘要

Phase 0 的主仓库骨架、三个独立上游 Fork、递归 Submodule、Rust 公共模块、Hono/SQLite 服务端、
Docker 配置、脚本、GitHub Actions 和项目文档已经建立。三端已统一锁定官方稳定版 librime
`1.19.0`，并在 GitHub Actions 中完成原版构建与产物静态核验；固定自签名方案（SayMint 同款）
已用于 macOS 与 Windows。macOS 已生成生产证书、写入 GitHub Secrets、通过带签名 CI
`52251136673`，并完成 Xcode 27.3 完整 universal 签名构建、PKG 校验、arm64 CLI 冒烟、
隔离 Rime 部署和独立 `RimeFlow.app` 系统目录安装；官方 Squirrel 仍共存，独立的
`RIMEFLOW_BUILD=1` 构建已提交到 Squirrel Fork（`d2de3af`）并更新 pin，其 signed CI
`52329148171` 通过并产出 `RimeFlow-1.1.2.pkg`。Windows 11 实机
已完成生产固定证书生成、7 个 Weasel 自有 EXE/DLL 与 NSIS 安装包签名、静默安装、签名
校验、真实 TSF 输入（`nihao`→`你好`）、卸载及官方 0.18.0 完整恢复；Windows 签名脚本与
`client-weasel.yml` 已提交并推送，signed CI run `52324039182` 通过（首轮 `52322579586`
因内联 PowerShell 引号转义缺陷失败，已在 `2a8206f` 修复）。CI 产出的签名安装包
（`weasel-0.18.0.1.f5941e0-installer.exe`，13,159,440 bytes，SHA-256
`f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`）已下载并在 Windows 11
实机完成安装、签名校验、TSF 真实输入、卸载与官方 0.18.0 恢复复验。Rust Sync Core 通用
`.a`/`.dylib` 和 Swift FFI 静态/动态及跨架构链接也在本地与 CI（run `52329585724`）验证；
`server/LICENSE` 已补全完整 AGPL-3.0 正文。

当前仍不能宣称 Phase 0 的全部验收项通过，也不能把构建物称为 RimeFlow 正式版本：

- Windows 已通过本地签名构建与 signed CI 产物的签名安装、TSF 真实输入、卸载与官方恢复；
  但 SmartScreen 交互提示、重启后持久化、独立 RimeFlow CLSID/Profile GUID 与原版共存安装
  尚未验证。上游卸载仍留下
  `data` 目录，且 `Microsft` 拼写缺陷导致 TSF TIP 注册表项残留，未在本阶段修改源码。
- macOS `RimeFlow.app` 已安装到 `/Library/Input Methods`，回执、固定签名、DR 与官方 Squirrel
  共存均已核对；但 TIS 缓存需用户注销/重新登录后刷新，输入源启用、真实输入、Gatekeeper
  交互提示以及升级后的 TCC/Keychain 行为尚未验证。
- Android 九宫格配置与雾凇拼音 `t9` 兼容性尚未通过；固定 Trime 标签不包含九宫格 preset。
- 三端已统一 librime 1.19.0，但跨端 `.userdb.txt` 实际交叉合并尚未验证。
- 没有 Apple Developer ID、Windows 商业代码签名证书或 Android Release Keystore。macOS 与
  Windows 均已生成项目固定自签名生产证书并配置 GitHub Secrets；Windows signed CI
  `52324039182` 已通过且 CI 产物已实机复验；Android Release 签名未接入。
- Phase 0 没有实现设备配对、端到端加密、WebSocket 同步、剪贴板同步或词库同步业务。

因此技术路线可以继续推进，但仍须完成第 13 节列出的外部验收与 Phase 1 安全设计门禁，
再开始大规模业务实现。

## 1. 实际项目目录结构

以下为 Phase 0 仓库结构（脚本、工作流与文档均已提交）；`packages/target`、`server/node_modules`、
`server/dist` 和 `clients/android/app/data/rime/pinyin-simp` 等工作区副产物不计入项目结构。

```text
rimeflow/
├── .github/
│   ├── upstream-pins.json
│   └── workflows/
│       ├── client-weasel.yml
│       ├── client-squirrel.yml
│       ├── client-trime.yml
│       ├── release-draft.yml
│       ├── repository.yml
│       ├── rust.yml
│       ├── security.yml
│       ├── server.yml
│       └── upstream-check.yml
├── clients/
│   ├── windows/                 # rimeflow-weasel Submodule
│   ├── macos/                   # rimeflow-squirrel Submodule
│   └── android/                 # rimeflow-trime Submodule
├── packages/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── protocol/
│   │   ├── Cargo.toml
│   │   ├── src/lib.rs
│   │   └── tests/roundtrip.rs
│   └── sync-core/
│       ├── build.rs
│       ├── Cargo.toml
│       ├── README.md
│       ├── include/rimeflow_core.h
│       └── src/{lib.rs,crypto.rs,state.rs,ffi.rs}
├── server/
│   ├── Dockerfile
│   ├── LICENSE
│   ├── package.json
│   ├── pnpm-lock.yaml
│   ├── pnpm-workspace.yaml
│   ├── src/{app.ts,config.ts,db.ts,index.ts,protocol-version.ts,ws.ts}
│   ├── test/app.test.ts
│   └── tsconfig.json
├── tests/protocol/envelope-v1.json
├── scripts/
│   ├── bootstrap.sh
│   ├── build-client.sh
│   ├── build-macos-sync-core.sh
│   ├── check-environment.sh
│   ├── check-licenses.mjs
│   ├── check-trime-assets.sh
│   ├── check-upstreams.mjs
│   ├── configure-remotes.sh
│   ├── pin-submodule.sh
│   ├── prepare-upstream-update.sh
│   ├── package-windows-weasel.ps1
│   ├── signing/
│   │   ├── README.md
│   │   ├── generate-android-keystore.sh
│   │   ├── generate-macos-cert.sh
│   │   ├── generate-windows-cert.ps1
│   │   └── sign-windows-artifacts.ps1
│   ├── test-public.sh
│   ├── verify-macos-app.sh
│   ├── verify-macos-ffi.sh
│   └── verify-pins.mjs
├── docs/
│   ├── product-requirements.md
│   ├── architecture.md
│   ├── repository-management.md
│   ├── upstream-sync.md
│   ├── android-selection.md
│   ├── sync-protocol.md
│   ├── security-design.md
│   ├── clipboard-sync.md
│   ├── rime-dictionary-sync.md
│   ├── build-guide.md
│   ├── signing-and-release.md
│   ├── deployment.md
│   ├── testing.md
│   ├── licensing.md
│   ├── roadmap.md
│   └── phase-0-report.md
├── AGENTS.md
├── README.md
├── CONTRIBUTING.md
├── SECURITY.md
├── LICENSE
├── compose.yaml
├── .env.example
├── .gitignore
├── .gitattributes
├── .gitmodules
└── .editorconfig
```

## 2. 实际创建及关联的 Git 仓库

| 仓库 | 地址 | 类型 | 默认分支 | 状态 |
| --- | --- | --- | --- | --- |
| 主仓库 | `https://github.com/tianwening/rimeflow` | 非 Fork 项目主仓库 | `main` | 已初始化并推送 |
| Windows Fork | `https://github.com/tianwening/rimeflow-weasel` | `rime/weasel` 的独立 Fork | `master` | Fork 关系已验证 |
| macOS Fork | `https://github.com/tianwening/rimeflow-squirrel` | `rime/squirrel` 的独立 Fork | `master` | Fork 关系已验证 |
| Android Fork | `https://github.com/tianwening/rimeflow-trime` | `osfans/trime` 的独立 Fork | `develop` | Fork 关系已验证 |

三个客户端都由 GitHub CLI 创建为官方上游的独立 Fork，不是复制源码初始化。主仓库通过
Submodule 记录 RimeFlow Fork 的固定 commit；Gradle、Cargo、npm 等依赖均未提交缓存和构建产物。

## 3. 各子模块的上游版本及 commit

| 客户端 | 上游版本 | RimeFlow Fork / 子模块 commit | 内置 librime |
| --- | --- | --- | --- |
| Windows / Weasel | `0.18.0` | `f5941e0c582857d6058f22af2418eb293f827d47` | `1.19.0`，`49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |
| macOS / Squirrel | `1.1.2` | `d2de3af7daf64ceae3f72a1836ffe89f13545ca6` | `1.19.0`，`49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |
| Android / Trime | `v3.3.13` | `1232fe14606c39e39c53f315835709ff450de076` | `1.19.0`，`49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |

`.github/upstream-pins.json` 以机器可读形式记录这些值；`scripts/verify-pins.mjs --remotes` 在
本地和 CI 中验证子模块 HEAD、主仓库 gitlink、remote、base commit 祖先关系以及三端 librime
gitlink 是否统一。`node scripts/check-upstreams.mjs` 已确认三个 pin 的客户端基线版本都是对应
上游最新 Release，且 Fork 关系和默认分支正确。

macOS Fork 的独立标识、资源登记修复、注册路径和本地化等改动已提交并推送到
`d2de3af`（`feat(macos): isolate RimeFlow app identity and lifecycle`），主仓库 pin 与
子模块 gitlink 已同步更新。

## 4. origin 与 upstream 配置

| 子模块 | `origin` | `upstream` |
| --- | --- | --- |
| `clients/windows` | `https://github.com/tianwening/rimeflow-weasel.git` | `https://github.com/rime/weasel.git` |
| `clients/macos` | `https://github.com/tianwening/rimeflow-squirrel.git` | `https://github.com/rime/squirrel.git` |
| `clients/android` | `https://github.com/tianwening/rimeflow-trime.git` | `https://github.com/osfans/trime.git` |

主仓库 `.gitmodules` 保存 RimeFlow Fork 的 `url` 和自定义 `upstream`；`scripts/configure-remotes.sh`
在 `bootstrap.sh` 和 CI 中重建子模块本地 remote。客户端自身的嵌套依赖（librime、Sparkle、
plum、snappy 等）继续指向各自官方上游，并由客户端自己的 `.gitmodules` 固定 commit。

已知工作区提示：递归初始化后，`clients/android/app/data/rime/pinyin-simp/` 作为未跟踪的嵌套
仓库残留存在。它不影响主仓库 gitlink、pin 校验或构建；遵守禁止批量删除规则，未做清理。

## 5. 平台技术栈及源码结构分析

### 5.1 Windows / Weasel

- 技术栈：C++、Windows 原生 API、MSVC/CMake、TSF、librime。
- 主要模块：`WeaselTSF`（TSF 文本服务）、`WeaselIPC`/`WeaselIPCServer`（输入法与后台 IPC）、
  `WeaselServer`（常驻服务/托盘）、`WeaselDeployer`（设置与部署）、`WeaselUI`（候选窗口）、
  `WeaselSetup`（注册与安装）、`RimeWithWeasel`（librime 桥接）。
- 扩展入口：设置优先复用 `WeaselDeployer` 的原生资源与对话框体系；同步工作建议放在独立
  worker/服务边界，不在 TSF 按键回调中做网络、加密或数据库操作。
- 现有剪贴板能力：上游仅有截图/候选相关的剪贴板位图访问，没有通用剪贴板监听；后续应使用
  `AddClipboardFormatListener`/`WM_CLIPBOARDUPDATE`。
- 共存约束：原版使用 CLSID `{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}`、Profile GUID
  `{3D02CAB6-2B8E-4781-BA20-1C9267529467}` 和 `Software\Rime\Weasel`。RimeFlow 正式版必须
  使用独立标识，不能覆盖原版注册。

### 5.2 macOS / Squirrel

- 技术栈：Swift、Objective-C/C++（视上游源码而定）、AppKit、IMKit、Xcode、librime。
- 固定版本中 `git ls-files '*.swift'` 为 10 个源文件；核心模块包括
  `SquirrelInputController`（`IMKInputController`、按键/候选/输入法菜单）、
  `SquirrelApplicationDelegate`（Rime 生命周期、部署、同步/更新）、
  `SquirrelPanel`/`SquirrelView`/`SquirrelTheme`（候选窗口）、`InputSource` 和 `Main`。
- 扩展入口：输入法菜单、AppKit 设置窗口、独立同步 helper；`SquirrelApplicationDelegate`
  `syncUserData()` 与现有 Rime 用户数据同步协调。
- 现有剪贴板能力：没有现成 `NSPasteboard` 监听；后续应使用
  `NSPasteboard.general.changeCount` 的低频检查，并结合输入法生命周期调整节奏。
- 共存实现：默认 `RIMEFLOW_BUILD=0` 保持上游 `im.rime.inputmethod.Squirrel`、
  `Squirrel_Connection`、`Squirrel.app` 和 `~/Library/Rime`；`RIMEFLOW_BUILD=1` 生成独立
  `RimeFlow.app`，使用 `io.github.tianwening.rimeflow.inputmethod`、`.Hans`/`.Hant`
  输入源、`RimeFlow_Connection`、`~/Library/RimeFlow`、临时日志目录 `rimeflow` 和 Rime traits
  `RimeFlow` / `流韵输入法` / `rime.rimeflow`。独立模式禁用上游 Sparkle Feed/公钥并隐藏更新
  菜单，InfoPlist 本地化为 `RimeFlow` / `流韵输入法` / `流韻輸入法`，PKG `postinstall`
  在打包时写入固定应用名，不会回退到 `Squirrel.app` 或终止官方进程。
- 固定 1.1.2 的 `Main.swift` 将输入法注册路径误写为 `/Library/Input Library/Squirrel.app`；
  macOS Fork 已回补上游修复 `0cd71a6`，并改为从包文件名和 `Bundle.main` 动态构造标准
  `/Library/Input Methods/<App>.app` 路径与独立标识。`Makefile` 默认设置
  `MACOSX_DEPLOYMENT_TARGET=13.0`，修复 Xcode 27 构建 Sparkle `sign_update` 时最低 10.13
  不受支持的问题。`package/add_data_files` 已回补上游重复 ID 清理并改用确定性对象 ID，
  连续构建幂等且不再漏打包 `.gram` 等共享资源。

### 5.3 Android / Trime

- 技术栈：Kotlin、Android SDK、Gradle、C++/JNI、CMake/NDK、librime。
- 固定版本：252 个 `app/src/main` 下的 Kotlin 源文件、0 个 Java 源文件；
  Kotlin `2.3.21`、AGP `9.4.1`、Gradle Wrapper `9.8.1`、`compileSdk`/`targetSdk` 37、
  `minSdk` 21、默认 NDK `30.0.16248370`、CMake `4.1.2`、构建 ABI 为
  `armeabi-v7a,arm64-v8a,x86,x86_64`。
- 主要模块：`ime/core`（`TrimeInputMethodService`、`InputView`）、`ime/keyboard`、`ime/bar`、
  `ime/window`、`ime/clipboard`、`data/db`、`data/prefs`、`data/userdict`、`daemon`、`worker`、
  `app/src/main/jni`（librime JNI）。
- 现有剪贴板能力：`data/db/ClipboardHelper.kt` 已提供 `OnPrimaryClipChangedListener`、
  Room `clipboard.db`、去重、规则、收藏和数量限制；`ClipboardWindow` 提供剪贴板/收藏面板。
- 生命周期约束：Android 10+ 限制后台剪贴板访问，输入法进程不保证常驻。Phase 2 只能在
  默认输入法且处于系统允许的可见会话内读取/写入，并用 WorkManager/重连补发，不依赖 Root
  或无障碍权限。

## 6. 各平台原版构建结果

本轮验证使用 macOS arm64 主机（`/Applications/Xcode.app` 为 Xcode 27.3，构建命令通过
`DEVELOPER_DIR` 使用完整 Xcode）及同一局域网的 Windows 11 x64 主机（Visual Studio 2022
Community 17.14.38010.16、MSVC 14.44.35207、ATL/MFC、Windows SDK 10.0.26100.0、NSIS 3.13、
Boost 1.84.0）。两台主机均无 Docker、Java Runtime 或 Android SDK；Windows 主机无 `pnpm`。
三端构建已在 GitHub Actions 对应原生 runner 上完成，Windows 与 macOS 另外完成了本地构建、
固定签名和安装路径验证。详细运行记录和复现命令见 [testing.md](testing.md)。

| 工作流 | 运行记录 | 提交 | 结果 | 产物 |
| --- | --- | --- | --- | --- |
| Weasel upstream build | `52229807324` | `cf9f6cb` | 通过 | `weasel-0.18.0.1.f5941e0-installer.exe`，NSIS PE32 |
| Weasel local signed build | 本地 2026-12-28 | Windows 11 主机工作树 | 通过 | `weasel-0.18.0.0-installer.exe`，固定签名二进制与 NSIS 安装包 |
| Squirrel upstream build | `52231722879` | `a390d08` | 通过 | `Squirrel-1.1.2.pkg`，x86_64/arm64 通用应用 |
| Squirrel local signed build | 本地 2026-12-28 | macOS Fork 工作树 | 通过 | `Squirrel-1.1.2.pkg`，上游身份兼容包，固定自签名 universal 应用和完整 octagram 数据 |
| RimeFlow local signed build | 本地 2026-12-28 | macOS Fork 工作树 | 通过 | `RimeFlow-1.1.2.pkg`，独立 Bundle/InputSource/数据目录，固定自签名 universal 应用并已系统安装 |
| Trime upstream build | `52230578638` | `2ecc41e` | 通过 | 4 个按 ABI 拆分的 Debug APK |

### 6.1 静态产物核验

- **Weasel**：`weasel-0.18.0.1.f5941e0-installer.exe` 是 13,151,961 bytes 的 PE32 NSIS
  安装包，SHA-256 为
  `877410913fb37b50d5f6d4cbdce0d4744528734e54b5a1578d56ca7627ca2daf`；无 Authenticode
  certificate table（未签名）。`52229807324` 的日志确认从 `upstream-pins.json` 读取并下载了
  `rime-1.19.0-Windows-msvc-x64/x86` 与 deps 预编译依赖；MSVC 构建 `0 Error(s)`，有 1 条
  NSIS `data\*.gram` 警告；语言配置测试脚本通过。
- **Weasel 本地固定签名与运行验证**：Windows 11 主机使用同一 pin 的 librime 1.19.0 完成
  MSVC/CMake/NSIS 构建，并用项目固定证书签署 `WeaselServer.exe`、`WeaselDeployer.exe`、
  `WeaselSetup.exe`、`weasel.dll`、`weaselx64.dll`、`Win32` 两个可执行文件及最终安装包。
  最终本地签名安装包 12,495,784 bytes，SHA-256
  `c4c7ab8617e9fbcaa1cb69da283a084b6369eb6a50d7fedef570a8bcd1ba8af9`；签名者 SHA-1
  `495491888456310D5F086EE86472320A28D8508E`。安装退出码 0，安装目录与
  `System32`/`SysWOW64` DLL 哈希及签名一致；真实 TSF 测试 `nihao` 上屏 `你好`；卸载并恢复
  官方 0.18.0 后，备份文件、系统和注册状态均核对通过。卸载残留 `data` 目录与 TIP 键问题见
  第 10 节。
- **Squirrel**：`Squirrel-1.1.2.pkg` 外层无 Developer ID/公证签名；内部应用为
  `x86_64 arm64` 通用 Mach-O，使用 `Sign to Run Locally`（ad-hoc）签名；
  `codesign --verify --deep --strict` 在解包后的磁盘副本上通过，Bundle ID 仍为上游
  `im.rime.inputmethod.Squirrel`。PKG 大小为 56,225,406 bytes，SHA-256
  `b93cbf103fb7f41452f5ea82661e82641e1693f2dd05747c833ae5c6c5a79177`。构建日志确认
  `librime` 子模块为 1.19.0 且按版本下载 `rime-1.19.0-macOS-universal.tar.bz2`；
  已包含 OpenCC 1.4 所需的 6 个新字典并移除旧 `JPVariants*.ocd2` 引用。
- **Squirrel 本地固定签名兼容构建**：在 Xcode 27.3 上使用完整 Xcode、`ARCHS='arm64 x86_64'`
  和与 CI 相同的 `SQUIRREL_BUNDLED_RECIPES` 运行 `RIMEFLOW_BUILD=0 ./action-build.sh archive`
  成功。生成 `Squirrel-1.1.2.pkg`（56,359,439 bytes，SHA-256
  `b354bf985021e0f53ce18d84695e778072bf74cb6ff57f9973929539970d6c2f`）；外层 PKG
  无签名；内部应用 81 MB，含 63 MB `SharedSupport`（两个 `.gram` 词频模型），
  `Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、固定 leaf，并通过严格 codesign
  校验；InputPlist 本地化与连接名保持 Squirrel 原值。arm64 上执行包内 `Squirrel --help`
  成功，实际加载 `librime 1.19.0`；Rosetta 不可用，x86_64 运行态未测。
- **RimeFlow 本地固定签名隔离构建**：同一 Xcode/证书设置 `RIMEFLOW_BUILD=1` 后生成
  `RimeFlow-1.1.2.pkg`（56,359,521 bytes，SHA-256
  `9e7c49c898d536ed03271e287496d2f9781c528435abe2c34cd52730da8730d3`），内部
  `RimeFlow.app` 为 81 MB universal 应用，CDHash
  `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`；Bundle ID、输入源、连接名、数据目录和
  Rime traits 均为独立值，无上游 `SUFeedURL`/`SUPublicEDKey`，更新菜单隐藏；
  `codesign --verify --deep --strict` 通过，DR 固定到
  `io.github.tianwening.rimeflow.inputmethod` 与生产 leaf；`spctl` 因未受信任仍拒绝（预期）。
  PKG `postinstall` 中已写死 `app_name="RimeFlow"`，不会操作 `Squirrel.app`；以隔离临时
  目录运行包内 `rime_deployer --build` 成功，生成 `luna_pinyin`/`stroke` 构建产物，未创建
  `~/Library/RimeFlow` 或触碰 `~/Library/Rime`。该包已实际安装到
  `/Library/Input Methods/RimeFlow.app`，系统回执存在，安装后的签名、CDHash、DR 与官方
  `Squirrel.app` 共存均通过；TIS 列表需注销/重新登录后刷新，尚未完成输入源启用和真实输入。
- **Trime**：`make debug` 成功生成 `arm64-v8a`（20,341,552 bytes）、`armeabi-v7a`
  （19,197,512 bytes）、`x86`（20,925,111 bytes）、`x86_64`（20,368,425 bytes）四个 APK；
  每个 APK 都含对应 ABI 的 `librime_jni.so`、`META-INF/CERT.RSA`、`APK Sig Block 42`，以及
  `assets/shared/trime.yaml` 的 `qwerty` preset；每个 APK 均不含 `t9`/`nine_key` preset。
  构建日志确认检出 librime `49c36d6d`，并在加入 Trime 侧调试链接兼容定义后 `BUILD SUCCESSFUL`。

默认 Squirrel 构建仍是上游身份兼容包；RimeFlow 隔离构建已完成应用名、Bundle ID、输入源、
连接名、数据目录、本地化、固定签名和系统目录安装验证，但图标等品牌资源仍为上游占位，
输入源启用需重新登录后验收，因此两者都不能作为正式安装包发布。

## 7. Android 九宫格及输入方案验证结果

- **全键盘**：`apps/shared/trime.yaml` 中存在 `qwerty` preset，CI 构建的四个 APK 中也实际
  包含该资源；运行态输入行为尚未在设备/模拟器上验证。
- **九宫格**：固定 Trime `v3.3.13` 的 `preset_keyboards` 未包含 `t9`、`nine_key` 或
  `ninekey` preset；`scripts/check-trime-assets.sh` 明确报告未包含。不能把全键盘资源存在
  等同于九宫格可用。
- **雾凇拼音**：上游 `iDvel/rime-ice` 是 GPL-3.0 项目，提供 `rime_ice.schema.yaml`、
  `rime_ice.dict.yaml` 和 `t9.schema.yaml`；其 `t9.schema.yaml` 依赖 `t9_processor`，
  使用 2-9 数字映射，不等于可直接加载到 Trime 的现成九宫格方案。Trime 固定版本未发现
  `t9_processor` 注册或九宫格键盘实现。
- **结论**：全键盘只达到“源码/APK 资源确认”，运行态未验证；九宫格和 `rime_ice` T9 兼容性
  **未通过**。Phase 2/4 需要实现或集成 T9 processor、添加九宫格 preset/布局，并在真机上
  验证候选、预编辑、标点、长按、数字映射和用户词库隔离/共享策略。

## 8. Rust 公共核心接入方案

已完成：

- Cargo workspace：`packages/protocol` 和 `packages/sync-core`。
- protocol：版本 `1`、`Envelope`、`MessageKind`、`EncryptedBody`、`ClipboardMetadata`、
  `RimeSyncMetadata`、`ClientHello` 和一组 JSON fixture 往返测试。
- sync-core：`DeviceIdentity`、`CoreConfig`、`Core`、`SyncPhase`、`SyncSnapshot`、
  `CryptoProvider` 边界及最小 C ABI：
  `rimeflow_core_abi_version`、`rimeflow_core_version`、`rimeflow_core_echo_version`。
- 当前没有任何加密算法、网络连接、配对状态机或业务同步实现；`CryptoProvider` 只是接口。
- 本地 5 个测试、Clippy 和 rustfmt 通过；CI 的 Rust 工作流（run `52224681361`）通过。
- 已用 `scripts/build-macos-sync-core.sh` 构建 `librimeflow_sync_core.a` 与 `.dylib` 的
  `x86_64 arm64` 通用产物；`packages/sync-core/build.rs` 把 macOS dylib 的 install name
  固定为 `@rpath/librimeflow_sync_core.dylib`，不再嵌入本机构建路径。
- `scripts/verify-macos-ffi.sh` 通过 Swift bridging header 分别编译并链接 arm64/x86_64
  静态、动态探针：arm64 两个探针均实际输出
  `abi=1 version=0.1.0 echo=0.1.0 written=6`，x86_64 两个探针链接成功且产物为 x86_64
  Mach-O；动态探针仅引用 `@rpath` 库。尚未把核心加入 Squirrel 工程。

接入方案：

1. 公共模块版本化构建，按目标平台/ABI 生成 `rimeflow-sync-core` 静态/动态库、头文件和
   SHA-256 元数据；客户端用锁文件固定版本，不通过 `../../packages` 反向依赖主仓库。
2. C++ Weasel 直接链接 C ABI 或经本地同步进程调用；Swift Squirrel 通过 Clang module/C
   ABI；Android 通过 JNI 包装加载 `librime_jni.so` 之外的 Rust 核心库。
3. 原生层负责剪贴板、安全存储、输入法生命周期、UI 和调度；核心不依赖 UI 框架，且异步结果
   通过事件队列回传，不能阻塞输入线程。
4. 在 Phase 1 固化符号导出、对象生命周期、错误码、取消/超时、ABI 兼容和发布产物。

当前状态是“方案、最小 C ABI 骨架、macOS 通用库构建及 arm64 运行态/x86_64 链接已验证”，
不是客户端实际集成完成。

## 9. 剪贴板及词库同步可行性分析

### 9.1 剪贴板

- Windows：需要新增通用剪贴板监听；使用 `AddClipboardFormatListener` 和独立 worker 可满足
  不阻塞 TSF 的方向。需处理打开剪贴板失败重试、`CF_UNICODETEXT`、无障碍/应用排除和回环。
- macOS：没有公开变更通知，`NSPasteboard.general.changeCount` 可用于低频变化检测；需验证
  macOS 13+ 的读取权限和隐私提示，并用应用激活/输入法状态降低轮询。
- Android：Trime 已有监听和 Room 历史面板可复用，但 Android 10+ 的后台读取限制、输入法
  不可见/进程被回收必须作为设计前提；不能依赖 Root 或无障碍。

三端需共同解决的问题已在 [clipboard-sync.md](clipboard-sync.md) 中定义：全局唯一
`message_id`、内容摘要去重、远端写入抑制回环、HLC/逻辑时钟排序、旧消息不覆盖新本地剪贴板、
自动写入默认关闭、离线队列/游标/ACK、重放与 TTL 清理、多设备并发策略。当前未实现业务，
因此该部分结论是“可行性成立，需要用 Phase 1 端到端测试证明”，不是已通过功能。

### 9.2 Rime 用户词库与词频

- librime 已有 `installation_id`/`sync_dir`、`UserDictManager::Backup()/Synchronize()`、
  `.userdb.txt` 快照和 `UserDbMerger`，能够基于 tick/commits/dee 合并而不是覆盖正在使用的
  LevelDB 文件。
- 三端已统一到同一 librime `1.19.0` commit，`user_dict_manager.cc`、`user_db.h`、
  `user_db.cc` 和 `UserDbMerger` 源码完全一致，消除跨版本静态差异；但三端实际交叉生成、
  合并 `.userdb.txt` 尚未运行，需在 Phase 3 验证。
- 同步调度必须让 Rime 原生合并成为唯一词库写入者，不直接替换 `.userdb/`；避免与坚果云/
  WebDAV 或其他 Rime 同步器并发写同一个 `sync/`；配置/Lua 采用白名单和结构化三方合并；
  同步后延迟/批量部署，不阻塞输入。
- 雾凇拼音全拼与九宫格 `t9` 是否存在独立用户库、字典名/tick 是否兼容，当前没有运行证据，
  不得标为通过。

## 10. 签名及安装验证结果

- 未购买或创建 Apple Developer ID、Windows 商业代码签名证书、Android Release Keystore；
  未复用上游签名材料或私钥。
- 已加入固定自签名工具（`scripts/signing/`）：默认输出到用户目录，不写入仓库。macOS 生成器
  使用 CN=`RimeFlow Stable Signing`、RSA 2048、7300 天，Subject 仅保留 CN（实测加入 `O`
  会让 `codesign` 生成 `certificate root`，纯 CN 才得到 SayMint 同款 `certificate leaf`）。
  `import-mac-cert.sh` 使用独立钥匙串、仅授权 `/usr/bin/codesign`、不写登录钥匙串、不添加
  信任设置；`check-sign-identity.sh` 以真实签名探针校验 `certificate leaf`。
- 已完成真实 CI 产物重签验证：对 `Squirrel-1.1.2.pkg` 内的通用 `Squirrel.app` 使用临时
  证书重签，`codesign --verify --deep --strict` 通过，Authority 为 `RimeFlow Stable Signing`；
  修改资源模拟重建后 CDHash 变化而 designated requirement 保持
  `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"..."` 不变；`spctl`
  因证书未被系统信任而拒绝（预期）。
- 2026-12-28 已生成生产证书：CN=`RimeFlow Stable Signing`，SHA-1
  `F2:2E:2C:9B:37:8D:A2:F6:63:15:B4:C3:31:0A:65:E0:3B:BE:02:F3`，leaf
  `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`；已写入 GitHub Secrets
  `MACOS_CERTIFICATE` / `MACOS_CERTIFICATE_PASSWORD`，导入本地独立钥匙串，并在
  `client-squirrel.yml` 固定 leaf 指纹。使用生产证书对真实 CI Squirrel.app 重签验证通过：
  CDHash 变化（`3f1d3603...` → `d68d4cba...`）而 requirement 恒为
  `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b..."`。
- Squirrel Makefile 已支持 `RIMEFLOW_SIGN_IDENTITY` / `RIMEFLOW_SIGN_KEYCHAIN` 自签名路径
  与 `RIMEFLOW_BUILD=1` 独立标识模式，
  `client-squirrel.yml` 已接入 Secrets 注入、构建后校验（含 leaf 指纹固定）和临时钥匙串清理；
  带签名的 CI 构建 `52251136673` 已通过（`runner=macos-15-intel`）；独立标识构建
  （`rimeflow_build=true` + `require_signing=true`）CI run `52329148171` 也已通过，
  产出 `RimeFlow-1.1.2.pkg`（54,795,514 bytes，SHA-256
  `0d8fb1afc505f07b8e23cee1ec82f9942bdb059a99460445d0649e8e5c20ac3b`），解包确认
  `RimeFlow.app` 的独立 Bundle ID、连接名、固定签名与 DR。macOS 另已在本机 Xcode 27.3 上
  完成 Squirrel 兼容与 RimeFlow 独立标识两种 universal 构建、固定重签、PKG 打包与
  archive；Makefile 默认部署目标 13.0。
- Rust macOS FFI CI：`rust.yml` 新增 `macos-ffi` job（`macos-15-intel`），run
  `52329585724` 通过：`scripts/verify-macos-ffi.sh` 构建 `arm64+x86_64` 通用
  `librimeflow_sync_core.a`/`.dylib`、运行 x86_64 静态/动态 Swift 探针并交叉链接 arm64，
  上传 `rimeflow-sync-core-macos-universal`。
- Windows 固定自签名也已落地：2026-12-28 在 Windows 11 实机生成项目生产证书
  `CN=RimeFlow Stable Signing, O=RimeFlow`（RSA 3072，有效期 20 年），SHA-1
  `495491888456310D5F086EE86472320A28D8508E`，SHA-256
  `44333AC37481FD263606B604E4B43403ACC2FC9630794F9D201F051CCD67FE92`，并写入 GitHub Secrets
  `WINDOWS_SIGNING_PFX_BASE64` / `WINDOWS_SIGNING_PFX_PASSPHRASE`。新增
  `scripts/signing/sign-windows-artifacts.ps1` 与 `scripts/package-windows-weasel.ps1`：
  在 NSIS 打包前签 7 个 Weasel 自有 EXE/DLL，打包后签安装包；临时导入证书在结束时移除，
  不改系统信任库，不重签第三方 `rime.dll`/`WinSparkle.dll`/`7z`/`curl`。
  `client-weasel.yml` 已加入签名/清理和固定 SHA-1 校验，并随提交 `67c08bb` 推送；
  首轮 signed CI `52322579586` 在验证步骤因内联 PowerShell 字符串引号转义缺陷失败，
  `2a8206f` 修复后 signed CI `52324039182` 通过（5m30s），上传 `rimeflow-weasel-signed`
  与 `rimeflow-weasel-signing-report` 两个 artifact。
- Windows 签名本地实测：7 个 EXE/DLL 与最终安装包均为 Authenticode 签名，签名者 SHA-1
  恒定；重复签名/打包时文件哈希变化，证书身份不变；篡改后为 `HashMismatch`；`signtool
  verify /pa` 仅因自签名根未受信任而失败（预期）；PFX 路径签名后当前用户证书库无残留。
  签名安装包（12,495,784 bytes，SHA-256
  `c4c7ab8617e9fbcaa1cb69da283a084b6369eb6a50d7fedef570a8bcd1ba8af9`）静默安装退出码 0；
  安装目录及 `System32`/`SysWOW64` Weasel DLL 的哈希与签名者均匹配；签名版 TSF 真实输入
  `nihao` 上屏 `你好`；卸载后恢复官方 0.18.0 的二进制哈希、注册表和语言配置均通过。
- Windows signed CI 产物实机复验（run `52324039182`）：下载 `rimeflow-weasel-signed`
  中的 `weasel-0.18.0.1.f5941e0-installer.exe`（13,159,440 bytes，SHA-256
  `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`，与 CI 报告一致），
  签名者为 `CN=RimeFlow Stable Signing, O=RimeFlow`（`49549188...`；自签名根未受信任
  故状态为 `UnknownError`，属预期）。在 Windows 11 实机静默安装退出码 0；安装目录的
  5 个 EXE/DLL 与 `System32`/`SysWOW64` 的 `weasel.dll` 均为固定证书签名；TSF 真实输入
  `nihao`→`你好`；卸载退出码 0（复现上游 `data` 目录和 TIP 键残留）；用 0.18.0 备份恢复
  后 12/12 项检查通过，选中 Weasel TIP 后原版 TSF 输入 `nihao`→`你好` 也通过，语言列表
  恢复为原始两项（微软拼音 + Weasel）。
- Windows 上游卸载遗留问题（未修改源码）：卸载后安装目录仍留下 `data` 目录；`WeaselTSF/
  Register.cpp` 的 TIP 前缀拼写为 `Software\Microsft\CTF\TIP\`，使卸载后
  `HKLM\SOFTWARE\Microsoft\CTF\TIP\{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}` 仍残留
  （CLSID `InprocServer32` 已删除）。应在 Phase 1 的独立品牌迁移/清理模块中修复并回归。
- CI 产物签名/封装实查：
  - Weasel：历史 unsigned run 的 NSIS PE32 无签名；signed CI `52324039182` 的安装包为
    固定自签名 `RimeFlow Stable Signing`（见上），`rimeflow-weasel-unsigned` 仅表示未启用
    Secrets 的开发包。
  - Squirrel：PKG 无签名；内部 `Squirrel.app` 为 ad-hoc（`Sign to Run Locally`）签名，
    x86_64/arm64 通用，磁盘严格校验通过；没有 Developer ID/公证。
  - Squirrel signed：`rimeflow-squirrel-signed`（SHA-256
    `f6ed509c990766248e1452f86a2bb59cc3e764bbb1a509adda2718102ba22641`）；内部
    `Squirrel.app` 为 `Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、leaf
    `f22e2c9b...`；`codesign --verify --deep --strict` 通过，外层 PKG 仍无签名。
  - Squirrel 本地兼容构建：Xcode 27.3 下 `RIMEFLOW_BUILD=0` 生成 `Squirrel-1.1.2.pkg`
    （56,359,439 bytes，SHA-256
    `b354bf985021e0f53ce18d84695e778072bf74cb6ff57f9973929539970d6c2f`），保留上游
    Bundle ID/连接名/本地化；DT 与严格校验通过，arm64 `Squirrel --help` 成功加载 `librime`。
  - RimeFlow 本地独立标识构建：`RIMEFLOW_BUILD=1` 生成 `RimeFlow-1.1.2.pkg`
    （56,359,521 bytes，SHA-256
    `9e7c49c898d536ed03271e287496d2f9781c528435abe2c34cd52730da8730d3`），DR 固定为
    `identifier "io.github.tianwening.rimeflow.inputmethod" and certificate leaf = H"f22e2c9b..."`；
    独立 Bundle/输入源/连接名、`~/Library/RimeFlow`、本地化、无上游 Sparkle key、安装脚本
    写死 `app_name="RimeFlow"` 均已解包验证；`spctl` 因未受信任仍拒绝（预期）。
  - Weasel 固定签名：本地实测与 signed CI `52324039182` 均覆盖 7 个自有 EXE/DLL 与 NSIS
    安装包；`require_signing=true` 的 workflow_dispatch 需要 Secrets，PR 仍保持未签名。
  - Trime：Debug APK 使用 Debug Keystore 签名且具 APK v2/v3 签名块；不是正式发布签名。
- 已执行 macOS 系统目录安装：`RimeFlow-1.1.2.pkg` 已安装到
  `/Library/Input Methods/RimeFlow.app`，系统回执包 ID
  `io.github.tianwening.rimeflow.inputmethod` 存在；安装后 CDHash
  `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`，固定 leaf DR 与 `codesign --verify --deep
  --strict` 通过，官方 `Squirrel.app` 仍保留。TIS 列表尚未出现 RimeFlow，SIP 下不能由脚本
  重启 `TextInputMenuAgent`，输入源启用和实际输入必须在用户注销/重新登录后验收。
- **仍未验证**：Windows SmartScreen 交互提示（本地文件无 Mark-of-the-Web）、重启后 TSF
  启用与升级持久化、独立 RimeFlow CLSID/Profile GUID 共存安装；macOS 注销后输入源启用、
  实际输入、Gatekeeper 交互提示、升级后的 TCC/Keychain 行为；Android 真机安装、默认输入法、
  Release Keystore 签名链和系统提示。
- 合规原则：正式发布前 Android Release APK 必须有项目自己的签名；macOS/Windows 若继续用
  无商业签名包，必须明确标记开发验证并记录系统安全提示，不关闭 Gatekeeper/SIP；禁止把
  Keystore、密码或私钥提交仓库。固定自签名链路已部分验证，但正式发布门禁仍未满足。
- 自签名边界：自签名证书可提供跨构建稳定的发布者身份，但不能替代 Apple 公证或商业 CA；
  macOS Gatekeeper 仍提示，Windows SmartScreen 仍可能警告，用户需明确信任证书或允许打开。
  固定自签名保留 TCC 权限（从 ad-hoc 切换或更换证书时需重新授权一次），但未受信任证书下
  `login.keychain-db` ACL 可能回退到 CDHash；同步密钥存储须在 Phase 1 单独验证。

## 11. 开源许可证分析结果

| 组件 | 许可证 | 处理 |
| --- | --- | --- |
| Weasel | GPL-3.0（许可证文件未见 “or later”，保守按 GPL-3.0-only） | 保留上游 LICENSE/版权/归属 |
| Squirrel | GPL-3.0（保守按 GPL-3.0-only） | 保留上游 LICENSE/版权/归属 |
| Trime | GPL-3.0-or-later | 保留 SPDX、LICENSE 和归属 |
| librime | BSD-3-Clause | 保留 LICENSE |
| rime-ice | GPL-3.0 | 仅作为未来可选方案，分发前单独合规 |
| RimeFlow 原创主仓库/公共包 | Apache-2.0 | 与 GPLv3 客户端兼容；不属于反过来重许可客户端 |
| RimeFlow Server | AGPL-3.0-only | 作为网络服务提供时需履行对应源码义务 |

客户端 Fork 的许可证保持不变。`server/LICENSE` 已保留简短声明并补全完整 AGPL-3.0 正文；
正式发布还需补齐第三方 NOTICE/SBOM 以及字体/图标/词库资源许可核查。

公开检索发现 “RIMEFLOW” 已在美国有屋顶通风产品商标使用，“流韵”也存在其他类别使用；
尚未发现输入法类别直接冲突，但正式发布前应在中国/美国/欧盟第 9、42 类做正式商标检索。

## 12. 已完成的初始化工作

- 创建并关联主仓库及三个官方上游独立 Fork；配置 `origin`/`upstream`。
- 以 Git Submodule 固定 Weasel 0.18.0、Squirrel 1.1.2、Trime v3.3.13 及递归依赖，并在
  各自独立分支 `rimeflow/librime-1.19.0` 将三端 librime 统一到官方稳定版 `1.19.0`。
- 初始化 Rust `rimeflow-protocol` 和 `rimeflow-sync-core` 骨架与测试。
- 初始化 TypeScript/Hono/Node/SQLite/WebSocket 服务端骨架，健康检查、就绪检查、meta 和
  Phase 0 `/ws` 未实现响应；Dockerfile/Compose、非 root/只读根/数据卷约束。
- 建立 bootstrap、remote 配置、pin 校验、上游检查、上游更新分支、客户端构建、许可证和
  Trime 资源检查脚本。
- 建立 macOS/Windows/Android 固定自签名证书/密钥生成脚本与使用文档；macOS 证书生成、
  独立钥匙串导入/检查/清理、真实 Squirrel.app 重签与 DR 稳定性完成本地实测，并接入
  Squirrel Makefile/CI；Windows 生产证书、签名脚本、打包脚本与 `client-weasel.yml`
  签名路径已建立并在 Windows 11 实机验证；两端生产证书与 GitHub Secrets 已配置。
- 在 Xcode 27.3 上完成 Squirrel 兼容身份和 RimeFlow 独立标识两种 universal 固定签名构建、
  PKG 解包核验、arm64 CLI 冒烟、隔离目录 `rime_deployer` 部署；修复输入法注册路径、
  macOS 13.0 默认部署目标和 `add_data_files` 重复 PBX 对象 ID，验证 RimeFlow 安装脚本
  不会操作官方 `Squirrel.app`；另将 `RimeFlow-1.1.2.pkg` 安装到
  `/Library/Input Methods/RimeFlow.app`，确认回执、签名及与官方 Squirrel 共存。
- 在 Windows 11 实机完成 Weasel 0.18.0 本地 MSVC/CMake/NSIS 构建、固定签名、签名安装包
  安装、已安装文件与系统 DLL 签名/哈希校验、TSF 真实输入（`nihao`→`你好`）、卸载和
  官方 0.18.0 恢复；记录上游卸载残留与 TIP 拼写问题。
- 构建 macOS arm64/x86_64 通用 `librimeflow_sync_core.a` / `.dylib`，dylib 使用 `@rpath`
  安装名；Swift 探针完成 arm64 静态/动态运行态与 x86_64 静态/动态链接验证，并新增产物
  校验脚本。
- 建立仓库完整性、Rust、服务端、安全审计、上游检查、三端原版构建和标签草稿发布工作流。
- 建立中文产品/架构/仓库/协议/安全/剪贴板/词库/构建/部署/签名/测试/许可证/路线图文档。
- 补充同步拓扑与数据边界设计：本地优先、用户自托管 VPS/NAS、可选局域网直连/托管实例，
  明确不上传按键记录与未授权输入内容。
- 本地完成 Rust、服务端、pin、许可证、macOS/Windows 固定自签名、Squirrel 与 Weasel
  本地签名构建、隔离 Rime 部署、Swift FFI 探针、服务端进程级冒烟、Windows 签名安装/
  TSF 输入/卸载恢复及 macOS 系统目录安装；CI 完成统一 librime 1.19.0 的三端原版构建并
  静态检查产物。

## 13. 未完成工作及阻塞原因

| 未完成项 | 状态 | 原因 / 后续处理 |
| --- | --- | --- |
| Windows 安装/TSF/卸载/恢复 | 已完成本地与 CI 产物验证 | Windows 11 实机已验证本地构建与 signed CI `52324039182` 产物的签名安装、TSF 输入、卸载与官方恢复；上游残留 `data` 目录与 TIP 键问题待 Phase 1 修复，独立 RimeFlow CLSID 共存安装待设计后验证 |
| Windows SmartScreen/重启持久化 | 未验证 | 本地文件不带 Mark-of-the-Web，未触发 SmartScreen 交互；需交互桌面，以及重启/重新登录后复验 TSF 持久化；未修改系统信任库。Windows 主机已于 2026-12-28 夜间关机，待下次开机补验 |
| macOS 系统安装/签名/共存 | 部分完成 | `RimeFlow.app` 已安装到 `/Library/Input Methods`，回执/签名/DR 与官方 Squirrel 共存通过；TIS 缓存刷新需注销/重新登录 |
| macOS 输入源启用/Gatekeeper/升级权限 | 未验证 | 需用户注销并重新登录后启用 RimeFlow 输入源、做真实输入；再验证 Gatekeeper 提示和升级后 TCC/Keychain 行为 |
| Android 真机/模拟器运行与剪贴板权限 | 未执行 | 本机无 Java/Android SDK/设备；CI 仅构建 APK |
| Android 九宫格与 `rime-ice` T9 | 未通过 | 上游无九宫格 preset/T9 processor；Phase 2/4 适配 |
| 跨端 librime 词库快照实际合并 | 未执行 | 需三种架构/环境及真实 `.userdb.txt` 交叉测试，Phase 3 |
| Rust/FFI/JNI 客户端实际链接 | 部分完成 | macOS arm64/x86_64 通用 `.a`/`.dylib` 已构建；Swift arm64 静态/动态运行态与 x86_64 链接本地通过，CI `macos-ffi`（run `52329585724`，x86_64 运行态 + arm64 交叉链接）通过；Squirrel 工程集成、arm64 运行态与 Android JNI 待 Phase 1/2 |
| 设备配对/E2EE/同步/剪贴板业务 | 未实现 | 本项目按阶段计划，Phase 1 前不提前实现 |
| Windows/macOS/Android 固定自签名接入构建 | 部分完成 | macOS 生产证书、Secrets、DR 稳定性、本地完整 Xcode 27.3 签名构建、signed CI `52251136673` 与独立标识 signed CI `52329148171` 通过（`RIMEFLOW_BUILD=1` 改动在 `d2de3af`）；Windows 生产证书、Secrets、签名脚本、本地签名构建/安装/恢复通过，signed CI `52324039182` 通过且其产物已在 Windows 11 实机复验；Android Release 签名未接入；升级后的真实权限继承未测 |
| Windows/macOS/Android 正式安装与商业签名 | 未执行 | 无商业证书/Release Keystore；不购买，使用开发验证包并记录系统提示 |
| Docker Compose 实际运行和低配 VPS 压测 | 本地未执行 | 本地无 Docker；CI 仅验证 Compose 配置和镜像构建 |
| SBOM 与第三方 NOTICE | 未完成 | 正式发布前的合规工作；`server/LICENSE` 已补全完整 AGPL-3.0 正文（2026-12-28） |
| 深色/浅色主题、九宫格体验与 UI 重构 | 未开始 | 按用户要求 Phase 0 不做大规模 UI 改动 |
| Phase 0 真机性能基线 | 未执行 | 需在目标平台安装后进行，记录 CPU/内存/输入延迟 |

## 14. 主要技术风险及解决建议

| 风险 | 影响 | 建议 |
| --- | --- | --- |
| Weasel 上游与 librime 1.19.0 的升级兼容 | Windows 11 实机已验证基本 TSF 输入、部署和官方恢复，但尚未覆盖所有应用/升级路径；未来上游合并可能冲突 | 保留 Fork 最小改动；建立上游升级回归矩阵，覆盖独立 RimeFlow 标识、重启持久化、不同输入场景和用户词库 |
| Weasel 卸载残留与 TIP 前缀拼写 | 卸载后残留 `data` 目录和 TSF TIP 注册表项，重复安装/迁移可能污染系统状态 | 在 Phase 1 独立清理模块中修复 `WeaselTSF/Register.cpp` 的 `Microsft` 拼写并生成完整卸载回归测试；不覆盖官方 Weasel 的迁移路径须单独设计 |
| Trime 1.19.0 调试链接兼容补丁 | 未来升级 librime 后可能重复定义或失效 | 升级到含 `b15f0138` 的 librime 稳定版时删除 `librime_compat.cc` 并回归；`verify-pins` 固定同一 commit |
| Windows CI 上游预编译依赖与 pin 一致性 | 构建产物可能未使用 pin 的 librime | 已从 pin 读取 `1.19.0` 并记录下载资产；后续固定校验值并锁定全部下载依赖 |
| 上游构建依赖网络的非固定资源 | 未来构建可能漂移或失效 | 记录工具/数据版本、缓存依赖，正式发布使用可审计的固定输入 |
| Android 后台/剪贴板限制与机型差异 | 实时同步和自动写入可能失败 | 以可见输入法生命周期为准，WorkManager 恢复，真机 ROM 矩阵测试 |
| 九宫格缺少 T9 processor/键盘适配 | 不能把 `rime-ice` 方案直接当九宫格使用 | Phase 2/4 实现/评估兼容 processor，保留全键盘 fallback |
| macOS 上游 runner 容量不足 | Squirrel CI 可能排队或被取消 | 重试/调整 runner 标签，记录取消原因；不把 runner 容量问题误判为构建失败 |
| Squirrel 1.1.2 的 `add_data_files` 幂等修复在后续上游合并中回归 | 重复 PBX 对象 ID 可能重新出现，导致词库资源漏打包 | Fork 已改为确定性对象 ID 并验证连续运行幂等；每次合并上游保留该修复和回归检查 |
| RimeFlow 自签名未受系统信任、升级/权限继承未完整实测 | macOS 已安装并共存，但 Gatekeeper/输入源刷新/TCC/Keychain 升级路径未验收；Windows SmartScreen 和重启持久化未验收 | 提供固定证书指纹与信任说明；用户注销/重新登录后人工验收输入源和升级；Windows 在交互桌面复验 SmartScreen 与重启持久化；不关闭 Gatekeeper/SIP/SmartScreen |
| 自签名不能替代系统信任 | 自签名包仍触发 Gatekeeper/SmartScreen；用户信任步骤不清晰会影响安装 | 自签名仅用于开发/内部/私人分发；提供证书信任与安装说明，不关闭 Gatekeeper/SIP；公开发布再评估商业证书 |
| 三端产品标识与上游共存 | 覆盖原版输入法或数据目录 | 独立 CLSID/GUID、Bundle/Input Source、applicationId、目录和服务名 |
| 服务端被入侵/多租户串组 | 泄露剪贴板或词库元数据/密文 | 强制设备认证、组权限、最小元数据、密文离线队列、限流与审计；Phase 1 做越权/重放测试 |
| 密码学或 FFI 设计错误 | 严重安全漏洞或输入路径卡顿 | 选用成熟审计库，固定测试向量，核心不自行发明算法，FFI 异步隔离 |
| 名称商标风险 | 后续更名成本 | 发布前完成正式商标检索，保留检索记录；代码中不提前全局改名 |
| 低配服务端资源 | 1C1G 下 SQLite/WS 不稳定 | Phase 1 压测连接、队列、CPU/内存/磁盘并给出最少推荐配置 |

## 15. Phase 1 详细实施计划

进入条件：完成交互桌面上的 Windows SmartScreen/重启持久化验证、macOS 注销后的输入源
启用与真实输入验证（Windows signed CI `52324039182` 与 CI 产物实机复验已完成）；
完成威胁模型评审和密码库选择；
在未满足安全门禁前不把服务端暴露到公网。

### 15.1 安全与协议冻结

- 组织一次威胁模型评审，补充数据流图、密钥生命周期、设备撤销和恢复。
- 从成熟维护的跨平台密码库中选定设备签名、密钥交换、AEAD 和 KDF 实现；记录版本、
  许可证、平台支持、测试向量和升级策略。
- 固定协议 v1 的配对、认证、消息路由、ACK、游标、TTL、大小上限、错误码和版本协商。
- 输出配对重放、消息重放、跨组访问、nonce 重用、截断密文和降级攻击的测试用例。

### 15.2 Rust Sync Core 实现

- 设备身份/密钥句柄抽象、系统安全存储适配器、设备组状态和密钥轮换句柄。
- 二维码/一次性邀请的配对状态机、设备确认、邀请 TTL 和一次性消费。
- 加密/解密、AAD 上下文绑定、密钥派生和敏感错误处理。
- WebSocket 客户端、心跳、指数退避、断线重连、游标、出站队列和离线补发。
- 消息去重、重放防护、过期、分块、大小限制、取消/超时和状态事件。
- 建立异步事件到 C ABI 的桥；暂不提供阻塞式网络 API。
- 单元、属性、模糊、失败向量和跨平台一致性测试。

### 15.3 Hono 服务端实现

- SQLite 版本化迁移：设备、设备组、配对邀请、会话、密文离线消息、游标和撤销状态。
- 设备认证、组权限和路由鉴权，覆盖 IDOR、猜测、令牌撤销和跨组隔离。
- 配对接口（邀请创建/消费/确认）、设备列表/重命名/移除/解绑和密钥 epoch 通知。
- WebSocket 认证、消息转发、ACK、离线存储、TTL 清理、大小/数量配额与限流。
- 结构化日志脱敏、在线健康/就绪检查、备份恢复命令、SQLite 完整性和资源指标。
- Docker 安全加固已存在，补充端到端越权/重放/洪水测试及 1 核 1 GB 基线压测。

### 15.4 Windows 客户端集成

- 在 Weasel Fork 内增加独立的 RimeFlow 同步 worker/进程边界和本地 IPC。
- 实现 `AddClipboardFormatListener` 事件读取、摘要、去重、回环抑制和冲突处理；自动写入
  默认关闭。
- 复用 `WeaselDeployer`/托盘增加配对、设备、历史、同步状态和隐私设置入口；增加全局快捷键。
- 接入 Windows 安全存储（DPAPI/凭据），日志脱敏，卸载时清理进程/启动项。
- 在官方原版 Weasel 共存条件下测试安装/卸载、TSF 注册和按键延迟，不把网络放进 TSF 路径。

### 15.5 macOS 客户端集成

- 增加独立同步 helper/进程，必要时使用 XPC；使用 Keychain 保存密钥。
- 实现 `NSPasteboard.general.changeCount` 低频监听、应用切换/输入法可见状态节流、
  自动写入开关和本地优先冲突策略。
- 在 `SquirrelInputController.menu()` / AppKit 设置窗口提供设备配对、历史、设置和诊断入口。
- 验证 ad-hoc 构建、arm64/x86_64 通用构建、安装/启用/注销流程与 Gatekeeper 提示；不要求
  关闭系统安全机制。

### 15.6 验收与发布门禁

- 两端配对、撤销、重新配对、密钥轮换和不属于组的设备拒绝；
- 剪贴板文本双向实时同步、去重、回环、旧消息不覆盖、过期、离线恢复和首次自动写入确认；
- 断网/服务端不可用时输入和本地历史可用，重连后只补发未确认消息；
- Android 10+ 的限制行为在 Phase 2 真机矩阵中另行验收；
- 记录服务端 1C1G 和 2C2G 压测、客户端输入延迟/CPU/内存基线；
- 生成未签名/开发签名安装包和校验值，只有人工审核和安装回归通过后才允许公开草稿 Release；
- 未完成上述门禁前，不进入大规模业务开发或自动发布。

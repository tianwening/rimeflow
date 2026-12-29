# 构建指南

## 1. 初始化仓库

```sh
git clone --recurse-submodules git@github.com:tianwening/rimeflow.git
cd rimeflow
sh scripts/bootstrap.sh
sh scripts/check-environment.sh
```

`bootstrap.sh` 只同步和检出 Submodule 记录的固定 commit，不自动升级上游版本。不要用复制源码
代替 Submodule。

## 2. 公共 Rust 包

要求 Rust stable（当前工作区最低声明为 1.80），并安装 `rustfmt`、`clippy`。

```sh
cargo fmt --manifest-path packages/Cargo.toml --all -- --check
cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path packages/Cargo.toml --workspace
```

产物定义：

- `rimeflow-protocol`：协议数据结构 rlib/r测试。
- `rimeflow_sync_core`：rlib、staticlib、cdylib；当前仅含最小 C ABI 版本接口。

## 3. 服务端

要求 Node.js 24+ 与 pnpm 11；本地已验证组合为 Node `24.14.1`、pnpm `11.3.0`。

```sh
pnpm --dir server install --frozen-lockfile
pnpm --dir server typecheck
pnpm --dir server test
pnpm --dir server build
```

运行：

```sh
RIMEFLOW_HOST=127.0.0.1 RIMEFLOW_PORT=8787 RIMEFLOW_DATA_DIR=./data \
  pnpm --dir server start
```

依赖安装脚本白名单在 `server/pnpm-workspace.yaml`，仅允许 `better-sqlite3` 和 `esbuild` 的构建脚本。

## 4. Docker Compose

```sh
cp .env.example .env
docker compose config
docker compose build
docker compose up
```

Phase 0 容器只包含健康检查和 SQLite 最小骨架。部署细节见 [deployment.md](deployment.md)。

## 5. Windows / Weasel

### 5.1 上游要求

- Windows 10/11 x64 构建主机
- Visual Studio 2022 C++ 桌面工作负载、ATL、MFC
- Windows SDK `10.0.19041.0`（CI 配置）
- Git、CMake、Boost 1.84.0（CI 配置）
- NSIS（生成安装包）
- WinSparkle 构建依赖（上游 CI 使用 v0.9.2 与仓库补丁）

2026-12-28 在 Windows 11 实机验证过的环境为：Visual Studio 2022 Community
`17.14.38010.16`、MSVC `14.44.35207`、ATL/MFC、Windows SDK `10.0.26100.0`、NSIS 3.13、
Git 2.56.1.2、Boost 1.84.0，并下载官方预编译 librime `1.19.0` 的 x64/x86 依赖。该 Windows
主机没有 `pnpm`；Weasel 客户端构建不依赖 Node/pnpm。若 Boost 1.84.0 的 `bootstrap.bat` 不识别
MSVC 14.44，可在 Boost 根目录的 `project-config.jam` 中使用
`using msvc : 14.3 : "<cl.exe 的绝对路径>" ;` 将编译器映射到 `msvc-14.3`，再运行
`build.bat boost arm64`。

按 `clients/windows/INSTALL.md`：

```bat
cd clients\windows
copy env.vs2022.bat env.bat
set BOOST_ROOT=X:\path\to\boost_1_84_0
build.bat all
```

安装包输出到 `clients\windows\output\archives`。

CI 从 `.github/upstream-pins.json` 读取 Weasel pin 对应的 librime 版本，使用官方
`get-rime.ps1 -use dev -tag <librime_version>` 获取预构建 Rime 依赖，然后执行
`build.bat data`、`build.bat arm64`；启用签名时，由
`scripts/package-windows-weasel.ps1` 在 NSIS 打包前签署 Weasel 自有 EXE/DLL，打包后再签
安装包。未启用签名或手动本地构建时仍可运行 `build.bat arm64 installer` 生成上游开发包。
固定 librime 子模块版本另见
`.github/upstream-pins.json`，三端当前统一为官方稳定版 `1.19.0`；跨平台运行时合并仍须在
Phase 3 单独验证。

固定自签名打包命令（先完成 `build.bat data` 与 `build.bat arm64`；证书路径与口令文件在
仓库外）：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass `
  -File ..\..\scripts\package-windows-weasel.ps1 `
  -WeaselRoot . `
  -ExpectedThumbprint 495491888456310D5F086EE86472320A28D8508E `
  -PfxPath "$HOME\.config\rimeflow\signing\windows\rimeflow-windows-signing.pfx" `
  -PassphraseFile "$HOME\.config\rimeflow\signing\windows\rimeflow-windows-signing.pfx.passphrase"
```

`client-weasel.yml` 的固定证书 SHA-1 为
`495491888456310D5F086EE86472320A28D8508E`。manual dispatch 缺少 Secrets 时生成
`rimeflow-weasel-unsigned`，传入 `require_signing=true`（或 `workflow_call`）时缺少 Secrets
直接失败。该工作流已提交并推送，signed CI `52324039182` 已通过（`require_signing=true`），
CI 产出的签名安装包已在 Windows 11 实机完成安装、TSF 输入、卸载与官方恢复复验。

自动化调用 Weasel 时要精确传递参数：使用 `System.Diagnostics.ProcessStartInfo.Arguments`
设置 `/s`、`/quit` 等参数，不要用 `Start-Process -ArgumentList '/s'`（PowerShell 会附加
尾随空格，导致 Weasel 的精确参数比较失效）。

本仓库脚本：

```sh
sh scripts/build-client.sh windows
```

macOS 主机不运行 MSVC/TSF 构建；Windows 主机与 `.github/workflows/client-weasel.yml`
（`windows-2022`）负责原生构建。签名、安装、卸载与恢复验证结果见
[testing.md](testing.md) 和 [signing-and-release.md](signing-and-release.md)。

## 6. macOS / Squirrel

### 6.1 上游要求

- macOS 13.0+ 目标系统
- 完整 Xcode（`xcodebuild`；仅 Command Line Tools 不足）。如果 `xcode-select -p` 仍指向
  Command Line Tools，但 `/Applications/Xcode.app` 已安装，可只对构建命令设置
  `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`，不要求修改全局设置。
- `action-install.sh` 默认下载官方 `librime 1.19.0` universal 预编译库、deps 和 Sparkle；
  只有改走源码 `make deps` 路径时才需要 CMake 和 Boost。
- Sparkle、plum 由递归子模块提供。

官方构建路径：

```sh
cd clients/macos
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
export ARCHS='arm64 x86_64'
export SQUIRREL_BUNDLED_RECIPES='lotem/rime-octagram-data lotem/rime-octagram-data@hant'
./action-build.sh archive
```

`SQUIRREL_BUNDLED_RECIPES` 与 CI 保持一致，确保 49 MB 的 octagram 词频模型进入
`SharedSupport`；省略时仍能构建，但产物不是完整默认包。`Makefile` 默认设置
`MACOSX_DEPLOYMENT_TARGET=13.0`，使 Squirrel 与 Sparkle 的 `sign_update` 工具在
Xcode 27 上均使用受支持的部署目标。

默认 `RIMEFLOW_BUILD=0` 保持上游 `Squirrel.app` 的 Bundle ID、输入源、连接名和
`~/Library/Rime` 用户目录，供上游兼容验证使用。要构建可共存的 RimeFlow 开发包，设置：

```sh
export RIMEFLOW_BUILD=1
export RIMEFLOW_SIGN_IDENTITY="RimeFlow Stable Signing"
export RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db"
./action-build.sh archive
```

该模式生成 `RimeFlow.app` 和 `package/RimeFlow-*.pkg`，使用：

- Bundle ID：`io.github.tianwening.inputmethod.RimeFlow`
- 输入源：`io.github.tianwening.inputmethod.RimeFlow.Hans` / `.Hant`
- IMK 连接名：`RimeFlow_Connection`
- 用户目录：`~/Library/RimeFlow`（不会读取或写入 `~/Library/Rime`）
- 日志目录：临时目录下的 `rimeflow`
- Rime `distribution_code_name` / `app_name`：`RimeFlow` / `rime.rimeflow`

该模式使用独立的 `resources/Info-RimeFlow.plist` 与 `resources/rimeflow/InfoPlist.xcstrings`，
不携带上游 Sparkle Feed/公钥，而是使用 RimeFlow 自己的 `SUFeedURL`
（`https://github.com/tianwening/rimeflow/releases/latest/download/appcast.xml`）和专用
EdDSA 更新公钥。构建仍保留上游 Squirrel 源码归属和 LICENSE；应用图标与菜单栏图标使用
自有的 `resources/RimeFlow.icns`/`rimeflow.pdf`，默认 `RIMEFLOW_BUILD=0` 构建仍保留上游
`Rime.icon`/`rime.pdf`。

固定自签名构建（RimeFlow 模式必需；上游兼容模式可选）：

```sh
export RIMEFLOW_SIGN_IDENTITY="RimeFlow Stable Signing"
export RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db"
export RIMEFLOW_SPARKLE_EDDSA_KEY_FILE="$HOME/.config/rimeflow/signing/macos/sparkle_ed25519_private.key"
./action-build.sh archive
```

`RIMEFLOW_BUILD=1` 时，Makefile 要求在 `RIMEFLOW_SIGN_IDENTITY` 与上游 `DEV_ID` 至少设置
一个；两者都没有时 `make package` / `make archive` 会直接失败，不会静默生成 ad-hoc 包。
仅做明确标注的未签名验证构建时才可设置 `RIMEFLOW_ALLOW_UNSIGNED=1`，该产物不是发布包。
`make package` 的包目标已强制每次重新签名，旧 `.pkg` 存在也不会跳过签名。外层 `.pkg`
当前保持未签名，内部应用与内嵌 `librimeflow_sync_core.dylib` 使用固定自签名身份。
上游模式的 `make_archive` 在没有 Sparkle EdDSA 私钥时会跳过 Appcast 签名；RimeFlow 模式
在设置 `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE` 时生成 `.pkg.sha256` 和 `appcast.xml`。

命令行安装/更新（下载最新稳定 Release、校验 SHA-256、调用系统安装器）：

```sh
curl -fsSL https://raw.githubusercontent.com/tianwening/rimeflow/main/scripts/install-macos.sh | bash
# 指定版本或使用本地包预检
bash scripts/install-macos.sh --tag v1.1.2
bash scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.1.2.pkg --dry-run
```

应用内更新使用 Sparkle 2：`appcast.xml` 作为 Release 资产随版本发布；`SUPublicEDKey`
固定为 RimeFlow 专用 EdDSA 公钥，签名私钥只保存在本地安全文件和 GitHub Secret
`SPARKLE_EDDSA_PRIVATE_KEY`。`releases/latest/download/appcast.xml` 只对已发布的正式 Release
生效，草稿或预发布版本不会出现在 `latest` 路径。

证书生成、独立钥匙串导入、CI Secrets 与 TCC/钥匙串边界见
[签名与发布](signing-and-release.md) 和 `scripts/signing/README.md`。
包输出位于 `clients/macos/package/Squirrel*.pkg` 或 `RimeFlow*.pkg`。

Bundle ID 必须包含字面子串 `.inputmethod.`（本机 macOS 27.3 的 `imklaunchagent` 会检查该
标识），不能以 `.inputmethod` 结尾。`postinstall` 在以 `root` 运行时会先调用一次
`--register-input-source`（内部跳过 `enabledModes()` 早退），以便立即刷新
`/System/Library/Caches/com.apple.IntlDataCache.le*`；2026-12-29 已在 macOS 27.3 上实测
固定自签名、未公证构建可正常注册，并与官方 `Squirrel.app` 共存完成 `nihao` → `你好`
输入验证。若某些环境里系统设置仍未刷新，重启系统设置或注销重登即可。不要用关闭 SIP 或
Gatekeeper 的方式绕过刷新。

Squirrel 1.1.2 的 `package/add_data_files` 会把缺失的 plum 文件写入
`Squirrel.xcodeproj/project.pbxproj`。Fork 已回补上游重复对象 ID 清理，并把新对象 ID
改为基于文件名的确定性生成；重复运行保持幂等，不再复用已有 ID。构建后工作树可能出现
自动登记的资源条目，可由团队按上游习惯处理。

产物核验与 Rust FFI 探针：

```sh
sh scripts/verify-macos-app.sh \
  clients/macos/build/Build/Products/Release/RimeFlow.app \
  io.github.tianwening.inputmethod.RimeFlow
sh scripts/verify-macos-ffi.sh
```

`verify-macos-app.sh` 检查通用架构、librime `1.19.0` 链接、OpenCC/词频模型、输入源 ID、
连接名和标准安装路径；`verify-macos-ffi.sh` 构建 arm64/x86_64 通用 Sync Core，并执行
arm64 Swift 运行态与 x86_64 链接检查。

本仓库脚本：

```sh
sh scripts/build-client.sh macos
```

2026-12-28 已在本机通过 `DEVELOPER_DIR` 使用 Xcode 27.3 完成上游 Squirrel 与隔离
RimeFlow 两种固定签名 universal 构建、PKG 载荷核验、arm64 CLI 启动和隔离目录词库部署；
`.github/workflows/client-squirrel.yml` 默认执行上游兼容构建，可通过
`rimeflow_build=true` 触发 RimeFlow 模式。详见 [testing.md](testing.md)。

## 7. Android / Trime

### 7.1 固定版本的精确要求

- 上游 README：OpenJDK 17；当前 CI：Temurin Java 25，需继续验证差异
- Android SDK，`compileSdk = 37`、Build Tools `37.0.0`
- Android NDK `30.0.16248370`（`build-logic` 默认值，可由 `NDK_VERSION` 覆盖）
- CMake `4.1.2`
- Gradle Wrapper `9.8.1`
- Python 3（OpenCC 词典生成）
- 上游 CI 构建 ABI：`armeabi-v7a,arm64-v8a,x86,x86_64`

调试构建：

```sh
cd clients/android
make debug
# 或：./gradlew :app:assembleDebug
```

当前本地机器没有 Java/Android SDK，由 `.github/workflows/client-trime.yml` 在
`ubuntu-26.04` 上验证。Phase 0 只验证编译产物，不把无设备运行等同于输入法运行测试。

## 8. 公共模块进入客户端的构建约定

- 客户端不直接引用 `../../packages`。
- 主仓库统一构建时先生成按平台/ABI 命名的 Sync Core 产物。
- 客户端通过锁定的版本、commit 和 SHA-256 获取对应产物；头文件与库版本必须一致。
- 未启用 RimeFlow 集成时，客户端必须保持上游原版可构建。
- Phase 1 开始时固化 CMake/Xcode/Gradle 的接入脚本和 CI 缓存键。

## 9. 环境与可复现性

- 每次构建记录 OS、架构、编译器、SDK、依赖 commit 和工具版本。
- 不在构建中使用未固定上游默认分支。
- 不把签名秘密写入命令行可被日志收集的环境或仓库配置文件。
- 构建缓存只缓存依赖和编译中间产物，不替代锁文件。
- 本地缺少工具时，脚本必须以明确错误退出；CI 结果与本地未执行必须分开记录。

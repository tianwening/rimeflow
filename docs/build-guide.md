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
`build.bat data`、`build.bat arm64 installer` 和语言配置测试。固定的 librime 子模块版本另见
`.github/upstream-pins.json`，三端当前统一为官方稳定版 `1.19.0`；跨平台运行时合并仍须在
Phase 3 单独验证。

本仓库脚本：

```sh
sh scripts/build-client.sh windows
```

当前 macOS 环境无法运行 MSVC/TSF 构建，由 `.github/workflows/client-weasel.yml` 在
`windows-2022` 上执行。

## 6. macOS / Squirrel

### 6.1 上游要求

- macOS 13.0+ 目标系统
- 完整 Xcode（`xcodebuild`；仅 Command Line Tools 不足）
- CMake
- Boost（建议由 `librime/install-boost.sh` 或 Homebrew 提供）
- Sparkle、librime、plum 由递归子模块构建

官方构建路径：

```sh
cd clients/macos
./action-build.sh package
# 或：make package
```

通用二进制可设置：

```sh
ARCHS='arm64 x86_64' BUILD_UNIVERSAL=1 ./action-build.sh archive
```

没有 `DEV_ID` 且未设置 `RIMEFLOW_SIGN_IDENTITY` 时生成 ad-hoc/未公证的验证包；
不要把它当成正式发布包。使用项目固定自签名身份时：

```sh
make package \
  RIMEFLOW_SIGN_IDENTITY="RimeFlow Stable Signing" \
  RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db"
```

证书生成、独立钥匙串导入、CI Secrets 与 TCC/钥匙串边界见
[签名与发布](signing-and-release.md) 和 `scripts/signing/README.md`。
包输出位于 `clients/macos/package`。

本仓库脚本：

```sh
sh scripts/build-client.sh macos
```

当前本地机器只有 Command Line Tools，`xcodebuild` 不可用；由
`.github/workflows/client-squirrel.yml` 在 macOS runner 上验证。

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

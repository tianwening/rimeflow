# 测试与验证说明

本文记录 RimeFlow Phase 0 实际执行过的本地测试、GitHub Actions 结果、未执行项和复现方式。
未执行的验证不会标记为通过。

## 1. 验证原则

- 只记录实际命令、实际退出状态和可复现的 CI 运行记录。
- 区分“源码静态确认”“构建通过”“安装通过”“运行态通过”，不互相替代。
- 不在日志、测试夹具或 CI 中使用真实剪贴板内容、用户词库、私钥或配对材料。
- Phase 0 只验证上游原版构建与项目骨架；设备同步和完整输入法运行验证属于后续阶段。

## 2. 本地环境

检查日期：2026-12-28。

| 项目 | 实际结果 |
| --- | --- |
| 主机 | macOS arm64、Darwin 27.3.0、16 GiB 内存 |
| Git | 2.54.0 (Apple Git-157) |
| GitHub CLI | `gh` 2.73.0，已登录 `tianwening`，具备 `repo` 等所需 scope |
| Node.js / pnpm | Node 24.14.1 / pnpm 11.3.0 |
| Rust | cargo/rustc 1.100.1（Homebrew） |
| CMake / Swift | CMake 4.5.1 / Swift 6.4.4 |
| Xcode | 仅 Command Line Tools；`xcodebuild` 因缺少完整 Xcode 不可用 |
| Java / Android SDK | 无可用 Java Runtime；`ANDROID_HOME` 未设置，SDK Manager 无法确定 SDK root |
| Docker | 未安装 |
| Windows 工具链 | 无 Windows/MSVC/TSF 运行环境 |
| 商业签名材料 | 无 Apple Developer ID、Windows 代码签名证书、Release Keystore |

`sh scripts/check-environment.sh` 可复现上述环境检查，并校验当前子模块 pin。

## 3. 本地实际验证

| 验证项 | 命令 | 结果 | 说明 |
| --- | --- | --- | --- |
| 仓库与环境基线 | `sh scripts/check-environment.sh` | 通过 | 报告工具版本、GitHub 登录和子模块 pin；同时报告缺少 Xcode |
| 子模块 pin 与 remote | `node scripts/verify-pins.mjs --remotes` | 通过 | 三个客户端 HEAD、gitlink 和 remote 与 pin 一致 |
| 上游版本与 Fork 关系 | `node scripts/check-upstreams.mjs` | 通过 | 三个 pin 均等于对应上游最新 Release，Fork 关系正常 |
| 上游许可证文件 | `node scripts/check-licenses.mjs` | 通过 | Weasel、Squirrel、Trime、librime、server 和根 LICENSE 均存在 |
| Trime 键盘资源 | `sh scripts/check-trime-assets.sh` | 通过 | `qwerty` 存在；`t9`/`nine_key` 未包含；运行时未验证 |
| Rust 测试 | `cargo test --manifest-path packages/Cargo.toml --workspace` | 通过 | protocol 1 个、sync-core 4 个，共 5 个测试；doc test 0 个 |
| Rust Clippy | `cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings` | 通过 | 无警告 |
| Rust 格式 | `/opt/homebrew/bin/rustfmt --edition 2021 --check <workspace 源文件>` | 通过 | 本机直接运行 `sh scripts/test-public.sh` 时，`cargo fmt` 因 `stable-aarch64-apple-darwin` 未安装 `rustfmt` 而失败；已直接调用本机 rustfmt，其余 Clippy/test 单独通过；CI 的 `cargo fmt --check` 通过 |
| 服务端依赖 | `pnpm --dir server install --frozen-lockfile` | 通过 | Node 24 / pnpm 11.3.0 |
| 服务端类型检查 | `pnpm --dir server typecheck` | 通过 | `tsc --noEmit` |
| 服务端单元测试 | `pnpm --dir server test` | 通过 | 4 个测试全部通过：health、ready、meta、端口配置 |
| 服务端构建 | `pnpm --dir server build` | 通过 | 生成 `server/dist`，该目录不提交 |
| 服务端进程冒烟 | 启动 `node server/dist/index.js`，检查 HTTP 与 WebSocket | 通过 | `/healthz`、`/readyz`、`/api/v1/meta` 返回 200；`/ws` 返回 `sync_not_implemented` 并以 1008 关闭 |

本地未执行的命令：

- 未在本机运行 Docker Compose 或容器构建（本机无 Docker）。
- 未在本机执行三个客户端原版构建（缺少 Xcode、Windows/MSVC、Java/Android SDK）。
- 未执行系统级安装、输入法注册、TSF/InputSource 启用、Gatekeeper/SmartScreen 或真机行为测试。

## 4. GitHub Actions 结果

以下记录来自 `tianwening/rimeflow` 的实际运行：

| 工作流 | Run ID | 提交 | 结果 | 实际覆盖 |
| --- | --- | --- | --- | --- |
| Repository integrity | `52226913793` | `a86ddba` | 通过 | 递归检出、remote 配置、pin、许可证、Trime 资源检查 |
| Rust public packages | `52224681361` | `8bca620` | 通过 | `cargo fmt --check`、Clippy、5 个测试 |
| Server | `52224849571` | `d87f7d5` | 通过 | 安装、typecheck、4 个测试、构建、`docker compose config -q`、Docker 镜像构建 |
| Dependency and security checks | `52224719363` | `8bca620` | 通过 | `cargo audit` 与 Node production audit；PR 专用的 dependency review 在手动触发时跳过 |
| Upstream release check | `52224715386` | `8bca620` | 通过 | 对比上游最新 Release 与 Fork 关系 |
| Weasel upstream build | `52226919958` | `a86ddba` | 通过 | Boost、WinSparkle、按 pin 获取 librime 1.13.1（`1c23358`）、Rime data、ARM64/X64/Win32 构建、NSIS、语言配置测试 |
| Squirrel upstream build | `52224706090` | `8bca620` | 通过 | 下载固定 librime/plum 数据、Xcode 通用构建、未公证 PKG、artifact 上传 |
| Trime upstream build | `52224710544` | `8bca620` | 通过 | Temurin 25、Android SDK/NDK、四个 ABI 的 `make debug`、4 个 debug APK |

说明：

- Weasel 最终复验在 `a86ddba` 上执行，使用 `upstream-pins.json` 中的 librime 1.13.1；
  Squirrel 与 Trime 在 `8bca620` 上执行。后续提交没有改变这些客户端 gitlink。
- 初次 Weasel run `52224701685` 也构建成功，但其 `get-rime.ps1 -use dev` 未指定 librime tag；
  为避免上游 “latest” 漂移，工作流已改为从 pin 读取版本，并以 `52226919958` 重新验证。
- 早先的 Server run `52224681286` 因容器内 pnpm 版本漂移失败；`d87f7d5` 已固定
  `packageManager`/Corepack 版本并复制 `pnpm-workspace.yaml`，新的 run `52224849571` 已通过。

## 5. CI 产物静态核验

从对应 Actions run 下载 artifact 到本地临时目录后进行了静态检查，未执行安装：

| 产物 | 核验结果 |
| --- | --- |
| `rimeflow-weasel-unsigned` | NSIS PE32 安装包；大小 12,644,024 bytes；SHA-256 `5f5cba093f78eef746ec43ea211df0e176b78a89357401895bc34de1dca4d60c`；构建日志确认使用 librime 1.13.1（`1c23358`）；PE Authenticode certificate table 为空，未商业签名 |
| `rimeflow-squirrel-unsigned` | `Squirrel-1.1.2.pkg`，大小 56,402,438 bytes；SHA-256 `615044596d67f803a5c5b787b448a601f081373c0a6fa8d2ac16e7d8b8a09e7f`；外层 PKG `no signature`；内含 x86_64/arm64 通用 `Squirrel.app`，采用 `Sign to Run Locally` ad-hoc 签名，`codesign --verify --deep --strict` 在磁盘上通过；Bundle ID 仍为 `im.rime.inputmethod.Squirrel` |
| `rimeflow-trime-debug` | 4 个按 ABI 拆分的 debug APK（arm64-v8a、armeabi-v7a、x86、x86_64）；artifact 大小 76,125,840 bytes；每个 APK 均含对应 `lib/<abi>/librime_jni.so`、`META-INF/CERT.RSA`、APK v2/v3 signing magic，以及 `assets/shared/trime.yaml` 中的 `qwerty` preset；均不含 `t9`/`nine_key` preset |

## 6. 未执行或受环境阻塞的验证

| 验证项 | 状态 | 原因 / 后续方式 |
| --- | --- | --- |
| Windows 安装、TSF 注册、SmartScreen、原版共存 | 未执行 | 无 Windows 主机；需要在 Windows VM/实机人工测试 |
| macOS 安装到 `/Library/Input Methods`、输入源启用、Gatekeeper 提示、注销后输入 | 未执行 | 当前只有 CLT，且系统级安装需人工确认；在具备 Xcode 的 Mac 上验证 |
| Android 真机/模拟器、默认输入法、剪贴板访问、进程回收 | 未执行 | 本机无 Java/Android SDK/设备；需要 Android 设备矩阵 |
| Trime 九宫格运行时与雾凇拼音 `t9` | 未通过 / 未验证 | 上游标签无九宫格 preset，且缺少兼容 `t9_processor`；列入 Phase 2/4 |
| Rust FFI/JNI 在客户端中的实际链接 | 未执行 | Phase 0 仅提供 C ABI 版本接口和单元测试，尚未接入客户端构建 |
| 跨 Windows/macOS/Android 的 Rime 词库交叉合并 | 未执行 | 需要三个环境分别生成 `.userdb.txt` 并验证合并，列入 Phase 3 |
| 设备配对、E2EE、WebSocket、剪贴板同步 | 未实现 | Phase 0 服务端明确返回未实现错误；Phase 1 实现后测试 |
| 商业签名及正式渠道安装 | 未执行 | 无证书/正式 Keystore；Phase 1 前保持开发验证包 |
| Docker/Compose 实际运行与 1C1G 压测 | 本地未执行，CI 构建通过 | 本机无 Docker；部署环境和压测需单独验证 |

## 7. 复现命令

```sh
sh scripts/bootstrap.sh
sh scripts/check-environment.sh
node scripts/verify-pins.mjs --remotes
node scripts/check-upstreams.mjs
node scripts/check-licenses.mjs
sh scripts/check-trime-assets.sh

cargo test --manifest-path packages/Cargo.toml --workspace
cargo clippy --manifest-path packages/Cargo.toml --workspace --all-targets -- -D warnings
/opt/homebrew/bin/rustfmt --edition 2021 --check \
  packages/protocol/src/lib.rs packages/protocol/tests/roundtrip.rs \
  packages/sync-core/src/lib.rs packages/sync-core/src/crypto.rs \
  packages/sync-core/src/state.rs packages/sync-core/src/ffi.rs

pnpm --dir server install --frozen-lockfile
pnpm --dir server typecheck
pnpm --dir server test
pnpm --dir server build
```

手动触发客户端/安全检查：

```sh
gh workflow run client-weasel.yml --repo tianwening/rimeflow --ref main
gh workflow run client-squirrel.yml --repo tianwening/rimeflow --ref main
gh workflow run client-trime.yml --repo tianwening/rimeflow --ref main
gh workflow run security.yml --repo tianwening/rimeflow --ref main
```

## 8. Phase 0 验证结论

固定上游版本的三端原版构建已经在 CI 上实际完成，公共 Rust 模块、服务端骨架、仓库完整性和依赖
安全检查也通过。该结论只说明当前构建链路可行，不代表输入法安装、输入体验、跨端同步、词库
合并或正式签名已经验证；这些项目必须进入 Phase 1 及后续阶段的验收门禁。

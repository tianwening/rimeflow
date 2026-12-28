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
| 子模块 pin 与 remote | `node scripts/verify-pins.mjs --remotes` | 通过 | 三个客户端 HEAD、gitlink、remote、base commit 祖先关系以及统一 librime gitlink 均一致 |
| 上游版本与 Fork 关系 | `node scripts/check-upstreams.mjs` | 通过 | 三个 pin 均等于对应上游最新 Release，Fork 关系正常 |
| 上游许可证文件 | `node scripts/check-licenses.mjs` | 通过 | Weasel、Squirrel、Trime、librime、server 和根 LICENSE 均存在 |
| Trime 键盘资源 | `sh scripts/check-trime-assets.sh` | 通过 | `qwerty` 存在；`t9`/`nine_key` 未包含；运行时未验证 |
| macOS 稳定自签名脚本 | `scripts/signing/generate-macos-cert.sh` + `import-mac-cert.sh` + `check-sign-identity.sh`（临时输出与独立测试钥匙串） | 通过 | OpenSSL 4.1.1 生成 CN=`RimeFlow Stable Signing`、RSA 2048、7300 天证书；独立钥匙串导入、幂等重入、`--check`、`--cleanup` 及搜索列表恢复均通过；探针 requirement 绑定 `certificate leaf`。另实测 Subject 加 `O` 会变成 `certificate root`，故生成器只保留 CN |
| 真实 Squirrel.app 固定重签与 DR 稳定性 | 对 CI 产物 `Squirrel-1.1.2.pkg` 内的 `Squirrel.app` 运行 `package/sign_app_self_signed`，修改资源后重签（临时证书与生产证书各验证一次） | 通过 | `codesign --verify --deep --strict` 通过；`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`；生产证书 requirement 恒为 `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；模拟重建后 CDHash 变化（`3f1d3603...` → `d68d4cba...`）而 requirement 不变；`spctl` 拒绝（未受系统信任，预期） |
| Windows/Android 自签名脚本 | `bash -n scripts/signing/generate-android-keystore.sh` | 部分验证 | Shell 语法通过；本机无可用 Java Runtime，未运行 `keytool`；Windows PowerShell 脚本未在 Windows 执行，不能标记通过 |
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
- 生产证书已于 2026-12-28 生成并写入 GitHub Secrets；带签名的 Squirrel CI 见下文运行记录。
  本地已用生产证书对真实 CI Squirrel.app 验证重签和 DR 稳定性。
- 未在 Windows 或带 JDK 的环境执行自签名生成与客户端签名流程。

## 4. GitHub Actions 结果

以下记录来自 `tianwening/rimeflow` 的实际运行：

| 工作流 | Run ID | 提交 | 结果 | 实际覆盖 |
| --- | --- | --- | --- | --- |
| Repository integrity | `52239283238` | `632962c` | 通过 | 递归检出、remote 配置、新 Squirrel pin 与 librime 统一校验、许可证、Trime 资源检查 |
| Repository integrity | `52246566642` | `8c59fa8` | 通过 | 递归检出、remote 配置、pin/librime 校验、许可证、Trime 资源检查（含证书指纹 pin 的 CI 配置） |
| Rust public packages | `52224681361` | `8bca620` | 通过 | `cargo fmt --check`、Clippy、5 个测试 |
| Server | `52224849571` | `d87f7d5` | 通过 | 安装、typecheck、4 个测试、构建、`docker compose config -q`、Docker 镜像构建 |
| Dependency and security checks | `52224719363` | `8bca620` | 通过 | `cargo audit` 与 Node production audit；PR 专用的 dependency review 在手动触发时跳过 |
| Upstream release check | `52224715386` | `8bca620` | 通过 | 对比上游最新 Release 与 Fork 关系 |
| Weasel upstream build | `52229807324` | `cf9f6cb` | 通过 | Boost、WinSparkle、按 pin 下载 librime `1.19.0` 预编译库、Rime data、ARM64/X64/Win32 构建、NSIS、语言配置测试 |
| Squirrel upstream build | `52231722879` | `a390d08` | 通过 | 下载 librime `1.19.0` 与 OpenCC 1.4 数据、Xcode 通用构建、未公证 PKG、artifact 上传 |
| Squirrel signed build | `52251136673` | `b350531` | 通过 | `runner=macos-15-intel`、`require_signing=true`；Secrets 注入、独立钥匙串导入、通用构建、固定证书签名、`Authority`/非 ad-hoc/leaf 指纹校验、`rimeflow-squirrel-signed` 上传与清理全部成功 |
| Trime upstream build | `52230578638` | `2ecc41e` | 通过 | Temurin 25、Android SDK/NDK、librime `1.19.0` + 调试链接兼容、四个 ABI 的 `make debug`、4 个 debug APK |

说明：

- 三端统一到官方 librime `1.19.0`（commit `49c36d6d1b637962900ac0be4e9fc78b5c09ef33`）：
  Weasel Fork `f5941e0` 运行于 `cf9f6cb`，Squirrel Fork `4ff2838` 运行于 `a390d08`，
  Trime Fork `1232fe1` 运行于 `2ecc41e`。后续主仓库提交只改文档/脚本时，客户端 gitlink 不变。
  Squirrel 随后在 `f8ec05c` 增加固定自签名构建接入，并由 signed run `52251136673` 复验通过。
- Trime 首次 1.19.0 构建 `52229815961` 在链接阶段失败：`Code::kIndexCodeMaxLength` 在
  librime 1.19.0 头文件中为 `static const` 且缺少类外定义，Debug 构建 ODR-use 时未解析。
  为保持三端精确锁定 1.19.0，未修改 librime 源码，而是在 Trime Fork 的
  `app/src/main/jni/librime_compat.cc` 提供缺失定义并由 `Rime.cmake` 编入 `rime-static`；
  复验 run `52230578638` 通过。上游在 1.19.0 之后已用 `b15f0138` 改为 `constexpr`。
- Squirrel 首次 1.19.0 构建 `52229811596` 因 OpenCC 1.4 删除 `JPVariants*.ocd2` 而失败；
  Fork 移植了上游 `822ed90`（同步 OpenCC 1.4 字典列表）后重新触发 `52231722879`。该 run
  第一次被 macOS runner 容量不足取消（非代码错误），重排队后构建通过。
- 历史基线 run `52226919958`（Weasel + librime 1.13.1）、`52224706090`（Squirrel +
  1.16.0）、`52224710544`（Trime + 1.17.0）已被上述统一 1.19.0 的运行取代。
- `52231722854` 在 `a390d08` 上通过仓库完整性；当前 `main`（含校验脚本浅克隆修复）由
  `52236235626` 复验通过。此前 `52235541528` / `52235873582` 的失败仅因 CI 浅克隆缺少
  `base_commit` 历史，已通过按需浅取 tag/提交历史修复，不是 pin 或构建错误。
- 早先的 Server run `52224681286` 因容器内 pnpm 版本漂移失败；`d87f7d5` 已固定
  `packageManager`/Corepack 版本并复制 `pnpm-workspace.yaml`，新的 run `52224849571` 已通过。
- `632962c` 的 Squirrel unsigned 复验 `52239290341` 在排队 15 分钟后被 GitHub 取消：
  `The job was not acquired by Runner of type hosted even after multiple attempts`，
  属于 macOS runner 容量不足，不是构建或脚本错误。
- 带签名的 Squirrel 验证 `52246575184`（`8c59fa8`，`require_signing=true`，默认
  `macos-latest`）首轮和重跑均因 macOS arm64 runner 容量不足在 15 分钟后被取消；
  增加手动 `runner` 输入后，`52251136673` 使用 `macos-15-intel` 一次通过，反证失败与代码无关。

## 5. CI 产物静态核验

从对应 Actions run 下载 artifact 到本地临时目录后进行了静态检查，未执行安装：

| 产物 | 核验结果 |
| --- | --- |
| `rimeflow-weasel-unsigned` | `weasel-0.18.0.1.f5941e0-installer.exe`，NSIS PE32 安装包；大小 13,151,961 bytes；SHA-256 `877410913fb37b50d5f6d4cbdce0d4744528734e54b5a1578d56ca7627ca2daf`；日志确认下载并链接 `rime-1.19.0-Windows-msvc-x64/x86` 与 deps，MSVC `0 Error(s)`，语言配置测试通过；PE Authenticode certificate table 为空，未签名 |
| `rimeflow-squirrel-unsigned` | `Squirrel-1.1.2.pkg`，大小 56,225,406 bytes；SHA-256 `b93cbf103fb7f41452f5ea82661e82641e1693f2dd05747c833ae5c6c5a79177`；外层 PKG `no signature`；内含 x86_64/arm64 通用 `Squirrel.app`，仍为 ad-hoc 签名，`codesign --verify --deep --strict` 在磁盘上通过；Bundle ID 仍为 `im.rime.inputmethod.Squirrel`；已包含 OpenCC 1.4 所需 6 个新字典并移除旧 `JPVariants*.ocd2` |
| `rimeflow-squirrel-signed` | `Squirrel-1.1.2.pkg`，大小 54,787,060 bytes；SHA-256 `f6ed509c990766248e1452f86a2bb59cc3e764bbb1a509adda2718102ba22641`；外层 PKG 仍 `no signature`；内含 x86_64/arm64 通用 `Squirrel.app`，`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、`TeamIdentifier=not set`，designated requirement 为 `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；`codesign --verify --deep --strict` 通过；`spctl` 拒绝（未受系统信任，预期） |
| `rimeflow-trime-debug` | 4 个按 ABI 拆分的 debug APK：arm64-v8a 20,341,552 bytes（SHA-256 `ea230866d8d8e3ea31a9a528bd210cddce82808f0a67f5cc3568ab6b2e4e1511`）、armeabi-v7a 19,197,512 bytes（`f1d97dfa3bdd57aa7e59b8fcf7e267d5eefb6700a279238b2da8d944fbf48af5`）、x86 20,925,111 bytes（`29ad3d246826b507acb42c1e0a3a5fb12ddb3508be950f5ff16db3fca0d5e4f9`）、x86_64 20,368,425 bytes（`88a5c1e5204f7e86ecb12827761cb33344e2bf5518d3a414469fc06d5d46105c`）；每个 APK 均含对应 `lib/<abi>/librime_jni.so`、`META-INF/CERT.RSA`、`APK Sig Block 42` 以及 `assets/shared/trime.yaml` 的 `qwerty` preset；均不含 `t9`/`nine_key` preset |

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
| 稳定自签名接入客户端构建 | 部分完成 | macOS 生产证书、GitHub Secrets、独立钥匙串、真实 Squirrel.app 重签与 DR 稳定性、signed CI `52251136673` 全部验证通过；Windows/Android 构建签名接入未做，安装/升级/真机权限继承未测 |
| 商业签名及正式渠道安装 | 未执行 | 无商业证书/Release Keystore；Phase 1 前保持开发验证包 |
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

统一使用官方 librime `1.19.0` 的三端原版构建已经在 CI 上实际完成，公共 Rust 模块、服务端
骨架、仓库完整性和依赖安全检查也通过；稳定自签名脚本已加入且 macOS 生成/签名路径已实测。
该结论只说明当前构建链路可行，不代表输入法安装、输入体验、跨端同步、词库合并或正式签名
已经验证；这些项目必须进入 Phase 1 及后续阶段的验收门禁。

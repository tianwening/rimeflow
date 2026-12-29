# RimeFlow · 流韵输入法

> 让输入自由流转。

[中文](#中文) | [English](#english)

## 中文

RimeFlow（流韵输入法）是一套基于 Rime 生态的现代化、开源、跨平台输入法。项目在保留
librime、输入方案、用户词库和扩展机制的同时，为目标平台提供原生输入体验、私有设备组、
端到端加密剪贴板同步和用户词库同步。

### 当前状态

当前处于 **Phase 0：项目初始化及技术验证**。

- 已创建主仓库与三个独立 Fork，并通过 Git Submodule 固定上游发布版本。
- 三端已统一锁定官方 librime `1.19.0`（commit `49c36d6d1b63...`），并在统一版本上完成
  Weasel、Squirrel、Trime 原版构建验证；Windows 11 实机另完成 Weasel 本地构建、固定签名、
  安装、真实 TSF 输入（`nihao`→`你好`）、卸载与官方 0.18.0 恢复；macOS 另完成固定签名
  universal PKG 构建、arm64 启动、隔离目录 Rime 部署和官方 Squirrel 共存安装。
- macOS 已提供可选的 `RIMEFLOW_BUILD=1` 独立标识开发构建：`RimeFlow.app` 使用独立
  Bundle ID、输入源、`RimeFlow_Connection` 和 `~/Library/RimeFlow` 数据目录，并禁用上游
  Sparkle 更新源；已完成固定签名 universal PKG、本地化、安装脚本、隔离 Rime 部署和
  `/Library/Input Methods/RimeFlow.app` 系统安装。输入源列表需注销并重新登录后刷新，
  启用 RimeFlow 输入源与真实输入仍待验收。
- 已初始化 `rimeflow-protocol`、`rimeflow-sync-core` 和 Hono 服务端骨架。
- Rust Sync Core 已可构建 macOS arm64/x86_64 通用 `.a`/`.dylib`；Swift 探针完成 arm64
  静态/动态运行态与 x86_64 链接验证，动态库使用 `@rpath` 安装名。尚未接入 Squirrel 工程，
  Android JNI 仍待完成。
- 已建立 Docker Compose、初始化/校验脚本和 GitHub Actions 工作流。
- 已提供 macOS/Windows/Android 固定自签名身份工具；macOS 采用与 SayMint 相同的固定证书
  方案，已完成真实 Squirrel.app 重签、DR 稳定性、完整签名构建和 signed CI
  `52251136673`（独立标识 signed CI `52329148171` 同样通过）；Windows 11 已生成固定证书
  并完成 Weasel 二进制与安装包签名、安装、
  TSF 输入、卸载和恢复，signed CI `52324039182` 已通过且其签名安装包在 Windows 11 实机
  完成安装/TSF/卸载/官方恢复复验。macOS/Windows 生产证书均已配置 GitHub Secrets；
  Android Release 签名接入待完成。
- 同步采用本地优先、自托管盲中继设计：跨互联网实时同步可使用用户自己的 VPS、NAS 或家庭
  服务器，不强制官方中心云，不上传原始按键或未授权输入内容。
- **尚未实现**设备配对、加密、WebSocket 同步、剪贴板同步或词库同步业务。
- Windows/Android 构建物仍用于验证上游原版构建；macOS 独立标识包已安装但还需重新登录后
  验证输入源启用与升级，Windows 独立标识共存/SmartScreen 与重启持久化仍待验证
  （Windows 主机 2026-12-28 夜间关机，待下次开机补验）。任何 Phase 0 构建物都不得作为
  正式版本发布。

详细状态与验证证据见 [开发任务清单](docs/roadmap.md)、[测试说明](docs/testing.md) 和
[技术验证结果](docs/phase-0-report.md)。

### 仓库规划

| 仓库 | 用途 |
| --- | --- |
| `rimeflow` | 主仓库、公共模块、服务端、文档和 CI |
| `rimeflow-weasel` | Windows 客户端，基于 `rime/weasel` |
| `rimeflow-squirrel` | macOS 客户端，基于 `rime/squirrel` |
| `rimeflow-trime` | Android 客户端，基于 `osfans/trime` |

三个客户端是独立 GitHub Fork，各自保留 `origin`（RimeFlow Fork）和 `upstream`（官方上游）。
主仓库只记录固定的子模块 commit。详见 [仓库管理方案](docs/repository-management.md)。

### 快速开始

```sh
git clone --recurse-submodules git@github.com:tianwening/rimeflow.git
cd rimeflow
sh scripts/bootstrap.sh
sh scripts/check-environment.sh
```

公共模块测试：

```sh
cargo test --manifest-path packages/Cargo.toml --workspace
pnpm --dir server install --frozen-lockfile
pnpm --dir server test
pnpm --dir server build
```

服务端本地运行：

```sh
pnpm --dir server dev
```

Docker Compose 部署占位：

```sh
docker compose config
docker compose up --build
```

服务端当前仅提供 `/healthz`、`/readyz` 和 `/api/v1/meta`；`/ws` 会明确返回未实现错误。

### 文档

- [产品需求](docs/product-requirements.md)
- [总体架构](docs/architecture.md)
- [仓库管理](docs/repository-management.md)
- [上游同步](docs/upstream-sync.md)
- [Android 底座选型](docs/android-selection.md)
- [同步协议](docs/sync-protocol.md)
- [安全设计](docs/security-design.md)
- [剪贴板同步](docs/clipboard-sync.md)
- [词库与词频同步](docs/rime-dictionary-sync.md)
- [构建指南](docs/build-guide.md)
- [签名与发布](docs/signing-and-release.md)
- [安装与卸载](docs/install-uninstall.md)
- [服务端部署](docs/deployment.md)
- [测试](docs/testing.md)
- [Phase 0 技术验证报告](docs/phase-0-report.md)
- [许可证](docs/licensing.md)
- [第三方软件与数据声明](THIRD_PARTY_NOTICES.md)
- [许可与来源记录](licenses/README.md)
- [雾凇拼音集成与九键适配](docs/rime-ice.md)
- [输入方案独立更新机制](docs/rime-resource-updates.md)
- [语音输入方案](docs/voice-input-plan.md)
- [路线图](docs/roadmap.md)

### 许可证

主仓库原创代码默认采用 Apache-2.0；服务端包采用 AGPL-3.0-only；三个客户端 Fork
分别保留上游 GPL-3.0 许可证和版权声明。内置雾凇拼音的 GPLv3 正文、第三方署名及源码
提供说明保存在 `licenses/rime-ice/`，完整汇总见
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。详见
[docs/licensing.md](docs/licensing.md)。

---

## English

RimeFlow is a modern, open-source, cross-platform Rime input method with end-to-end
encrypted clipboard and dictionary sync, private device pairing, and self-hosting support.

### Project Status

The project is currently in **Phase 0: initialization and technical validation**.

- The main repository and three upstream forks are created; client revisions are pinned
  as Git submodules.
- All three clients are pinned to the same official stable librime `1.19.0` release, and
  upstream client builds pass in CI on that unified version. Windows 11 also completed a
  local Weasel build, fixed signing, installation, live TSF input (`nihao` → `你好`),
  uninstall, and restoration of official 0.18.0. macOS also passes a local Xcode 27.3
  fixed-signed universal PKG build, arm64 smoke run, and isolated Rime deployment.
- macOS also has an optional `RIMEFLOW_BUILD=1` isolated development build (`RimeFlow.app`)
  with its own Bundle ID, input sources, connection name, and `~/Library/RimeFlow` data
  directory. Its fixed-signed universal PKG, localization, install script, isolated Rime
  deployment, and `/Library/Input Methods/RimeFlow.app` installation were verified while
  retaining the official Squirrel app. Input-source activation waits for the user to
  log out and back in.
- Rust protocol/sync-core skeletons and a Hono/SQLite server skeleton exist. Universal
  arm64/x86_64 macOS `.a`/`.dylib` artifacts build with an `@rpath` install name; a Swift
  probe runs the arm64 static/dynamic C ABI and links both architectures. Full Squirrel
  integration and Android JNI remain pending.
- Docker Compose, repository scripts, and GitHub Actions workflows are present.
- Stable self-signed identity tools exist for macOS, Windows, and Android. macOS uses a
  SayMint-style fixed certificate, passes signed Squirrel CI (`52251136673`), and has
  completed local signed builds; the isolated RimeFlow identity build also passed signed
  CI (`52329148171`). Windows 11 generated a fixed certificate, signed Weasel
  binaries and installer, completed install/TSF-input/uninstall/restore, configured GitHub
  Secrets, and passed signed CI (`52324039182`); that CI-signed installer was also verified
  on Windows 11 for install, TSF input, uninstall, and official restore. Android release
  signing remains pending.
- Sync is designed local-first with a self-hosted blind relay (VPS, NAS, or home server);
  an official central cloud and raw keystroke upload are not required.
- Pairing, encryption, clipboard sync, and dictionary sync are **not implemented yet**.
- Phase 0 build artifacts are validation outputs, not production releases. Windows and
  Android packages still validate upstream builds; the installed macOS package still needs
  a re-login for input-source activation, and Windows still needs SmartScreen, reboot, and
  independent-identity coexistence verification (the Windows host was shut down on the
  evening of 2026-12-28; those checks resume on next boot).

The project intentionally preserves the upstream input engines and native input-method
integration. librime is not forked or modified; the unified 1.19.0 pin uses small
client-side build compatibility shims where needed.

See the Chinese documentation under [`docs/`](docs) for architecture, security, build,
deployment, licensing, and the detailed roadmap.

Third-party notices and bundled license texts are recorded in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and [`licenses/`](licenses).

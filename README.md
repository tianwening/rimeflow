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
  Weasel、Squirrel、Trime 原版构建验证。
- 已初始化 `rimeflow-protocol`、`rimeflow-sync-core` 和 Hono 服务端骨架。
- 已建立 Docker Compose、初始化/校验脚本和 GitHub Actions 工作流。
- 已提供 macOS/Windows/Android 固定自签名身份工具；macOS 采用与 SayMint 相同的固定证书
  方案，已生成生产证书并配置 GitHub Secrets，完成真实 Squirrel.app 重签与 designated
  requirement 稳定性验证，并接入 Squirrel Makefile/CI（signed CI `52251136673` 通过）；
  Windows/Android 构建签名接入待完成。
- 同步采用本地优先、自托管盲中继设计：跨互联网实时同步可使用用户自己的 VPS、NAS 或家庭
  服务器，不强制官方中心云，不上传原始按键或未授权输入内容。
- **尚未实现**设备配对、加密、WebSocket 同步、剪贴板同步或词库同步业务。
- 三端安装包目前用于验证上游原版构建；在产品标识迁移、签名和集成验证完成前，不得把
  Phase 0 构建物作为可用的 RimeFlow 正式版本发布。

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
- [服务端部署](docs/deployment.md)
- [测试](docs/testing.md)
- [Phase 0 技术验证报告](docs/phase-0-report.md)
- [许可证](docs/licensing.md)
- [路线图](docs/roadmap.md)

### 许可证

主仓库原创代码默认采用 Apache-2.0；服务端包采用 AGPL-3.0-only；三个客户端 Fork
分别保留上游 GPL-3.0 许可证和版权声明。详见 [docs/licensing.md](docs/licensing.md)。

---

## English

RimeFlow is a modern, open-source, cross-platform Rime input method with end-to-end
encrypted clipboard and dictionary sync, private device pairing, and self-hosting support.

### Project Status

The project is currently in **Phase 0: initialization and technical validation**.

- The main repository and three upstream forks are created; client revisions are pinned
  as Git submodules.
- All three clients are pinned to the same official stable librime `1.19.0` release, and
  upstream client builds pass in CI on that unified version.
- Rust protocol/sync-core skeletons and a Hono/SQLite server skeleton exist.
- Docker Compose, repository scripts, and GitHub Actions workflows are present.
- Stable self-signed identity tools exist for macOS, Windows, and Android. macOS uses a
  SayMint-style fixed certificate, was verified by re-signing the real Squirrel.app with
  a stable designated requirement, has a production certificate configured in GitHub
  Secrets, and passes signed Squirrel CI (`52251136673`); Windows/Android build signing
  is still pending.
- Sync is designed local-first with a self-hosted blind relay (VPS, NAS, or home server);
  an official central cloud and raw keystroke upload are not required.
- Pairing, encryption, clipboard sync, and dictionary sync are **not implemented yet**.
- Phase 0 build artifacts are validation outputs, not production releases.

The project intentionally preserves the upstream input engines and native input-method
integration. librime is not forked or modified; the unified 1.19.0 pin uses small
client-side build compatibility shims where needed.

See the Chinese documentation under [`docs/`](docs) for architecture, security, build,
deployment, licensing, and the detailed roadmap.

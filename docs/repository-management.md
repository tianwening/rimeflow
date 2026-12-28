# Git 仓库管理方案

## 1. 仓库布局

| 仓库 | 地址 | 用途 |
| --- | --- | --- |
| 主仓库 | `https://github.com/tianwening/rimeflow` | 公共模块、服务端、脚本、CI、文档 |
| Windows Fork | `https://github.com/tianwening/rimeflow-weasel` | `rime/weasel` 的独立 Fork |
| macOS Fork | `https://github.com/tianwening/rimeflow-squirrel` | `rime/squirrel` 的独立 Fork |
| Android Fork | `https://github.com/tianwening/rimeflow-trime` | `osfans/trime` 的独立 Fork |

主仓库通过 Submodule 引用三个 Fork，不复制上游源码，不丢失独立 Git 历史。

## 2. 初始固定版本

| 客户端 | 子模块路径 | 上游发布 | 固定 commit | 内置 librime |
| --- | --- | --- | --- | --- |
| Weasel | `clients/windows` | `0.18.0` | `f5941e0c582857d6058f22af2418eb293f827d47` | `1.19.0` |
| Squirrel | `clients/macos` | `1.1.2` | `4ff28380fc82a7ca919fdc569ef40162a35297f8` | `1.19.0` |
| Trime | `clients/android` | `v3.3.13` | `1232fe14606c39e39c53f315835709ff450de076` | `1.19.0` |

机器可读版本记录位于 `.github/upstream-pins.json`，由 `scripts/verify-pins.mjs` 校验。
每个引脚同时保留 `base_commit`（上游稳定 tag）与 `commit`（Fork 适配 commit），并校验
三端 librime gitlink 是否等于统一的 `librime_commit`。

## 3. Remote 约定

每个客户端子模块必须保留：

- `origin`：`tianwening/rimeflow-*` Fork，负责日常推送和 PR。
- `upstream`：对应官方仓库，只用于获取上游更新。

`.gitmodules` 额外保存 `upstream` 自定义键；`scripts/configure-remotes.sh` 在初始化时把
origin/upstream 写入子模块本地配置，因此新克隆也能复现。

嵌套第三方依赖（librime、Sparkle、plum、snappy 等）由客户端自身 `.gitmodules` 固定，
直接指向其官方仓库；不为它们人为创建 RimeFlow Fork。

## 4. 初始化与验证

```sh
git clone --recurse-submodules git@github.com:tianwening/rimeflow.git
cd rimeflow
sh scripts/bootstrap.sh
node scripts/verify-pins.mjs --remotes
```

`bootstrap.sh` 执行：

1. `git submodule sync --recursive`
2. `git submodule update --init --recursive`
3. 配置三个客户端 Fork 的 origin/upstream
4. 校验子模块 HEAD、主仓库 gitlink 和 remote 是否与 pin 文件一致

## 5. 公共模块依赖策略

### 5.1 问题

客户端是独立仓库。若直接引用主仓库的相对目录或 Submodule 反向依赖主仓库，会形成：

- Fork 单独克隆后无法构建。
- 主仓库 commit 与客户端依赖范围不一致。
- CI 可能无意间使用未发布的最新公共代码。
- 子模块递归和发布顺序变得不可控。

### 5.2 约束

1. 客户端不得引用主仓库工作区的相对路径。
2. 客户端不得把主仓库作为反向 Submodule。
3. 使用中的公共核心和协议必须有可追踪版本，不能依赖默认分支最新提交。
4. 未启用 RimeFlow 集成时，客户端独立上游构建必须继续可用。

### 5.3 方案

采用 **版本化构建产物 + 锁文件**：

- 主仓库发布 `rimeflow-sync-core` 的平台构建产物、C ABI 头文件和来源元数据。
- 构建产物按版本/commit 生成并附带 SHA-256；客户端锁文件记录版本、commit、目标平台 ABI
  和校验值。
- 客户端集成脚本只从锁定产物下载/校验；禁止静默跟随 `main`。
- 主仓库统一构建可将当前工作区构建产物注入约定目录，但仍使用同一目录结构和锁文件格式。
- Phase 0 只保留最小 C ABI 版本接口，后续在 Phase 1 固化产物命名、符号可见性和发布流程。

## 6. 日常开发流

1. 在主仓库或对应 Fork 创建任务分支。
2. 客户端功能先在 Fork 中提交 PR，通过该平台的构建和测试。
3. 合并 Fork PR 后记录合并 commit。
4. 主仓库执行：

```sh
sh scripts/pin-submodule.sh windows <commit>
```

5. 在主仓库提交 `.gitmodules`/gitlink 更新并运行 `node scripts/verify-pins.mjs --remotes`。
6. 主仓库 CI 运行完整性检查和客户端原版构建工作流。

`pin-submodule.sh` 只接受明确 commit，并在子模块工作区不干净时拒绝操作。

## 7. 递归克隆与可复现构建

- 主仓库 index 中保存三个客户端的精确 gitlink。
- 每个客户端固定自己的嵌套子模块 commit。
- CI 通过 `submodules: recursive` 获取完整依赖树。
- `packages/Cargo.lock` 和 `server/pnpm-lock.yaml` 均提交到仓库。
- 客户端构建依赖上游 `fetch-depth: 0`，保证版本描述和标签计算一致。
- 不在构建脚本中使用“最新 master”作为隐式输入。

## 8. 权限与保护建议

- Fork 默认分支启用保护规则，禁止未审查强制推送。
- 主仓库启用分支保护和必需检查（仓库完整性、Rust、服务端、dependency review）。
- 仅通过 Pull Request 更新子模块 gitlink。
- GitHub token 仅授予必要 `contents`/`pull-requests` 权限。
- 发布签名秘密只放在受保护 environment 或外部安全存储，不写入仓库变量。

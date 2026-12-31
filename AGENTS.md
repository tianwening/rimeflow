# RimeFlow Coding Agent Guidelines

本文件适用于整个 `rimeflow` 主仓库及其直接维护的公共模块、服务端、脚本、CI 和文档。
进入 `clients/` 下的子模块工作时，还必须遵守对应上游仓库中的开发约定。

## 基本原则

- 优先阅读真实源码、官方构建文档和测试结果，不凭空假设上游实现。
- 保持模块边界清晰，优先复用成熟能力，避免过度设计和无必要依赖。
- 不修改 `librime` 核心源码；优先使用公开 API、插件和客户端扩展点。
- 不在 Phase 0/Phase 1 中大规模重构输入法 UI，不提前实现后续阶段功能。
- 文档必须区分“已实现”“已验证”“计划中”“未验证”，不得虚构构建或测试结果。
- 代码命名、接口、协议字段和 Commit 使用规范英文；用户文档以中文为主。
- 不提交密钥、令牌、签名文件、真实用户剪贴板或用户词库数据。
- 不向日志输出剪贴板明文、词库内容、配对码、认证信息或加密密钥。

## 禁止批量删除

禁止通过递归参数、通配符、glob、管道或 `find` 批量删除文件或目录，包括但不限于：

- `rm -rf`、`rm -r`、`rm -R`
- `find ... -delete`、`find ... -exec rm ...`
- `xargs rm`
- `Remove-Item -Recurse`
- `rd /s`、`del /s`

删除文件时，一次只能删除一个明确路径的普通文件，并在执行前确认目标。不得删除目录。
如果确实需要清理多个文件或目录，应停止操作并交给用户手动处理，或逐个取得明确确认。
清理命令也不得通过通配符或模式匹配间接执行。

### 受限例外：构建产物、缓存与临时测试目录

上面「禁止批量删除」对下列白名单目录有受限例外：目标明显闲置或磁盘空间紧张时，agent 可以
自行清理，并在汇报中写明路径与释放空间，无需逐次确认。白名单之外的一切删除仍按上面的规则
执行：一次只删一个明确路径的普通文件，或请用户手动处理。

允许清理的白名单（仅限这些）：

- Rust：`target/`
- Node / 前端：`node_modules/`、`.next/`、`.nuxt/`、`.turbo/`、`.svelte-kit/`、`.output/`、
  `.parcel-cache/`、`.vite/`、`coverage/`
- Python：`.venv/`、`venv/`、`__pycache__/`、`.mypy_cache/`、`.pytest_cache/`、`.ruff_cache/`、`.tox/`
- Flutter / Dart：`build/`、`.dart_tool/`；Swift：`.build/`
- 全局缓存：`~/.npm`、`~/.cache/<缓存目录>`、`~/Library/Caches/<缓存目录>`、`~/.cargo/registry`、
  `~/Library/Developer/Xcode/DerivedData`
- 仅当未被 git 跟踪时：`dist/`（`git ls-files` 有内容就不得删除）
- 临时测试目录：系统临时目录（`/tmp/`、`/private/tmp/`、`$TMPDIR`）下由当前会话或测试明确创建的
  独立临时目录（例如一次性测试数据、构建验证副本、日志目录），须确认不再使用且不含真实用户数据、
  仓库源码或唯一备份

执行例外时必须同时满足：

1. 目标必须是明确的绝对路径，末级目录名属于上述白名单，或为系统临时根目录下的单个独立临时
   测试目录；不得用通配符 / glob / xargs / find 批量匹配，不得直接删除系统临时根目录本身。
2. 删除前用 `git ls-files <目录>` 确认其中没有任何被跟踪内容；有就跳过并告诉用户。
3. `cargo clean` 必须指向含 `Cargo.toml` 的目录（`cargo clean --manifest-path <dir>/Cargo.toml`；
   Tauri 项目常在 `src-tauri/` 下）。每个 git worktree 各自有 `target/`，也要各自清理。
4. `build/` 与 `dist/` 最容易混入非编译产物（如 `saymint/build/asr-models` 是可再下载的模型资产、
   `saymint/output/` 可能含发布包）；不确定就不删，改问用户。
5. 清理前确认没有正在进行的构建 / 编辑器正在使用该目录；清理后在汇报中写明删了哪些路径、
   释放了多少空间。
6. 大构建（Rust / Tauri / Flutter / Electron）开始前先 `df -h`；可用空间少于约 10 GB 时先按
   白名单清理并告知用户。
7. 发现大量过期 worktree 时提醒用户用 `git worktree list` / `git worktree prune` 处理（worktree
   目录本身不在白名单内，不能自行删）。

## 仓库与子模块

- 三个客户端必须保持为 GitHub Fork，不得用复制源码替代 Fork。
- 每个客户端保留 `origin`（`tianwening/rimeflow-*`）和 `upstream`（官方仓库）。
- 主仓库通过 gitlink 固定客户端 commit；更新后必须运行 `node scripts/verify-pins.mjs`。
- 不强制推送、不改写 Fork 历史，不在未验证时同步到上游默认分支。
- 上游更新在独立分支完成，并按 [docs/upstream-sync.md](docs/upstream-sync.md) 执行构建、
  测试和人工审核。

## 公共模块依赖

- 客户端不得通过 `../../packages` 之类的相对路径依赖未版本化源码。
- 客户端集成必须引用带版本号或 commit 的构建产物，并在锁文件中固定校验值。
- 主仓库统一构建读取同一锁文件并生成支持目标平台 ABI 的原生产物。
- 客户端独立构建在未启用 RimeFlow 功能时，必须仍可单独构建上游原版。

## 安全

- 未经审查不得自行设计密码算法或自造认证协议。
- 配对、密钥交换、加密、密钥轮换和撤销实现必须通过威胁建模、测试向量和互操作测试。
- 服务端不得能够读取剪贴板或词库明文。
- 网络、加密和同步任务不得阻塞键盘输入、候选词生成或上屏线程。
- Android 不依赖 Root 或无障碍权限获取剪贴板。
- 敏感内容过滤只能作为辅助保护，不得宣称为百分之百准确。

## 验证

- 公共 Rust 包：`cargo fmt`、`cargo clippy -- -D warnings`、`cargo test`。
- 服务端：类型检查、测试、构建和 Docker Compose 配置校验。
- 客户端：对应平台的官方原版构建与新增模块测试；无法执行的构建或真机测试必须明确记录。
- 不执行真实密钥、签名或发布操作，除非任务明确授权且所需秘密已安全配置。

## 开发验证与打包节奏

- 先验证、后打包：皮肤、配色、字号、圆角、候选窗布局、Rime 配置、键位绑定、输入规则以及一般 UI/逻辑
  改动，优先使用热重载、Debug 构建、单元测试或临时开发安装验证；用户确认前不得生成正式安装包
  （`.pkg`、`.dmg`、安装器、发布 APK/AAB 等），不得替换系统已安装的客户端。
- 只有用户明确要求打包/安装/发布，或改动涉及输入源显示名、图标、Bundle ID、TIS/TSF 注册、签名/公证、
  安装脚本、系统权限等系统级元数据时，才在确认后执行正式签名打包与安装验证。
- 完成轻量验证后先汇报改动、验证方式和仍待确认的效果；用户确认满意后再打包。Debug/未签名产物不得作为
  正式包交付。
- 详细流程和命令见 [docs/development-workflow.md](docs/development-workflow.md)。

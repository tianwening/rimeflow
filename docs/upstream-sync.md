# 上游同步与长期维护

## 1. 当前固定版本

| 客户端 | 固定版本 | 固定 commit | librime |
| --- | --- | --- | --- |
| Weasel | `0.18.0` | `f5941e0c582857d6058f22af2418eb293f827d47` | `1.19.0` (`49c36d6d1b63...`) |
| Squirrel | `1.1.2` | `d2de3af7daf64ceae3f72a1836ffe89f13545ca6` | `1.19.0` (`49c36d6d1b63...`) |
| Trime | `v3.3.13` | `1232fe14606c39e39c53f315835709ff450de076` | `1.19.0` (`49c36d6d1b63...`) |

客户端基线固定稳定发布标签（对应 `base_commit`），RimeFlow 在独立分支
`rimeflow/librime-1.19.0` 上做最小适配，把所有三端的 librime 统一到官方稳定 Release
`1.19.0` 的精确 commit `49c36d6d1b637962900ac0be4e9fc78b5c09ef33`。该版本不是
`latest` 预发布，而是当前最新稳定发布。

## 2. 自动检查

- GitHub Actions：`.github/workflows/upstream-check.yml`，每周一 UTC 03:17 运行，也可手动触发。
- 本地检查：`node scripts/check-upstreams.mjs`。
- 检查内容：
  - 上游最新 GitHub Release 与 pin 的 tag；
  - 三个 Fork 是否仍为官方仓库 Fork；
  - Fork 默认分支是否与上游一致。

当前检查只生成可见报告，不自动合并、不自动推送、不自动发布。

## 3. 更新流程

1. **检查上游**：查看 release、安全公告、构建系统和子模块变化。
2. **准备分支**：

   ```sh
   sh scripts/prepare-upstream-update.sh windows 0.19.0
   ```

   脚本只 fetch 上游并创建 `chore/upstream-<ref>` 分支，不推送或合并。

3. **分析变更**：重点查看 TSF/IMK/InputMethodService 生命周期、settings 入口、签名标识、
   librime 子模块、构建依赖和许可证。
4. **移植 RimeFlow 模块**：保持功能模块边界，解决冲突时不得覆盖 RimeFlow 功能，也不得删除
   上游修复或版权声明。
5. **Fork 内 PR**：推送任务分支到 `origin`，在对应 Fork 仓库创建 PR。
6. **构建测试**：运行客户端原版/集成构建、单元测试和人工验证。
7. **人工审核**：确认差异、风险、迁移、签名与许可证影响。
8. **合并 Fork PR**：记录合并 commit。
9. **更新主仓库 pin**：

   ```sh
   sh scripts/pin-submodule.sh macos <merged-commit>
   node scripts/verify-pins.mjs --remotes
   ```

10. **主仓库 PR 与集成测试**：触发三端工作流和公共模块测试，通过后再合并。

## 4. 冲突与回滚原则

- 上游更新永远在独立分支处理，不在 fix/feature 分支混入大版本合并。
- 冲突解决后必须逐项复核 RimeFlow 自有模块和上游许可证。
- 构建失败不自动升级主仓库 gitlink。
- 合并后出现回归时，可以 revert 主仓库 gitlink 提交；对应 Fork 历史保持不变。
- 禁止未经验证自动发布新版本，发布工作流只创建草稿。

## 5. librime 子模块策略

- 三端统一固定到同一个官方稳定 Release 和精确 commit；每次升级先确认官方稳定 release，
  再在三个 Fork 的独立分支验证构建和兼容性，最后更新 `.github/upstream-pins.json`。
- 不修改 librime 核心源码，不引入私有 librime Fork。平台适配尽量放在客户端构建脚本或
  独立兼容文件中。
- 当前适配事实：
  - Squirrel 上游已包含 librime 1.19.0 适配，Fork 更新子模块和下载脚本资源名，并移植了
    OpenCC 1.4 字典同步修复（`822ed90`，避免旧 `JPVariants*.ocd2` 引用导致构建失败）以及
    输入法注册路径修复（`0cd71a6`，从错误的 `/Library/Input Library/Squirrel.app` 改为
    `/Library/Input Methods/Squirrel.app`）。Fork 的 Makefile 还默认设置
    `MACOSX_DEPLOYMENT_TARGET=13.0`，避免 Xcode 27 拒绝构建 Sparkle `sign_update`；并回补
    `package/add_data_files` 的重复 PBX 对象 ID 清理与确定性 UUID 生成，重复构建幂等。
    Fork 通过 `RIMEFLOW_BUILD=1` 提供独立 `RimeFlow.app` 标识、数据目录与本地化，默认
    `RIMEFLOW_BUILD=0` 仍保持上游 Squirrel 构建身份，便于上游合并和兼容复验；
  - Weasel 上游仍停留在 1.13.1，Fork 仅更新 librime gitlink，由客户端构建/预编译依赖验证兼容性；
  - Trime Fork 移植了 1.19.0 所需的 CMake/JNI 适配；为保持官方 1.19.0 精确 commit，
    在 `app/src/main/jni/librime_compat.cc` 提供 `Code::kIndexCodeMaxLength` 的调试构建
    缺省定义（上游已在 1.19.0 之后的 `b15f0138` 改为 `constexpr`，后续升级到包含该修复的
    稳定版后删除该兼容文件）。
- 修改 librime 核心源码必须单独说明原因、影响、替代方案和上游贡献路径并获确认；当前无此修改。

## 6. 发布前门禁

- 子模块 HEAD 与 pin 文件一致。
- 所有客户端工作流通过；无法自动化的真机项有明确人工记录。
- 公共 Rust 与服务端测试通过。
- 协议兼容性样本通过。
- 许可证和第三方通知文件完整。
- 安装包完成签名策略审查和冒烟测试。
- 发布仍为草稿，必须由维护者人工发布。

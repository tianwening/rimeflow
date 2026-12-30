# Rime 用户词库与词频同步

## 1. 目标

在 Windows、macOS、Android 之间同步用户学习数据，同时避免直接覆盖数据库、多个同步器
同时写入和频繁重新部署。

## 2. 已核实的 librime 原生机制

三端都通过 librime 的用户词库管理器执行同步：

- 安装更新从 `installation.yaml` 读取或生成稳定的 `installation_id`，也可读取自定义
  `sync_dir`。
- `Deployer::user_data_sync_dir()` 返回 `sync_dir / installation_id`。
- `UserDictManager::Backup()` 把某个用户词库备份为
  `sync/<installation_id>/<dict_name>.userdb.txt`。
- `UserDictManager::Synchronize()` 扫描 `sync/` 下其他安装标识目录中的同名
  `<dict_name>.userdb.txt`，逐个验证并合并到本地词库，再写出本机快照。
- `Restore()` 先恢复到临时用户库，确认 `UserDb` 元数据后读取 db name，再由
  `UserDbMerger` 合并到目标用户库。
- 快照使用纯文本 TSV 用户词典格式，扩展名为 `.userdb.txt`，条目值包含 commits、dee 和
  tick 等学习数据。
- `UserDbMerger` 会：
  - 将各设备 tick 统一到最大 tick；
  - 用 `/tick` 归一化衰减值；
  - 取 commits 绝对值较大者、dee 较大者；
  - 保留当前 `user_id` 并写入最大 tick；
  - 对删除/负 commits 也有合并规则，不能把它简化为文件覆盖。

结论：librime 已提供为多安装标识设计的快照和合并机制，RimeFlow 应复用这条路径，而不是直接
传输或覆盖 `.userdb/` LevelDB 文件。

## 3. 三端版本与格式兼容性核查

| 客户端 | librime | commit |
| --- | --- | --- |
| Weasel 0.18.0（Fork） | 1.19.0 | `49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |
| Squirrel 1.1.2（Fork） | 1.19.0 | `49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |
| Trime 3.3.13（Fork） | 1.19.0 | `49c36d6d1b637962900ac0be4e9fc78b5c09ef33` |

静态比较结果：

- 三端现在使用同一 librime 1.19.0 精确 commit，`user_dict_manager.cc`、`user_db.h`、
  `user_db.cc` 及 `UserDbMerger` 合并算法源码完全一致，不再存在跨版本静态差异。
- 相关格式版本和合并行为仍需通过三端真实快照交叉测试验证，尤其是移动端输入方案与桌面
  方案对同一词典名的 tick/commits 处理。

### 3.1 同机双实例基线验证（已完成，2026-12-30）

可重复执行：

```sh
./scripts/verify-rime-dict-sync.sh
```

脚本使用本机 `librime 1.19.0`（commit
`49c36d6d1b637962900ac0be4e9fc78b5c09ef33`）的 `rime_dict_manager` 与
`rime_deployer`，在临时目录中创建两个独立的 `installation_id` 和合成词库，自动清理临时
数据。预期与实测结果一致：脚本所有断言通过并输出 `ALL VERIFICATION CHECKS PASSED`。

已覆盖：

- 双方各自新增词条、同词学习/衰减、tombstone 与相反符号的合并规则；
- 重复恢复（`-r`）和重复导入（`-i`）后快照字节一致；
- 缺失文件、空文件、缺少元数据、错误 db type、缺文件头、截断记录、畸形列、无效 UTF-8、
  非法 tick、CRLF 与 `nan` dee 等损坏输入，确认本地原有词条不被破坏。

边界：该脚本只验证同一台 macOS 上的两个 librime 实例，不包含 macOS ↔ Android/Windows
跨架构快照传输、客户端调度、并发写入或部署中断；这些仍属 Phase 3 待验证项。

因此，结构兼容性证据较强，**尚未通过**的项是：

- 在三种架构上生成快照，再由另外两种客户端实际合并的交叉测试；
- 同一输入方案不同版本下的词典名/tick 行为；
- 跨客户端并发合并、真实快照传输和部署中断/回滚测试。

## 4. 数据分类

### 4.1 可同步

- 用户自造词、词频、commits/dee/tick 等用户库学习数据（通过 `.userdb.txt` 快照）。
- 用户自定义短语中可跨平台共享的文件。
- 与设备无关、可解析的用户方案补丁和自定义配置。
- 用户明确选择的 Lua 脚本和版本兼容的扩展配置。
- 输入方案清单中适合跨平台共享的部分。

### 4.2 默认不同步或需单独策略

- 平台专属 UI、字体、窗口、快捷键和安装路径配置。
- 与 librime 版本/客户端实现相关的缓存、编译产物、`.bin`、`.reverse.kct`。
- 正在使用的 `.userdb` LevelDB 文件、锁文件、临时文件、日志。
- 登录令牌、密钥、设备标识和平台安全存储内容。
- 第三方输入方案/词库本体及其许可证不允许的再分发内容。
- 输入方案专用的 `installation_id` 不能用来冒充另一设备。

## 5. RimeFlow 集成架构（Phase 3）

1. RimeFlow Sync Core 在本机维护隔离的同步暂存根目录。
2. 出站时调用 Rime 原生备份或 CLI/JNI 导出，收集 `<installation_id>` 下的用户快照和用户明确
   选择的配置清单。
3. 清单只包含白名单文件，排除缓存与敏感文件；对内容分块、加密、上传。
4. 入站时先在隔离目录校验、解密、防路径穿越和空间限制检查。
5. 将远端设备的快照物化到 librime 可识别的不同 `installation_id` 目录，避免覆盖本机 ID。
6. 在安全时机调用 librime `RimeSyncUserData` / 等价原生同步，让 `UserDictManager` 和
   `UserDbMerger` 完成合并。
7. 合并后生成新的本地快照并更新清单；失败时保留原始快照和备份。

不得：

- 用网络文件替换本机正在使用的 `.userdb/` 目录。
- 把多台设备的同一命名快照以“数据库文件覆盖”的方式直接写入用户目录。
- 在按键/候选线程中执行合并或重新部署。

## 6. 客户端现有同步接入点

- Weasel：`WeaselDeployer /sync` 调用 `sync_user_data`，并协调 WeaselServer 进入/退出
  maintenance mode；同步期间不能影响 TSF 输入路径。
- Squirrel：`SquirrelApplicationDelegate.syncUserData()` 调用 `sync_user_data()`；
  RimeFlow 应在原同步完成后读取/处理独立结果，不与其并发触发。
- Trime：`Rime.syncUserData()` 等待部署完成事件并同步应用外部目录；
  `BackgroundSyncWork` 已提供周期任务框架，但必须重新评估周期、电源和外部存储条件。

RimeFlow 需要显式协调：任一时刻同一用户数据目录只允许一个同步/部署维护者。

## 7. 调度与部署

- 初始自动间隔可采用 10 分钟并允许用户调整；实际最小间隔需考虑电量和上游实现。
- 仅在本机词库发生变化、存在远端新修订或用户手动触发时执行。
- 空闲、屏幕锁定时按平台能力执行；Android 使用 WorkManager 约束，不保证精确时刻。
- 大词库/雾凇拼音可延长间隔或使用“仅在充电/Wi-Fi”等用户选项。
- 合并后延迟并合并部署请求，避免每次小变更都触发 Rime 重新部署。
- 输入会话活跃时可延迟到空闲；部署中断时保留快照并重试。
- 每台设备保存最后成功清单、远端游标、失败原因和备份时间。

## 8. 冲突、备份与恢复

- 用户词典合并：由 librime 的 tick/commits/dee 规则解决；RimeFlow 不做额外的整文件覆盖。
- YAML/结构化配置：使用三方合并，检测本地、远端和基线差异；自动不能安全合并的冲突保留
  多版本并要求用户选择或编辑。
- Lua 脚本：按 digest 检测变更，不覆盖本地手工修改；执行前提示来源和版本。
- 每次合并前保存压缩/加密的本地回滚点；按数量和天数清理。
- 损坏或 schema 不匹配的快照进入隔离区，显示可恢复的错误，不阻塞输入。
- 恢复必须可由用户手动触发，并记录不含词条明文的摘要和数量。

## 9. 雾凇拼音与九宫格兼容

已核实的上游 `iDvel/rime-ice` 信息：

- 方案 `rime_ice` 使用 `rime_ice.dict.yaml`，依赖 `melt_eng`、`radical_pinyin`、Lua 脚本和
  较大词库；许可证为 GPL-3.0。
- 仓库另有 `t9.schema.yaml`，说明其适配仓/元书输入法和 T9 processor，使用数字映射和
  `custom_phrase_t9` 等组件。
- Trime 基线不包含 `t9.schema.yaml`、`t9_processor` 或九宫格键盘 preset。

因此 Phase 3 必须分别验证：

1. 桌面全拼 `rime_ice` 的词库快照可在 Windows/macOS 之间合并。
2. 九宫格 `t9` 是否拥有独立用户库；若与全拼共享字典，学习数据在两种输入方式间是否一致。
3. Trime 能否注册 `t9_processor` 并正确映射数字键；否则先完成处理器和键盘适配。
4. Lua、方案补丁、词典版本和 OpenCC 资源不一致时的降级与提示。
5. 不应在 RimeFlow 安装包中未经审查直接打包第三方方案/词库；需遵循 GPL 和归属要求。

## 10. 对坚果云、WebDAV 等现有同步的兼容

- 检测用户现有 `sync_dir`、云盘客户端目录和已存在的其他安装标识快照。
- 首次启用 RimeFlow 时提示可能的多写者冲突，要求选择唯一主同步机制或只读导入。
- 迁移前创建本地完整备份；先导入现有快照，再由 Rime 原生合并。
- 不得在 RimeFlow 运行期间让 WebDAV/坚果云同时写同一个 `sync/` 目录。
- 提供“退出 RimeFlow 同步并恢复原 sync_dir”的明确路径。
- 若用户选择仅 RimeFlow，RimeFlow 使用专用受控 sync root，并在设置中清楚显示路径。

## 11. Phase 3 验收矩阵

- Weasel ↔ Squirrel 双向词频、自造词和自定义短语合并。
- Android Trime ↔ 桌面端全拼方案合并；验证 `installation_id` 彼此独立。
- 雾凇拼音全拼在两端学习数据合并，且部署后候选词/词频符合预期。
- 九宫格 `t9` 在支持后做单独合并和与全拼共享策略验证。
- 并发编辑、删除、损坏快照、磁盘不足、部署中断、网络中断和恢复。
- 现有 WebDAV/坚果云用户迁移及回退流程。
- 合并前后词条统计、无原始数据库覆盖、性能与耗电数据。

# 输入方案独立更新机制设计

> 状态：架构设计，尚未实现客户端更新 UI/下载器。当前已实现的是固定版本内置资源、
> 来源校验和 CI 部署验证。

## 1. 目标

雾凇拼音发布新版本后，用户不需要更新整个 RimeFlow 应用，即可获得新版方案与词库；更新
失败能回滚；用户词库、配置、短语和双拼设置不受影响；不修改系统签名后的应用包。

## 2. 不直接覆盖应用自带资源

macOS 应用包和 Windows 安装目录属于受签名/安装完整性保护的共享资源。运行中直接把
上游文件写入 `SharedSupport` 或安装目录会带来三类问题：

1. macOS 修改 `.app` 会破坏代码签名，后续升级/安全校验失败；
2. 更新失败时难以恢复，无法保证用户仍可输入；
3. 上游 `default.yaml`、`lua/`、词库文件与用户自定义文件混在一起，容易覆盖用户改动。

因此内置资源只作为**不可变兜底版本**，运行时更新写入用户可写的应用数据目录。

## 3. 推荐架构

每个平台维护一个 RimeFlow Resource Store：

```text
<app-data>/rimeflow/resources/
  rime-ice/
    active.json                  # 活动版本、manifest hash、安装时间
    versions/
      2026.06.30/
        payload/                 # 展开后的上游文件 + RimeFlow 适配层
        manifest.json
        licenses/
    staging/                     # 下载与验证中的临时目录
```

标准 Rime 用户目录（`~/Library/Rime`、`%APPDATA%\Rime` 或 Trime 用户目录）继续独立
保存用户配置、`*.custom.yaml`、`*.userdb`、`custom_phrase.txt`、同步数据等。

客户端启动时解析活动版本：

1. 没有活动版本或校验失败：使用应用内置资源；
2. 存在有效活动版本：使用活动版本的 `payload` 作为 Rime 共享资源目录；
3. 用户仍是标准 Rime 用户目录作为 `user_data_dir`，编译缓存仍进入用户侧
   `build`/staging，不写回资源版本目录。

桌面端可在 Squirrel/Weasel 的 Rime 初始化处把 `shared_data_dir` 指向活动版本；
Android 在 Trime 的 `Rime.startRime` 参数或 `DataManager` 层选择活动目录。此改动需要
单列任务，并需验证 Rime 对 prebuilt 目录、部署任务和插件加载路径的兼容性。

## 4. 更新包由 RimeFlow CI 产出

用户不应直接从未经校验的上游主分支或临时 Release 资产自动安装。CI 在 pin 更新后：

1. 确认上游 tag 与 commit，下载并校验官方资产 SHA-256；
2. 生成 RimeFlow 规范化资源包，包含 RimeFlow 适配层、许可证、Credits 和完整文件清单；
3. 在三端隔离环境运行部署测试与候选冒烟测试；
4. 生成带版本、最低应用版本、平台、文件大小、SHA-256 和许可信息的 manifest；
5. 使用项目已有的发布签名体系对 manifest 签名，并发布资源包及对应源码归档。

`scripts/check-upstreams.mjs` 检测上游新版本时只采纳符合 `YYYY.MM.DD` 的正式日期
Release，忽略上游遗留的 `nightly` 与 `tools` 标签；GitHub 的 `/releases/latest`
在该仓库会返回 `nightly`，不能直接使用。CI 中应传入 `GITHUB_TOKEN` 以避免 API 限流。

建议的 manifest 语义（字段名可在实现时调整）：

```json
{
  "schemaVersion": 1,
  "component": "rime-ice",
  "version": "2026.06.30",
  "minAppVersion": "0.1.0",
  "platforms": ["macos", "windows", "android"],
  "archive": {
    "url": "https://.../rime-ice-2026.06.30-rimeflow.1.zip",
    "sizeBytes": 0,
    "sha256": "..."
  },
  "upstream": {
    "repository": "https://github.com/iDvel/rime-ice",
    "tag": "2026.06.30",
    "commit": "..."
  },
  "license": "GPL-3.0-only",
  "signatures": []
}
```

签名方案必须复用项目已经过威胁建模的发布签名机制，不自行设计密码算法或密钥协议。
SHA-256 只用于完整性校验，不能单独替代可信来源认证。

## 5. 下载、应用与回滚流程

1. 用户点击托盘/设置页的“检查雾凇拼音更新”（也可由后台静默检查，但只提示、不自动切换）；
2. 客户端读取签名 manifest，比较版本与最低应用版本；
3. 用户确认后下载到 `staging/`；
4. 校验签名、大小、SHA-256，安全解包（拒绝绝对路径、`..`、符号链接和越界文件）；
5. 在隔离目录用 librime 的部署流程做一次编译检查；
6. 全部通过后把版本目录移动到 `versions/<version>`，原子替换 `active.json`；
7. 保留上一版本用于回滚；失败时删除本次 staging，不改变 `active.json`；
8. 输入法引擎在空闲/重新加载后使用新资源，不在正在输入组合时热切换；如果部署失败则
   自动切回上一活动版本或内置兜底版本。

移动端可由设置页手动触发；后台检查可使用 WorkManager，但不应在用户毫不知情时替换
当前资源。下载不阻塞输入法主线程。

## 6. 用户词库与同步

- Rime 用户词库（`*.userdb`）、用户词频、`*.custom.yaml`、短语文件、双拼配置及方案选择
  继续使用标准 Rime 用户目录和 Rime 的同步机制；
- 资源更新不打包、不覆盖、不删除这些文件；
- 更新时若新版 schema ID 发生变化，需要显式迁移 `user.yaml` 的方案选择并保留旧词库，
  不得静默改 db 结构；
- 雾凇与万象的编码和用户库不强制共享；跨方案迁移需独立转换工具并保留原库。

## 7. 交互建议

- Windows：托盘菜单增加“检查雾凇拼音更新”，设置页显示当前版本、上游版本和“恢复内置版本”；
- macOS：菜单栏/Squirrel 设置中提供同等入口；
- Android：设置页“输入方案”中提供版本、检查更新、下载/应用和回滚；
- 首次下载是显式动作；后续可以默认每周后台检查一次，发现更新只显示角标提示；
- 下载和部署过程显示进度、校验失败原因和“保持当前版本”按钮。

## 8. 为什么不让用户更新整个应用

雾凇词库更新频率通常高于客户端代码发布频率；把词库绑定到应用发版会增加下载体积、
审核/签名成本和用户等待时间。将资源包与客户端解耦，同时保留内置兜底版本，可以兼顾
离线首次安装、可回滚和持续更新。

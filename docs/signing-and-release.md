# 签名、安装与发布策略

## 1. 当前状态

项目当前没有：

- Apple Developer 付费账号或 Developer ID 证书；
- Windows 商业代码签名证书；
- Android 正式 Release Keystore。

Phase 0 不购买证书。现阶段只生成开发验证包；Android Debug APK 可使用标准 Debug Keystore，
正式发布前必须创建并安全保存 RimeFlow 自己的 Release Keystore。

## 2. macOS

### 2.1 无付费证书构建

- 使用完整 Xcode 构建 `Squirrel.app`。
- `make package` 在没有 `DEV_ID` 时不执行 Developer ID 签名、公证和 stapling。
- 可验证 Ad-hoc signing；重新编译后的官方程序不能依赖原官方签名。
- 官方工程 entitlement 当前包含网络客户端、禁用 library validation 和关闭 App Sandbox；
  RimeFlow 集成时需重新审查最小权限，不要直接扩大 entitlement。
- 目标部署版本为 macOS 13.0，CI 尽量验证 arm64 与 x86_64；实际 Intel/Apple Silicon 安装
  行为仍需人工测试。

### 2.2 安装与系统安全

- 输入法安装到 `/Library/Input Methods`，由 `TISRegisterInputSource` 注册并通过
  `TISEnableInputSource` 启用。
- 安装后可能需要注销/重新登录；应提供明确卸载和重新登录提示。
- 不要求用户关闭 Gatekeeper、SIP 或其他系统安全机制。
- 未签名/临时签名包的 Gatekeeper 提示、右键打开或系统设置授权流程必须按目标 macOS
  版本记录；不得把绕过安全机制写成推荐步骤。
- 若系统对输入法作为系统组件提出签名/权限限制，Phase 0/1 验证结果决定是否必须调整签名策略，
  不得通过复用官方开发者私钥规避。

### 2.3 共存标识

当前 Squirrel 固定使用：

- Bundle ID：`im.rime.inputmethod.Squirrel`
- 输入源：`im.rime.inputmethod.Squirrel.Hans` / `.Hant`
- IMK 连接名：`Squirrel_Connection`
- 安装路径名：`Squirrel.app`

RimeFlow 正式包必须使用独立 Bundle ID、连接名、输入源 ID、应用名和用户数据目录；在 Phase 0
原版构建通过前不全局替换。迁移工具需要把可选配置复制到新目录，并让用户明确选择是否继续使用
原版。

## 3. Windows

### 3.1 未商业签名验证

- Phase 0 允许生成未商业签名的 NSIS 安装包。
- 必须验证 Windows SmartScreen 提示、安装路径、TSF 注册、登录后启用、安装/卸载及进程退出。
- 不购买证书，不用其他项目的证书签名或伪装发布者。
- 发布流程记录签名状态和校验和；未签名包必须标为开发验证。

### 3.2 当前 TSF 标识与共存风险

上游固定版本使用：

- Text Service CLSID：`{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}`
- Profile GUID：`{3D02CAB6-2B8E-4781-BA20-1C9267529467}`
- 注册表根：`Software\Rime\Weasel`
- 进程/可执行文件：`WeaselServer.exe`、`WeaselDeployer.exe`、`WeaselTSF.dll` 等
- 默认服务启动项名：`WeaselServer`

RimeFlow 正式版必须生成并固定新的 CLSID/Profile GUID、注册表根、安装目录、服务启动项名、
卸载项、用户数据目录和日志目录。修改必须在原版构建和 TSF 冒烟测试完成后单独进行。

## 4. Android

- Debug 构建使用开发 Debug Keystore，可安装验证但不可作为正式升级链。
- 正式发布创建 RimeFlow 自己的 Release Keystore，确定 `applicationId` 后长期保管。
- `keystore.properties`、`.jks` 和密码通过本地安全存储或 CI Secrets 注入；
  `.gitignore` 已排除常见签名文件。
- 丢失 Release Keystore 会破坏后续覆盖升级，必须离线备份并限制访问。
- 禁止把私钥、password或签名文件提交到 Git、Issue、日志或构建产物。
- Android Release APK 必须签名；若未提供签名配置，发布流程必须失败，不能发布未签名产物。

## 5. 品牌与标识迁移原则

| 项目 | 当前上游值 | RimeFlow 方向 |
| --- | --- | --- |
| 产品名 | Weasel / Squirrel / Trime | RimeFlow / 流韵输入法 |
| Windows CLSID / GUID | 上游固定值 | 生成独立 GUID，禁止重用 |
| macOS Bundle/Input Source ID | `im.rime.inputmethod.Squirrel*` | 独立 `RimeFlow` 标识 |
| Android applicationId | `com.osfans.trime`（debug 加 `.debug`） | 独立 RimeFlow applicationId |
| 用户数据/日志目录 | 各上游路径 | 独立目录，支持从上游迁移 |
| 后台服务/进程名 | WeaselServer / 输入法进程 | 独立且可由主程序管理 |

标识迁移必须在三个上游原版构建通过后按平台单独进行，并保留上游版权、许可证和兼容说明。
在任何平台修改名称前先完成 [licensing.md](licensing.md) 中的归属检查和名称风险确认。

## 6. 发布流程

1. 维护者确认子模块 pin、文档、许可证和变更日志。
2. 公共 Rust/协议与服务端测试通过。
3. 三个客户端工作流构建成功并保留产物哈希。
4. 运行安装、升级、卸载、共存和基本输入测试。
5. 对 Phase 1 之后版本执行协议、安全、加密和跨端同步测试。
6. 签名：Android 必须签名；macOS/Windows 根据当时证书策略处理。
7. 生成 SBOM/第三方许可证清单和发布说明。
8. 版本标签触发 `.github/workflows/release-draft.yml`，只创建草稿预发布。
9. 至少一名维护者人工下载草稿产物复验后，才手动公开。

当前禁止：

- 未经测试自动公开新版本；
- 用官方账号或证书签署 RimeFlow 包；
- 泄露、复用或伪造签名密钥；
- 将未签名验证包描述为可安全分发的正式版本。

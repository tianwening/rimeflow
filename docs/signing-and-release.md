# 签名、安装与发布策略

## 1. 当前状态与策略

项目当前没有：

- Apple Developer 付费账号或 Developer ID 证书；
- Windows 商业代码签名证书；
- Android 正式 Release Keystore。

Phase 0 不购买商业证书，也不复用官方签名身份。现阶段只生成开发验证包；Android Debug
APK 可使用标准 Debug Keystore，正式发布前必须创建并安全保存 RimeFlow 自己的 Release
Keystore。

目标策略是 macOS 与 Windows 的正式构建不再使用 ad-hoc 签名（`codesign --sign -` 或完全
未签名），而是使用**项目自行生成、长期复用、可跨构建保持身份稳定**的自签名代码签名证书。
当前 macOS/Squirrel 已完成接入与本地真实产物验证，Windows/Android 构建签名接入待完成：

| 方案 | 身份稳定性 | 系统默认信任 | 适用场景 |
| --- | --- | --- | --- |
| Ad-hoc `-` / 未签名 | 每次产物哈希变化，无发布者身份 | 否 | 仅本地冒烟和未签名 CI 归档 |
| RimeFlow 自签名证书 | 证书指纹与签名身份跨构建稳定 | 否，需用户手动信任 | 开发、内部、私人设备分发 |
| 商业证书（未来可选） | 稳定 | macOS 可公证；Windows 可积累 SmartScreen 信誉 | 面向公众的正式发布 |

自签名只能解决“每次重新打包身份都会变”的问题，**不能替代 Apple 公证或商业 CA**：

- macOS Gatekeeper 对未经 Apple 公证的下载包仍会拦截，用户需要在系统设置中明确允许，
  或手动信任 RimeFlow 的证书；不得要求用户全局关闭 Gatekeeper 或 SIP。
- Windows SmartScreen 对自签名发布者仍可能提示“未知发布者”；用户在本机信任证书后，
  Authenticode 校验和发布者名称可保持稳定，但不会自动获得 SmartScreen 信誉。
- 自签名证书、私钥、PFX、Keystore 和口令只能保存在本地安全存储或 CI Secrets 中，
  严禁提交到 Git、Issue、日志或构建产物。

## 2. 稳定自签名身份

生成脚本位于 `scripts/signing/`，默认写入用户目录，不写入仓库：

- macOS：`scripts/signing/generate-macos-cert.sh`
- Windows：`scripts/signing/generate-windows-cert.ps1`
- Android：`scripts/signing/generate-android-keystore.sh`

使用方式与 CI Secret 命名见 [scripts/signing/README.md](../scripts/signing/README.md)。

### 2.1 macOS 自签名

采用与 SayMint 相同的固定自签名模型，核心是让 designated requirement 从随构建变化的
`cdhash` 变为稳定的 `certificate leaf`：

- `scripts/signing/generate-macos-cert.sh` 生成长期自签名 Code Signing 证书：
  CN=`RimeFlow Stable Signing`，RSA 2048，有效期 7300 天；Subject 仅保留 CN
  （不加 `O`/`OU` 或 `authorityKeyIdentifier`，否则 `codesign` 会生成
  `certificate root` 而非 `certificate leaf`）。同时导出加密 PKCS#12 和随机口令文件，
  默认写入 `~/.config/rimeflow/signing/macos/`。
- `scripts/signing/import-mac-cert.sh` 把证书导入独立钥匙串
  `~/Library/Keychains/rimeflow-signing.keychain-db`，不写入 `login.keychain-db`；
  导入时仅授权 `/usr/bin/codesign` 并设置 partition list，不添加系统信任设置；
  支持幂等导入、`--check` 和 `--cleanup`。
- `scripts/signing/check-sign-identity.sh` 通过真实签名探针验证私钥可用，并断言
  requirement 绑定 `certificate leaf`；失败直接退出，不静默回退 ad-hoc。
- `clients/macos/package/sign_app_self_signed` 与 Makefile 已接入：
  `RIMEFLOW_SIGN_IDENTITY` / `RIMEFLOW_SIGN_KEYCHAIN` 存在时用
  `codesign --force --deep --timestamp=none` 重签 `Squirrel.app`，随后校验签名、Authority、
  非 ad-hoc 与 `certificate leaf`；不调用 Developer ID、notarization、stapler 或 `spctl`。
- `client-squirrel.yml` 在非 PR 构建中通过 `MACOS_CERTIFICATE` /
  `MACOS_CERTIFICATE_PASSWORD` 注入证书，构建后再次校验，结束时清理临时钥匙串与密钥文件；
  `workflow_call` 强制要求签名，缺少 Secrets 直接失败。`pull_request` 保持 unsigned/ad-hoc。
  校验同时固定 `certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`，防止误用其他证书。
- 本地已完成真实 CI 产物重签验证：以临时证书及最终生产证书分别重签上一轮
  `Squirrel-1.1.2.pkg` 内的通用 `Squirrel.app`，`codesign --verify --deep --strict` 通过，
  `Authority=RimeFlow Stable Signing`，生产证书 requirement 为
  `identifier "im.rime.inputmethod.Squirrel" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；
  修改资源模拟重建后 CDHash 变化，但 requirement 完全不变；`spctl` 拒绝符合预期。
- 2026-12-28 已生成生产证书（SHA-1
  `F2:2E:2C:9B:37:8D:A2:F6:63:15:B4:C3:31:0A:65:E0:3B:BE:02:F3`），写入 GitHub Secrets
  `MACOS_CERTIFICATE` / `MACOS_CERTIFICATE_PASSWORD`，并导入本地独立钥匙串。
  带签名的 Squirrel CI `52251136673`（`runner=macos-15-intel`）已通过并上传
  `rimeflow-squirrel-signed`；详见 [testing.md](testing.md)。
- **关键边界**：固定自签名可保留 TCC 权限（辅助功能、麦克风等），但从 ad-hoc 升级到固定证书
  版本时用户需重新授权一次；且 `login.keychain-db` ACL 对不受信任证书可能回退到 CDHash
  匹配，更新后仍可能弹密码框。同步密钥存储需在 Phase 1 单独验证，不能承诺所有钥匙串项
  自动继承。

### 2.2 Windows 自签名

- 脚本使用 `New-SelfSignedCertificate -Type CodeSigningCert` 生成 RSA 3072 自签名证书
  （默认 Subject：`CN=RimeFlow Stable Signing, O=RimeFlow`），导出 `.cer` 与受口令保护的
  `.pfx`，并打印稳定指纹。
- 使用 `signtool sign /fd SHA256 /f <pfx> /p <passphrase>` 对 Weasel 的 EXE/DLL/安装包
  逐个签名；不要在 CI 日志中回显口令或 PFX 内容。
- 用户或设备需将 `.cer` 导入“受信任的根证书颁发机构”和“受信任的发布者”后，才会在本机
  显示为受信任发布者；否则 SmartScreen 仍可能警告。
- **尚未完成**：本阶段只完成脚本与文档，未在 Windows 环境中执行生成/签名验证，
  也未在工作流中启用签名，需在 Windows 人工或 CI 上实测后记录结果。

### 2.3 Android Release Keystore

- Debug 构建可使用标准 Debug Keystore，但正式发布必须使用 RimeFlow 自己的 Release
  Keystore（推荐 PKCS12 `.jks`，RSA 4096，别名 `rimeflow`）。
- `keytool` 生成脚本已在仓库中；本机缺少可用 JDK/Java Runtime，脚本未在本地执行验证，
  需在带 JDK 的环境或 Android CI 上复验。
- Keystore 必须离线备份；一旦丢失，后续 APK 无法覆盖升级已安装版本。CI 通过 Secrets
  注入，不写入仓库。
- Release 签名配置与 CI 发布签名尚未接入 Gradle 工作流；当前 Trime CI 产物为 Debug APK。

## 3. macOS

### 3.1 无付费证书构建

- 使用完整 Xcode 构建 `Squirrel.app`。
- `make package` 在没有 `DEV_ID` 且没有 `RIMEFLOW_SIGN_IDENTITY` 时保留上游 ad-hoc 构建，
  不执行 Developer ID 签名、公证和 stapling。
- 设置 `RIMEFLOW_SIGN_IDENTITY`（以及可选的 `RIMEFLOW_SIGN_KEYCHAIN`）时走稳定自签名路径，
  由 `package/sign_app_self_signed` 重签应用；`DEV_ID` 与该变量互斥，上游 Developer ID
  路径保持不变。
- 外层 `.pkg` 当前保持未签名；自签名包不能公证，Gatekeeper 仍会提示。重新编译后的官方
  程序不能依赖原官方签名。
- 官方工程 entitlement 当前包含网络客户端、禁用 library validation 和关闭 App Sandbox；
  RimeFlow 集成时需重新审查最小权限，不要直接扩大 entitlement。
- 目标部署版本为 macOS 13.0，CI 尽量验证 arm64 与 x86_64；实际 Intel/Apple Silicon 安装
  行为仍需人工测试。

### 3.2 安装与系统安全

- 输入法安装到 `/Library/Input Methods`，由 `TISRegisterInputSource` 注册并通过
  `TISEnableInputSource` 启用。
- 安装后可能需要注销/重新登录；应提供明确卸载和重新登录提示。
- 不要求用户关闭 Gatekeeper、SIP 或其他系统安全机制。
- 未签名/临时签名包的 Gatekeeper 提示、右键打开或系统设置授权流程必须按目标 macOS
  版本记录；不得把绕过安全机制写成推荐步骤。
- 固定自签名保留 TCC 授权的机制与边界见 2.1：首次从 ad-hoc 切换或更换证书后需重新授权；
  配置 GitHub Secrets 后由 CI 验证签名包，不能把未签名的 PR 产物当作发布包。
- 若系统对输入法作为系统组件提出签名/权限限制，Phase 0/1 验证结果决定是否必须调整签名策略，
  不得通过复用官方开发者私钥规避。

### 3.3 共存标识

当前 Squirrel 固定使用：

- Bundle ID：`im.rime.inputmethod.Squirrel`
- 输入源：`im.rime.inputmethod.Squirrel.Hans` / `.Hant`
- IMK 连接名：`Squirrel_Connection`
- 安装路径名：`Squirrel.app`

RimeFlow 正式包必须使用独立 Bundle ID、连接名、输入源 ID、应用名和用户数据目录；在 Phase 0
原版构建通过前不全局替换。迁移工具需要把可选配置复制到新目录，并让用户明确选择是否继续使用
原版。

## 4. Windows

### 4.1 未商业签名验证

- Phase 0 允许生成未商业签名的 NSIS 安装包。
- 必须验证 Windows SmartScreen 提示、安装路径、TSF 注册、登录后启用、安装/卸载及进程退出。
- 不购买证书，不用其他项目的证书签名或伪装发布者。
- 稳定自签名接入后，安装包应统一使用项目证书签名，并记录证书指纹与产物哈希；自签名仍
  不保证消除 SmartScreen 首次提示。
- 发布流程记录签名状态和校验和；未签名包必须标为开发验证。

### 4.2 当前 TSF 标识与共存风险

上游固定版本使用：

- Text Service CLSID：`{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}`
- Profile GUID：`{3D02CAB6-2B8E-4781-BA20-1C9267529467}`
- 注册表根：`Software\Rime\Weasel`
- 进程/可执行文件：`WeaselServer.exe`、`WeaselDeployer.exe`、`WeaselTSF.dll` 等
- 默认服务启动项名：`WeaselServer`

RimeFlow 正式版必须生成并固定新的 CLSID/Profile GUID、注册表根、安装目录、服务启动项名、
卸载项、用户数据目录和日志目录。修改必须在原版构建和 TSF 冒烟测试完成后单独进行。

## 5. Android

- Debug 构建使用开发 Debug Keystore，可安装验证但不可作为正式升级链。
- 正式发布创建 RimeFlow 自己的 Release Keystore，确定 `applicationId` 后长期保管。
- `keystore.properties`、`.jks` 和密码通过本地安全存储或 CI Secrets 注入；
  `.gitignore` 已排除常见签名文件。
- 丢失 Release Keystore 会破坏后续覆盖升级，必须离线备份并限制访问。
- 禁止把私钥、password或签名文件提交到 Git、Issue、日志或构建产物。
- Android Release APK 必须签名；若未提供签名配置，发布流程必须失败，不能发布未签名产物。

## 6. 品牌与标识迁移原则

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

## 7. 发布流程

1. 维护者确认子模块 pin、文档、许可证和变更日志。
2. 公共 Rust/协议与服务端测试通过。
3. 三个客户端工作流构建成功并保留产物哈希。
4. 运行安装、升级、卸载、共存和基本输入测试。
5. 对 Phase 1 之后版本执行协议、安全、加密和跨端同步测试。
6. 签名：Android Release 必须使用项目 Release Keystore；macOS 草稿发布要求配置固定自签名
   Secrets 并校验 `certificate leaf`；Windows 构建签名接入完成前仍须显式标记为开发验证。
   禁止用 ad-hoc 身份作为正式发布签名。
7. 生成 SBOM/第三方许可证清单和发布说明。
8. 版本标签触发 `.github/workflows/release-draft.yml`，只创建草稿预发布。
9. 至少一名维护者人工下载草稿产物复验后，才手动公开。

当前禁止：

- 未经测试自动公开新版本；
- 用官方账号或证书签署 RimeFlow 包；
- 泄露、复用或伪造签名密钥；
- 将未签名验证包描述为可安全分发的正式版本。

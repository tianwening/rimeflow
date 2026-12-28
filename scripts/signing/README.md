# RimeFlow 稳定自签名工具

本目录用于生成 RimeFlow 的**长期固定自签名身份**，替代每次打包都会变化的 ad-hoc 签名。
证书、私钥、PKCS#12、PFX、Keystore 和口令都属于敏感材料，严禁提交到 Git、Issue、日志或构建产物。

三种身份的边界：

| 方式 | 应用身份（designated requirement） | 跨构建稳定 | 系统默认信任 |
| --- | --- | --- | --- |
| Ad-hoc（macOS `codesign --sign -`） | `cdhash`，随二进制变化 | 否 | 否 |
| 固定自签名证书 | `identifier` + `certificate leaf` | 是 | 否，需用户手动允许或信任 |
| Apple Developer ID / 商业证书 | 开发者/团队身份 | 是 | macOS 可公证；Windows 可积累 SmartScreen 信誉 |

## macOS

采用与 SayMint 相同的固定自签名模型：一张长期证书 + 独立钥匙串 + 同一 Bundle ID。
macOS TCC 会把辅助功能、麦克风等授权绑定到应用的 designated requirement；ad-hoc 签名绑定
每次构建都变化的 `cdhash`，固定证书则绑定证书 leaf 指纹，因此同一证书签出的更新包会被
系统视为同一个应用，授权得以保留。

### 生成（只做一次）

```sh
scripts/signing/generate-macos-cert.sh
```

默认输出到 `~/.config/rimeflow/signing/macos/`：

- `rimeflow-macos-signing.p12`：加密的 PKCS#12；
- `rimeflow-macos-signing.p12.passphrase`：随机口令，权限 600；
- `rimeflow-macos-signing.crt`：公开证书，可用于用户手动信任；
- `rimeflow-macos-signing.cnf`：生成配置。

默认证书参数：CN=`RimeFlow Stable Signing`、RSA 2048、有效期 7300 天（约 20 年）。
Subject **只保留 CN**，不添加 `O`、`OU` 或 `authorityKeyIdentifier`：
实测在 Subject 中加入 `O` 会让 `codesign` 生成 `certificate root = H"..."`，
只有纯 CN 才会得到与 SayMint 一致的 `certificate leaf = H"..."`。

生成后立刻离线备份 `.p12` 和 `.passphrase`。**丢失、更换证书或更换 Bundle ID 都会让所有
既有用户重新授权一次。**可用环境变量 `RIMEFLOW_MACOS_SIGNING_NAME`、
`RIMEFLOW_SIGNING_CERT_DAYS`、`RIMEFLOW_SIGNING_KEY_BITS` 调整生成参数。

2026-12-28 已生成项目生产证书：

- CN：`RimeFlow Stable Signing`
- 证书 SHA-1：`F2:2E:2C:9B:37:8D:A2:F6:63:15:B4:C3:31:0A:65:E0:3B:BE:02:F3`
- designated requirement：`certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`

该 leaf 指纹已固定在 `.github/workflows/client-squirrel.yml`；CI 会拒绝其他证书签出的产物。
生产 `.p12`、口令和证书只保存在仓库之外的安全目录，并已写入 GitHub Secrets。

### 导入独立钥匙串

```sh
scripts/signing/import-mac-cert.sh \
  ~/.config/rimeflow/signing/macos/rimeflow-macos-signing.p12 \
  ~/.config/rimeflow/signing/macos/rimeflow-macos-signing.p12.passphrase
```

- 默认使用 `~/Library/Keychains/rimeflow-signing.keychain-db`，不写入 `login.keychain-db`。
- 导入时只授权 `/usr/bin/codesign`（`-T`），并设置
  `apple-tool:,apple:,codesign:` partition list，使 `codesign` 可免交互使用私钥。
- 不调用 `security add-trusted-cert`：自签名证书只要在钥匙串里，`codesign` 就能使用；
  添加信任会触发系统授权框，无人值守 CI 会卡住。
- 重复执行是幂等的：已有身份时只解锁并补齐 partition list，不重复导入、不重置 ACL。
- `--check [钥匙串]` 会运行真实签名探针，确认私钥可用且 requirement 绑定 `certificate leaf`；
  `--cleanup [钥匙串]` 会删除独立钥匙串并从搜索列表移除，不碰登录钥匙串。

### 配置 GitHub Secrets

仓库 `tianwening/rimeflow` 使用：

- `MACOS_CERTIFICATE`：`.p12` 的 Base64 文本；
- `MACOS_CERTIFICATE_PASSWORD`：口令文件内容。

```sh
base64 -i ~/.config/rimeflow/signing/macos/rimeflow-macos-signing.p12 \
  | gh secret set MACOS_CERTIFICATE --repo tianwening/rimeflow
gh secret set MACOS_CERTIFICATE_PASSWORD --repo tianwening/rimeflow \
  < ~/.config/rimeflow/signing/macos/rimeflow-macos-signing.p12.passphrase
```

### Squirrel 构建接入

`clients/macos/Makefile` 在设置 `RIMEFLOW_SIGN_IDENTITY` 时走固定自签名路径：

```sh
make package \
  RIMEFLOW_SIGN_IDENTITY="RimeFlow Stable Signing" \
  RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db"
```

- `package/sign_app_self_signed` 使用
  `codesign --force --deep --timestamp=none --sign ... --entitlements ...` 重新签名
  `Squirrel.app`，随后执行 `codesign --verify --deep --strict`，并校验
  `Authority=RimeFlow Stable Signing`、非 ad-hoc、requirement 含 `certificate leaf`。
- 自签名路径不使用 `--options runtime`、不调用 `productsign` / `notarytool` / `stapler`，
  也不以 `spctl` 作为门禁（未受信任自签名必然被 `spctl` 拒绝）。
- `DEV_ID` 与 `RIMEFLOW_SIGN_IDENTITY` 互斥；上游 Developer ID 路径保持不变。
- 外层 `.pkg` 当前保持未签名；TCC 识别的是安装后的 `Squirrel.app`，其身份由固定证书决定。

`client-squirrel.yml` 的规则：

- `workflow_call`（草稿发布）默认 `require_signing=true`，缺少 Secrets 时直接失败，不静默降级；
- `workflow_dispatch` 默认 `require_signing=false`，有 Secrets 时自动签名，缺少时允许构建
  `rimeflow-squirrel-unsigned`；设为 `true` 则强制失败；
- `workflow_dispatch` / `workflow_call` 支持 `runner` 输入（默认 `macos-latest`）；
  macOS arm64 runner 容量不足时可手动指定 `macos-15-intel`；
- `pull_request` 一律不签名，避免把签名密钥暴露给 PR 工作流；
- 签名构建上传 `rimeflow-squirrel-signed`，并在构建后校验 `Authority`、非 ad-hoc、
  `certificate leaf` 以及固定 leaf 指纹 `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`；
- 作业结束时（包括失败时）删除临时钥匙串、临时 `.p12` 和口令文件。

2026-12-28 的 signed CI run `52251136673`（`runner=macos-15-intel`、`require_signing=true`）
已完整通过，并上传 `rimeflow-squirrel-signed`。

### 验证与边界

```sh
codesign -dv --verbose=4 /path/to/Squirrel.app
codesign -d -r- /path/to/Squirrel.app
codesign --verify --deep --strict /path/to/Squirrel.app
```

- 预期：`Authority=RimeFlow Stable Signing`、`flags=0x0(none)`，requirement 为
  `identifier "..." and certificate leaf = H"..."`。
- `spctl -a -vv` 返回 `rejected` 属于预期；Gatekeeper 仍会警告，且未做 Apple 公证。
- **关键边界**：固定自签名证书保留的是 TCC 权限（辅助功能、麦克风等）。
  当证书未受系统信任时，`securityd` 对 `login.keychain-db` 条目的 ACL 可能回退为按 CDHash
  匹配，应用更新后仍可能弹密码框。RimeFlow 同步密钥的 macOS 存储方案必须单独评估这一点，
  不能把“TCC 权限不丢”理解为“登录钥匙串不弹窗”；彻底解决需要未来采用 Apple Developer ID。

## Windows

在 PowerShell 中生成自签名 Code Signing 证书、`.cer` 和受口令保护的 `.pfx`：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/signing/generate-windows-cert.ps1
```

默认输出到 `%USERPROFILE%\.config\rimeflow\signing\windows\`，默认 Subject 为
`CN=RimeFlow Stable Signing, O=RimeFlow`，有效期 5 年。脚本会打印稳定指纹。

签名示例：

```powershell
signtool sign /fd SHA256 /f rimeflow-windows-signing.pfx /p "<passphrase>" <file>
```

Windows 没有 macOS TCC 的等价机制；固定证书的作用是让 Authenticode 发布者身份和文件签名
跨构建稳定。用户或设备将 `.cer` 导入“受信任的根证书颁发机构”和“受信任的发布者”后，本机
才会显示为受信任发布者；SmartScreen 仍可能对下载包提示。

CI Secrets 约定：

- `WINDOWS_SIGNING_PFX_BASE64`：PFX 的 Base64 文本；
- `WINDOWS_SIGNING_PFX_PASSPHRASE`：PFX 口令。

当前状态：脚本已加入；本机不是 Windows，尚未执行生成或 `signtool` 验证，Weasel 构建签名
尚未接入，需在 Windows 环境或 CI 复验。

## Android

生成长期 Release Keystore：

```sh
scripts/signing/generate-android-keystore.sh
```

默认输出到 `~/.config/rimeflow/signing/android/rimeflow-release.jks`，别名 `rimeflow`，
PKCS12，RSA 4096，有效期 10000 天。脚本拒绝覆盖已有 Keystore。

CI Secrets 约定：

- `ANDROID_KEYSTORE_BASE64`：Keystore 的 Base64 文本；
- `ANDROID_KEYSTORE_PASSPHRASE`：Keystore 口令；
- `ANDROID_KEY_ALIAS`：默认 `rimeflow`；
- `ANDROID_KEY_PASSPHRASE`：Key 口令（PKCS12 默认与 Keystore 口令一致）。

当前状态：脚本已加入；本机没有可用 Java Runtime，未在本地执行验证；Gradle Release 签名
配置与 CI 接入尚未完成，当前 Trime CI 产物为 Debug APK。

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
  `Authority=RimeFlow Stable Signing`、非 ad-hoc、requirement 含 `certificate leaf`；
  若存在内嵌 `Contents/Frameworks/librimeflow_sync_core.dylib`，也会单独校验其固定证书
  签名与 requirement，并支持通过 `RIMEFLOW_MACOS_SIGNING_CERT_SHA1` 固定 leaf 指纹。
- RimeFlow 模式下 `make package` / `make archive` 会按 `RIMEFLOW_ARCHS`（默认
  `arm64 x86_64`）分别构建，签名前由 `package/thin_app` 将 app 内所有 Mach-O 裁剪为
  目标单架构，再生成 `package/RimeFlow-<arch>.pkg` 或
  `package/RimeFlow-<version>-<arch>.pkg`。`RIMEFLOW_BUILD=0` 的上游 Squirrel 仍保持
  `package/Squirrel.pkg` 的 universal 行为。
- `package/RimeFlow-<arch>.pkg`（或 `package/Squirrel.pkg`）目标被声明为 `.PHONY`，
  `make package` 每次都会重新签名并调用 `make_package`，不会再因为旧 `.pkg` 已存在而
  跳过签名步骤。
- `RIMEFLOW_BUILD=1` 时必须提供 `RIMEFLOW_SIGN_IDENTITY`（或上游 `DEV_ID`），否则 Makefile
  直接报错，不静默退回 ad-hoc；仅显式设置 `RIMEFLOW_ALLOW_UNSIGNED=1` 才允许未签名构建。
- 自签名路径不使用 `--options runtime`、不调用 `productsign` / `notarytool` / `stapler`，
  也不以 `spctl` 作为门禁（未受信任自签名必然被 `spctl` 拒绝）。
- `DEV_ID` 与 `RIMEFLOW_SIGN_IDENTITY` 互斥；上游 Developer ID 路径保持不变。
- 外层 `.pkg` 当前保持未签名；TCC 识别的是安装后的 `Squirrel.app`，其身份由固定证书决定。

### 本地打包的非交互解锁（2026-12-29）

`rimeflow-signing.keychain-db` 会在注销、睡眠和空闲超时后锁定。一旦锁定，
`codesign --keychain` 会让 macOS 弹出钥匙串口令框；该弹窗属于挂起的签名请求，
点「取消」不会结束它，本地打包会一直卡住（2026-12-29 实测，见
`docs/desktop-validation-2026-12-29.md`）。

`package/sign_app_self_signed` 现在会在签名前**非交互解锁**钥匙串，口令来源按顺序为：

1. 环境变量 `RIMEFLOW_SIGN_KEYCHAIN_PASSWORD_FILE` 指向的口令文件；
2. `~/.config/rimeflow/signing/macos/keychain.passphrase`；
3. `~/.config/rimeflow/signing/macos/rimeflow-macos-signing.p12.passphrase`
   （导入 `.p12` 时用的同一口令，也是创建该钥匙串时用的口令）。

以上文件都不在仓库内，不要提交。三个来源都不可用时，脚本打印告警并继续，
此时若钥匙串处于锁定状态仍会弹窗，需要手动 `security unlock-keychain` 后重跑。

注意：`security unlock-keychain -p` 会把口令放进进程参数，本机其他进程在极短时间内
可能从进程表看到它；口令文件本身同样按开发密钥对待，不要进仓库或日志。

`client-squirrel.yml` 的规则：

- `workflow_call`（草稿发布）默认 `require_signing=true`，缺少 Secrets 时直接失败，不静默降级；
- `workflow_dispatch` 默认 `require_signing=false`，有 Secrets 时自动签名，缺少时允许构建
  `rimeflow-squirrel-unsigned` 验证包，并在构建步骤显式设置 `RIMEFLOW_ALLOW_UNSIGNED=1`；
  设为 `true` 则强制失败；
- `workflow_dispatch` / `workflow_call` 支持 `runner` 输入（默认 `macos-latest`）；
  macOS arm64 runner 容量不足时可手动指定 `macos-15-intel`；
- `pull_request` 一律不签名，产物仅用于未签名编译检查，避免把签名密钥暴露给 PR 工作流；
- 签名构建上传 `rimeflow-squirrel-signed`，并在构建后校验 `Authority`、非 ad-hoc、
  `certificate leaf` 以及固定 leaf 指纹 `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`；
  存在内嵌同步库时也校验该库。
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

Windows 使用一张长期固定的自签名 Code Signing 证书，签名身份跨构建不变。生成命令：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/signing/generate-windows-cert.ps1
```

默认输出到 `%USERPROFILE%\.config\rimeflow\signing\windows\`，默认 Subject 为
`CN=RimeFlow Stable Signing, O=RimeFlow`，RSA 3072，有效期 20 年。脚本拒绝覆盖既有材料；
未从环境提供口令时会随机生成口令并写入仅当前用户可读的 `.pfx.passphrase`，同时打印稳定指纹。
必须离线备份 `.pfx` 和 `.pfx.passphrase`，丢失、替换或更换 Subject 都会改变发布者身份。

2026-12-28 已在 Windows 主机生成项目生产证书，并配置 GitHub Secrets：

- Subject：`CN=RimeFlow Stable Signing, O=RimeFlow`
- SHA-1：`495491888456310D5F086EE86472320A28D8508E`
- SHA-256：`44333AC37481FD263606B604E4B43403ACC2FC9630794F9D201F051CCD67FE92`
- 有效期至：2046-12-28
- GitHub Secrets：`WINDOWS_SIGNING_PFX_BASE64`、`WINDOWS_SIGNING_PFX_PASSPHRASE`

### 签名 Weasel 产物

`scripts/signing/sign-windows-artifacts.ps1` 负责导入 PFX、签名、校验签名者，并在结束时移除
临时导入到 `Cert:\CurrentUser\My` 的证书。口令不传给 `signtool` 命令行，而是从受保护的
口令文件读入后用于 `Import-PfxCertificate`，再按固定 SHA-1 选择签名证书：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows-weasel.ps1 `
  -WeaselRoot D:\Project\rimeflow\clients\windows `
  -ExpectedThumbprint 495491888456310D5F086EE86472320A28D8508E `
  -PfxPath $HOME\.config\rimeflow\signing\windows\rimeflow-windows-signing.pfx `
  -PassphraseFile $HOME\.config\rimeflow\signing\windows\rimeflow-windows-signing.pfx.passphrase
```

该打包器在 `build.bat arm64` 生成二进制后，先签 `WeaselServer.exe`、`WeaselDeployer.exe`、
`WeaselSetup.exe`、`weasel.dll`、`weaselx64.dll`、`Win32` 下对应可执行文件（存在时也包含
ARM64 DLL），再调用 NSIS 生成安装包，最后签安装包本身。不会重新签第三方 `rime.dll`、
`WinSparkle.dll`、`7z` 或 `curl` 文件。

`client-weasel.yml` 使用同一脚本与固定 SHA-1：`workflow_call` 默认要求签名，手动触发默认在
缺少 Secrets 时构建 `rimeflow-weasel-unsigned`，`pull_request` 始终不签名。构建完成会再次
检查签名者指纹，报告上传为 `rimeflow-weasel-signing-report`，并在结束时逐个清理临时 PFX
与口令文件。工作流已提交并推送，signed CI `52324039182` 已通过（首轮 `52322579586` 的
失败是验证步骤内联 PowerShell 引号转义缺陷，已在 `2a8206f` 修复）；CI 产出的签名安装包
`weasel-0.18.0.1.f5941e0-installer.exe`（13,159,440 bytes，SHA-256
`f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`）已在 Windows 11 实机
完成安装、TSF 输入、卸载与官方恢复复验。

### 已验证结果与信任边界

Windows 没有 macOS TCC 的等价机制；固定证书的作用是让 Authenticode 发布者身份和文件签名
跨构建稳定。2026-12-28 在 Windows 11 实机验证：

- 7 个 Weasel 自有 EXE/DLL 与最终安装包均由固定证书签名，签名者 SHA-1 始终为
  `495491888456310D5F086EE86472320A28D8508E`；重复签名与重新打包后文件哈希会变化，但
  证书指纹不变。
- `Get-AuthenticodeSignature` 识别到正确签名者；状态为 `UnknownError` 仅因为自签名根尚未
  被用户信任。`signtool verify /pa` 同样报告 “root certificate which is not trusted”。
- 对签名文件篡改一个字节后状态变为 `HashMismatch`，证明摘要校验生效。
- PFX 路径签名测试后 `Cert:\CurrentUser\My` 中没有残留证书；签名安装包可被 7z 正常解析。
- 签名安装包 `/S /NORESTART` 安装退出码 0；安装目录、`System32\weasel.dll` 与
  `SysWOW64\weasel.dll` 均与签名的构建产物哈希一致；真实 TSF 输入测试 `nihao` 上屏
  `你好`。卸载后用项目保存的官方 0.18.0 备份恢复，官方二进制哈希与注册状态一致。

自签名安装包默认仍不受 Windows 信任。用户应在核对公钥指纹后，通过系统证书界面将公开的
`.cer` 导入“当前用户 → 受信任的根证书颁发机构”和“受信任的发布者”。PowerShell 在非交互
会话中向根证书库导入会要求 UI 确认，因此脚本不会悄悄修改系统信任库。即使在用户信任证书后，
SmartScreen 对下载包的信誉提示仍可能出现，不能承诺消除全部提示；不得建议关闭 SmartScreen、
UAC 或其他系统安全机制。

当前 Windows 构建仍保留上游 Weasel 的显示名、CLSID 与注册表路径作为 Phase 0 验证产物，
不是可发布的 RimeFlow 正式安装包。SmartScreen 交互提示与独立 RimeFlow TSF 标识仍待验证。

### WinSparkle EdDSA 更新签名

Windows 应用内更新使用独立于 macOS Sparkle 的 Ed25519 密钥对：

```sh
node scripts/signing/generate-winsparkle-key.mjs
gh secret set WINSPARKLE_EDDSA_PRIVATE_KEY --repo tianwening/rimeflow \
  < ~/.config/rimeflow/signing/windows/winsparkle_ed25519_private.key
```

- 私钥默认保存在 `~/.config/rimeflow/signing/windows/winsparkle_ed25519_private.key`
  （权限 `0600`），严禁提交或打印。
- 对应 Base64 公钥固定在 `clients/windows/WeaselServer/RimeFlowUpdate.h` 与
  `.github/workflows/client-weasel.yml`：`CV+nQ1ugrGf8bJ8ABxbFptngaThnZBNXTcufMMtMdE8=`。
- `scripts/signing/sign-winsparkle-update.mjs` 提供 `--print-pubkey`、`--sign` 与
  `--verify`，生成并校验 `windows-appcast.xml`（与 macOS 的 `appcast-<arch>.xml` 分开）。
- `scripts/install-windows.ps1` 提供命令行下载、校验 SHA-256 与 Authenticode 指纹后安装的
  更新通道。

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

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
当前 macOS/Squirrel（含独立 `RimeFlow.app` 构建模式）和 Windows/Weasel 均已完成接入与
本地真实产物验证；Windows signed CI `52324039182` 已通过并完成 CI 产物实机复验，
Android 构建签名接入待完成：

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
  `codesign --force --deep --timestamp=none` 按 `RIMEFLOW_APP_NAME` 重签 `Squirrel.app` 或
  `RimeFlow.app`，随后校验签名、Authority、非 ad-hoc 与 `certificate leaf`；不调用
  Developer ID、notarization、stapler 或 `spctl`。
  若存在内嵌 `Frameworks/librimeflow_sync_core.dylib`，会单独校验该库的固定证书签名与
  `certificate leaf`；设置 `RIMEFLOW_MACOS_SIGNING_CERT_SHA1` 时同时校验固定 leaf 指纹。
  `package/$(APP_NAME).pkg` 目标为 `.PHONY`，`make package` / `make archive` 每次都会重新
  签名并打包，不会因旧 `.pkg` 存在而跳过签名。`RIMEFLOW_BUILD=1` 缺少签名身份时 Makefile
  直接失败；仅显式 `RIMEFLOW_ALLOW_UNSIGNED=1` 才允许未签名验证构建。
- `client-squirrel.yml` 在非 PR 构建中通过 `MACOS_CERTIFICATE` /
  `MACOS_CERTIFICATE_PASSWORD` 注入证书，构建后再次校验，结束时清理临时钥匙串与密钥文件；
  `workflow_call` 强制要求签名，缺少 Secrets 直接失败。`pull_request` 与缺少 Secrets 且
  未要求签名的 `workflow_dispatch` 只生成显式 `RIMEFLOW_ALLOW_UNSIGNED=1` 的未签名验证包，
  不是发布产物。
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
- 另在本机 Xcode 27.3 上用同一生产证书完成完整 universal `./action-build.sh archive`：
  `Squirrel-1.1.2.pkg`（默认兼容模式）为 56,359,439 bytes，SHA-256
  `b354bf985021e0f53ce18d84695e778072bf74cb6ff57f9973929539970d6c2f`；解包后 `Squirrel.app`
  的签名、Authority、非 ad-hoc、固定 leaf 和 designated requirement 均通过，arm64 上可启动
  并加载 librime。外层 PKG 仍无签名，x86_64 运行态因本机无 Rosetta 未测。
- 独立标识模式 `RIMEFLOW_BUILD=1` 使用同一证书完成 `RimeFlow.app` universal 构建：
  `RimeFlow-1.1.2.pkg` 为 56,359,521 bytes，SHA-256
  `9e7c49c898d536ed03271e287496d2f9781c528435abe2c34cd52730da8730d3`；CDHash
  `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`，DR 稳定为
  `identifier "io.github.tianwening.rimeflow.inputmethod" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`。
  `codesign --verify --deep --strict` 通过，`spctl` 仍以未信任证书拒绝（预期）。
- 2026-12-29 接入同步模块后完成固定签名完整回归：`xcodebuild clean` 后执行
  `RIMEFLOW_BUILD=1 ARCHS="arm64 x86_64" make package` 与 `make archive`（生产证书
  `RimeFlow Stable Signing` + 固定 leaf `f22e2c9b...`）通过。最终 `RimeFlow-1.1.2.pkg`
  为 55,849,618 bytes，SHA-256
  `96f8a05ea3bc880b093cf2bfbeea1fe5887bb6cc6b5d5a694a45fff77a1016a4`，`.sha256` 校验
  通过；`RimeFlow.app`（CDHash `679131e569bdb75d8ca9b2211d7f23e8e1604df1`）和内嵌
  universal `librimeflow_sync_core.dylib`（CDHash
  `626ff84f9d60da95f850d61f12610073aeb826c7`）均为 `flags=0x0(none)`、
  `Authority=RimeFlow Stable Signing`、DR 绑定 `certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`；
  `verify-macos-app.sh`、`codesign --verify --deep --strict` 与 `RimeFlow --help` 冒烟均通过。
  本轮定位并修复了旧 `package/RimeFlow.pkg` 存在时 `make package` 跳过签名 recipe、留下
  ad-hoc 应用的缺陷（改为 phony 包目标并增加签名守卫）；本地未设置
  `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE`，因此 `make_archive` 按设计跳过本地 Appcast 生成，
  Appcast 签名仍由带 Secret 的 CI 验证。
- **关键边界**：固定自签名可保留 TCC 权限（辅助功能、麦克风等），但从 ad-hoc 升级到固定证书
  版本时用户需重新授权一次；且 `login.keychain-db` ACL 对不受信任证书可能回退到 CDHash
  匹配，更新后仍可能弹密码框。同步密钥存储需在 Phase 1 单独验证，不能承诺所有钥匙串项
  自动继承。

### 2.2 Windows 自签名

- 脚本使用 `New-SelfSignedCertificate -Type CodeSigningCert` 生成 RSA 3072 自签名证书
  （默认 Subject：`CN=RimeFlow Stable Signing, O=RimeFlow`），导出 `.cer` 与受口令保护的
  `.pfx`；默认有效期 20 年，拒绝覆盖已有文件，并在未提供外部口令时生成仅当前用户可读的
  `.pfx.passphrase`。
- 2026-12-28 已在 Windows 实机生成生产证书：Subject=`CN=RimeFlow Stable Signing, O=RimeFlow`，
  SHA-1=`495491888456310D5F086EE86472320A28D8508E`，SHA-256=
  `44333AC37481FD263606B604E4B43403ACC2FC9630794F9D201F051CCD67FE92`，有效期至
  2046-12-28；已写入 GitHub Secrets `WINDOWS_SIGNING_PFX_BASE64` /
  `WINDOWS_SIGNING_PFX_PASSPHRASE`。
- `scripts/signing/sign-windows-artifacts.ps1` 从 PFX 与口令文件导入临时证书到
  `Cert:\CurrentUser\My`，按固定 SHA-1 调用 `signtool sign /fd SHA256`，校验
  `Get-AuthenticodeSignature` 的签名者和状态，最后自动移除临时导入的证书；不要把口令写入
  命令行或日志。
- `scripts/package-windows-weasel.ps1` 先签 Weasel 自有的 7 个 EXE/DLL，再调用 NSIS 打包并签
  安装包；`RIMEFLOW_BUILD=1` 且存在 `rimeflow_sync_core.dll` 时该 DLL 也纳入签名（共 8 个）。
  第三方 `rime.dll`、`WinSparkle.dll`、`7z`、`curl` 不被重签。
- 本地实测：重复签名与重新打包后安装包哈希随之变化，但所有项目产物的签名者 SHA-1 始终为
  `495491888456310D5F086EE86472320A28D8508E`；篡改签名文件后变为 `HashMismatch`；
  PFX 路径签名后证书存储中无残留证书。
- `client-weasel.yml` 已加入 Secret 检测、临时 PFX 导入、固定 SHA-1 校验、signed/unsigned
  artifact 命名和清理；`workflow_call` 默认要求签名，手动触发默认允许 unsigned 开发包，
  PR 不签名。已提交并推送；signed CI `52324039182` 通过（5m30s，首轮 `52322579586`
  因内联 PowerShell 字符串引号转义缺陷失败，`2a8206f` 修复），产物
  `weasel-0.18.0.1.f5941e0-installer.exe`（13,159,440 bytes，SHA-256
  `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`）已在 Windows 11
  实机完成安装、TSF 输入、卸载与官方 0.18.0 恢复复验。
- 用户或设备需将公开 `.cer` 通过系统界面导入“受信任的根证书颁发机构”和“受信任的发布者”
  后才会在本机显示为受信任发布者；PowerShell 在非交互会话中导入根证书需要 UI，签名脚本不会
  自动修改信任库。即使信任证书，SmartScreen 仍可能对下载包提示。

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

- 使用完整 Xcode 构建；默认 `RIMEFLOW_BUILD=0` 生成 `Squirrel.app`，
  `RIMEFLOW_BUILD=1` 生成独立标识的 `RimeFlow.app`。
- `make package` / `make archive` 在打包前强制重签应用，旧 `.pkg` 存在也不会跳过；
  `RIMEFLOW_BUILD=1` 缺少 `RIMEFLOW_SIGN_IDENTITY`/`DEV_ID` 时直接失败，不会静默产出
  ad-hoc 包；只有显式 `RIMEFLOW_ALLOW_UNSIGNED=1` 才允许未签名验证构建。
  Xcode 直接生成的中间 release app 在重签前仍可能是 ad-hoc，因此交付/安装必须使用
  `make package` 或 `make archive` 的最终产物。
- `RIMEFLOW_BUILD=0` 的上游兼容构建在未配置签名时保持上游行为，不执行 Developer ID
  签名、公证和 stapling；该产物同样不是 RimeFlow 发布包。
- 设置 `RIMEFLOW_SIGN_IDENTITY`（以及可选的 `RIMEFLOW_SIGN_KEYCHAIN`）时走稳定自签名路径，
  由 `package/sign_app_self_signed` 重签应用；`DEV_ID` 与该变量互斥，上游 Developer ID
  路径保持不变。
- 2026-12-28 `client-squirrel.yml` 以 `rimeflow_build=true`、`require_signing=true`、
  `runner=macos-15-intel` 通过 run `52329148171`，产出固定签名的 `RimeFlow-1.1.2.pkg`
  （54,795,514 bytes，SHA-256 `0d8fb1afc505f07b8e23cee1ec82f9942bdb059a99460445d0649e8e5c20ac3b`），
  内含 `RimeFlow.app` 的 Bundle ID/连接名/DR 与固定 leaf 指纹均核验通过。
- 外层 `.pkg` 当前保持未签名；自签名包不能公证，Gatekeeper 仍会提示。重新编译后的官方
  程序不能依赖原官方签名。
- 官方工程 entitlement 当前包含网络客户端、禁用 library validation 和关闭 App Sandbox；
  RimeFlow 集成时需重新审查最小权限，不要直接扩大 entitlement。
- 目标部署版本为 macOS 13.0，Makefile 已默认传入该值，使 Squirrel 与 Sparkle 构建工具
  在 Xcode 27 下使用受支持的部署目标；CI 与本地均验证 arm64/x86_64 通用产物，实际 Intel
  运行态仍需人工测试；Apple Silicon 已安装品牌图标签名包，并在内建屏 TextEdit 中完成
  RimeFlow 与官方 Squirrel 的 `nihao`→`你好`。安装收尾首次使用需手动注册输入源并拉起
  应用；干净注销/重新登录后输入源仍启用、系统设置可见，首次真实按键时系统按需拉起并
  输入通过。全新安装后的首次自动注册仍待验证。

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
- 2026-12-28 当时已通过独立 `RimeFlow-1.1.2.pkg` 将 `RimeFlow.app` 安装到
  `/Library/Input Methods/RimeFlow.app`，系统回执包 ID 为
  `io.github.tianwening.rimeflow.inputmethod`；安装后应用 CDHash 为
  `c2bb165a28ba9ce86b7677ec2d18885ba247e4e3`，固定 leaf DR 和严格 codesign 校验均通过，
  官方 `/Library/Input Methods/Squirrel.app` 仍保留。当时 TIS 列表尚未出现 RimeFlow，
  原因是 SIP 不允许从脚本强制重启输入源服务，输入源启用与真实输入当时记录为待验证；
  该状态已在后续修复与复测中解除，见下条。
- **2026-12-29 修复与复测通过**：原 Bundle ID `io.github.tianwening.rimeflow.inputmethod`
  缺少 `.inputmethod.` 中间段，已被修正为 `io.github.tianwening.inputmethod.RimeFlow`
  （`RimeFlow-1.1.2.pkg` 56,359,614 bytes，SHA-256
  `214175ff3392dbc6b2b9cfa665858a88b7d70924cbd7062f9e0226e6572e5f6d`，应用 CDHash
  `83bfbfcebd37b3c948effaa3edf3444e598acbe5`）；以 `root` 调用 `TISRegisterInputSource`
  刷新系统级缓存后，在保持 `flags=0x0(none)` 固定自签名、未公证的前提下，已在 MacBook
  内建屏 TextEdit 中与官方 `Squirrel.app` 共存通过 `nihao` → `你好` 实测。
- 2026-12-29 随后完成干净注销/重登：未手动注册或启动 RimeFlow，TIS 与系统设置仍列出
  `RimeFlow.Hans`/「流韵输入法（简体）」，与官方鼠须管、ABC 共存；切到 RimeFlow 后
  首次真实按键时系统按需拉起进程，`nihao` →「你好」提交严格正确；官方 Squirrel 同轮
  输入同样通过。`~/Library/RimeFlow` 的 YAML/`sync/` 数据哈希未变，仅用户词库
  LevelDB 正常落盘轮转。安装收尾后首次使用仍需一次注册/拉起，不能视为全新安装已全自动。
- 2026-12-29 安装/卸载硬化：`PackageInfo` 移除 `postinstall-action="logout"`；
  `postinstall` 改为重试注册/启用、升级时不抢占当前输入法、全新安装才选中，并在失败时
  返回非零；`InputSource.swift`/`Main.swift` 每次刷新 TIS 查询并以退出码返回注册/启用/
  选择结果。新增 `scripts/uninstall-macos.sh`（`--dry-run`/`--yes`）：禁用输入源、退出
  RimeFlow、将 app 移入当前用户 Trash 并改为用户所有、`lsregister -u`、
  `pkgutil --forget` 新旧包 ID，保留官方 Squirrel 与 `~/Library/RimeFlow`。用固定证书
  重建 `RimeFlow-1.1.2.pkg`（54,726,410 bytes，SHA-256
  `4b883e1fb91917621f6f7940b52a9d4551af8595911590423999f991150b7b0f`，CDHash
  `c123f74b7341a301fc726d84197f87503fdc079a`），展开检查 `PackageInfo`、baked
  `app_name="RimeFlow"`、`verify-macos-app.sh` 与严格 codesign 均通过；两个脚本 dry-run
  均通过。真实卸载/重装/输入回归待用户回到 Mac 内建屏完成管理员授权后执行（本轮授权
  因用户临时离开取消，现场未改动）。

### 3.3 共存标识

默认上游兼容构建（`RIMEFLOW_BUILD=0`）保持 Squirrel 的原值：

- Bundle ID：`im.rime.inputmethod.Squirrel`
- 输入源：`im.rime.inputmethod.Squirrel.Hans` / `.Hant`
- IMK 连接名：`Squirrel_Connection`
- 安装路径名：`Squirrel.app`
- 用户目录：`~/Library/Rime`

`RIMEFLOW_BUILD=1` 已提供独立 RimeFlow 标识，默认上游构建不受影响：

- 应用/安装路径：`RimeFlow.app`（`/Library/Input Methods/RimeFlow.app`）
- Bundle ID：`io.github.tianwening.inputmethod.RimeFlow`
- 输入源：`io.github.tianwening.inputmethod.RimeFlow.Hans` / `.Hant`
- IMK 连接名：`RimeFlow_Connection`
- 用户目录：`~/Library/RimeFlow`
- 日志目录：临时目录下 `rimeflow`
- Rime traits：`RimeFlow` / `行云笺` / `rime.rimeflow`
- 更新：不携带上游 Sparkle Feed/公钥；使用自有 `SUFeedURL`
  （`https://github.com/tianwening/rimeflow/releases/latest/download/appcast-<arch>.xml`）
  及 RimeFlow 专用 EdDSA 公钥，启用应用内更新和 `SUEnableInstallerLauncherService`；
  2026-12-30 起按 `arm64` / `x86_64` 分别提供纯单架构 PKG 与对应 appcast
- 本地化：`RimeFlow`、`行云笺`、`行雲箋`，输入源菜单显示「行云笺」/「行雲箋」
- 图标：应用使用 `resources/RimeFlow.icns`，输入菜单使用 22×16 pt 透明模板
  `rimeflow.pdf`；二者均由 `scripts/build-brand-icons.mjs macos` 从同一字形定义导出，
  `RimeFlow.icon` 保留为 Icon Composer 源文件。默认上游构建仍使用
  `Rime.icon`/`Rime.icns` 与 `rime.pdf`
- PKG 安装脚本：打包时写入 `app_name="RimeFlow"`，不会回退到或终止 `Squirrel.app`
- 图标缓存刷新：PKG 安装后会重启 `TextInputMenuAgent` 与 `CursorUIViewService`，
  避免状态栏或光标旁输入源切换徽标继续使用旧图标内存缓存

上游 README/LICENSE 等归属资源继续保留，同时保留许可证和归属信息。系统目录安装已完成，
TIS 启用、系统设置可见与干净注销重登保持均已验证；全新安装后的首次自动注册仍待验证。
从 `~/Library/Rime` 到 `~/Library/RimeFlow` 的可选配置迁移工具尚未实现。

### 3.4 更新渠道

- **应用内更新（Sparkle）**：`RimeFlow.app` 内置 `Sparkle.framework`，读取 Release 资产
  `appcast-arm64.xml` 或 `appcast-x86_64.xml`，并用 `Info.plist` 中的 `SUPublicEDKey`
  验证 `sparkle:edSignature`。两个架构的包各自使用同名 `SUFeedURL`，不会在同一个
  appcast 中混放不同 CPU 架构的包。
  `clients/macos/package/make_archive` 在 `RIMEFLOW_BUILD=1` 且提供
  `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE` 时按架构生成带签名的 `appcast-<arch>.xml` 与
  `.pkg.sha256`，并在落盘前用 `sign_update --verify` 自检；
  CI 从 Secret `SPARKLE_EDDSA_PRIVATE_KEY` 读取私钥并在步骤结束删除临时文件。
- **正式发布门禁**：`release-draft.yml` 只创建草稿，并校验 `vX.Y.Z` 标签与 macOS
  `CURRENT_PROJECT_VERSION` 一致。`publish-release.yml` 为手动工作流，要求输入确认词
  `PUBLISH`；它下载草稿资产，使用 `scripts/signing/verify-sparkle-appcast.mjs` 以证书内
  公钥验证两个架构的 Appcast 与 `.pkg.sha256`，校验 Windows appcast 与安装包哈希后，
  才会以 `latest` 正式发布。草稿或预发布不会写入 `releases/latest/download/`。
- **命令行安装/更新**：`scripts/install-macos.sh` 支持最新稳定 Release、`--tag` 与本地
  `--pkg`（含 `--dry-run`），并自动按 `arm64`/`x86_64` 选择 Release 资产或接受
  `--arch`。脚本校验 `.pkg.sha256` 后执行 `sudo installer -pkg ... -target /`，随后校验
  已安装应用的 Bundle ID、固定证书 DR、`codesign --verify --deep --strict` 与目标架构，
  不触碰 `~/Library/RimeFlow`。
- **验证边界**：2026-12-29 已在本地生成 EdDSA 密钥对并写入 GitHub Secret；`RimeFlow.app`
  内嵌公钥与私钥推导公钥一致。2026-12-30 已将 macOS 版本提升到 `1.2.0`，本地生成
  `RimeFlow-1.2.0-arm64.pkg`（68,826,637 bytes，SHA-256
  `fb4527fd7ebbbaf7d02c77cdc1f9f4a080287961258c5ff502b13be1b758c175`）和
  `RimeFlow-1.2.0-x86_64.pkg`（69,141,884 bytes，SHA-256
  `5ea15687182ac289afff65a3a45046b1fed44fd3c33859ca599dc7362776f1fd`），并通过
  `verify-macos-app.sh`、严格 `codesign`、`verify-sparkle-appcast.mjs` 公钥验签、
  `install-macos.sh --pkg ... --dry-run` 及 Appcast 篡改负例。全局 `releases/latest`
  下载安装和 Sparkle 跨版本应用内升级仍需在提交、打标签并执行正式发布工作流后实测。
  当前机器系统目录仍是 `1.1.2`，`1.2.0` 未安装。已有 universal 安装包读取旧
  `appcast.xml`，切换到分架构包时需要手动重装一次。
- **云端构建记录**：`client-squirrel.yml` run `52445097912`（`macos-15-intel`，
  `rimeflow_build=true`、`require_signing=true`）全部通过；CI 制品
  `RimeFlow-1.1.2.pkg` 54,795,609 bytes、SHA-256
  `70d7e1389fbd12939a953496892538944f9e8f86c728f680d3b08dc94ffca4d5`，Appcast 签名
  再次验证通过。标签 `v1.1.2` 的 `release-draft.yml` run `52446917478` 三端构建成功并生成
  `RimeFlow v1.1.2 developer draft`（草稿/预发布），含 macOS、Windows、Android 资产；
  尚未发布为正式 Release，未进行公网更新实测。

## 4. Windows

### 4.1 未商业签名验证

- Phase 0 允许生成未商业签名的 NSIS 安装包。
- 2026-12-28 已在 Windows 11 实机基于固定 librime `1.19.0` 完成本地构建，并用项目固定
  自签名证书签署 7 个 Weasel 自有 EXE/DLL 与 NSIS 安装包。
- 签名安装包 `/S /NORESTART` 安装退出码 0；安装目录、`System32\weasel.dll`、
  `SysWOW64\weasel.dll` 的哈希与签名构建产物一致且签名者正确。真实 TSF 输入测试中，
  `nihao` 上屏为 `你好`（见 [testing.md](testing.md)）。
- 卸载测试后已从官方 0.18.0 备份恢复并核对 `WeaselServer.exe`/`WeaselDeployer.exe`/
  `rime.dll`/系统 TSF DLL 哈希、注册表、语言配置和 `WeaselServer` 会话 1 运行状态。
- signed CI `52324039182` 的签名安装包亦已在 Windows 11 实机完成同样一轮安装、签名校验、
  TSF 真实输入（`nihao`→`你好`）、卸载与官方 0.18.0 恢复；恢复后选中 Weasel TIP 的
  TSF 冒烟同样通过，语言列表恢复为原始两项（微软拼音 + Weasel）。
- 品牌图标签名包 CI `52464474667` 已覆盖安装到 Windows 11，并在交互会话 1 中通过
  `nihao`→`你好` 的真实 TSF 输入与内置新图标资源核验；用户自定义 Rime 配置哈希不变，
  现有词库保留。任务栏/托盘可见截图仍受 `display_tray_icon=false` 与任务栏隐藏状态阻塞。
- 上游卸载残留已确认、未修改源码：卸载后安装目录仍留下 `data` 目录；`WeaselTSF/Register.cpp`
  中 TIP 注册表前缀拼写为 `Software\Microsft\CTF\TIP\`，导致卸载时未能清理
  `HKLM\SOFTWARE\Microsoft\CTF\TIP\{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}`（CLSID
  `InprocServer32` 已删除）。
- 仍需在交互桌面核验带 Mark-of-the-Web 的新包 SmartScreen 提示、安装后重启的 TSF
  持久化、独立 RimeFlow CLSID/Profile GUID 共存安装；本地文件经 SSH 复制，不带
  Mark-of-the-Web，不能替代 SmartScreen UI 测试。
- 不购买证书，不用其他项目的证书签名或伪装发布者。
- 稳定自签名接入后，安装包应统一使用项目证书签名，并记录证书指纹与产物哈希；自签名仍
  不保证消除 SmartScreen 首次提示。
- 发布流程记录签名状态和校验和；未签名包必须标为开发验证。

### 4.2 Windows 更新渠道（WinSparkle + 命令行）

- **独立更新密钥**：Windows 不复用上游 Rime 的更新源或密钥，也不复用 macOS Sparkle 的
  Ed25519 私钥，而是单独生成 Windows WinSparkle Ed25519 密钥对：
  - 私钥：`~/.config/rimeflow/signing/windows/winsparkle_ed25519_private.key`（权限 `0600`，
    不入库），并写入 GitHub Secret `WINSPARKLE_EDDSA_PRIVATE_KEY`；
  - 公钥（Base64，32 字节）：`CV+nQ1ugrGf8bJ8ABxbFptngaThnZBNXTcufMMtMdE8=`，固定在
    `clients/windows/WeaselServer/RimeFlowUpdate.h` 与 `.github/workflows/client-weasel.yml`。
- **应用内更新（WinSparkle 0.9.2）**：
  - `clients/windows/include/winsparkle.h` 与 `winsparkle-version.h` 已同步至 `v0.9.2`（与 CI
    实际编译的 WinSparkle 版本一致），支持 `win_sparkle_set_eddsa_public_key`。
  - 通过 `WeaselServer/Directory.Build.props` 在 `RIMEFLOW_BUILD=1` 时启用 `RIMEFLOW_BUILD`
    宏；`WeaselTSF`、`WeaselDeployer` 与 `WeaselSetup` 同步将该宏传给资源编译，默认上游
    构建保持原行为，便于继续合并 `rime/weasel` 更新。
  - `RIMEFLOW_BUILD=1` 时各模块资源与 NSIS 安装器改用 `resource/rimeflow/*.ico`，
    默认上游构建继续使用原 `resource/*.ico` 与 `WeaselSetup.ico`。
  - `RimeFlowUpdate.h` 在启动和 `/update` 手动检查前都会统一设置注册表路径、语言、4 段数字
    `FILE_VERSION`、自有 HTTPS 更新源
    `https://github.com/tianwening/rimeflow/releases/latest/download/windows-appcast.xml`（与
    macOS 的 `appcast-<arch>.xml` 分开命名）以及 EdDSA 公钥；若公钥设置失败则不发起检查。
- **签名脚本与打包**：
  - `scripts/signing/generate-winsparkle-key.mjs` 生成独立密钥对（拒绝覆盖已有私钥）。
  - `scripts/signing/sign-winsparkle-update.mjs` 基于 Node.js 原生 `crypto` 生成并校验
    `windows-appcast.xml`（`sparkle:os="windows"`、`sparkle:edSignature`、`length`）和
    `.exe.sha256`；本地已与 macOS Sparkle `sign_update --verify` 完成交叉校验通过。
  - `scripts/package-windows-weasel.ps1` 始终生成 `.exe.sha256`；传入 `-WinSparkleKeyFile`
    时校验派生公钥与固定公钥一致，并输出带签名的 `windows-appcast.xml`。
- **命令行安装/更新**：`scripts/install-windows.ps1` 支持最新稳定 Release、`-Tag`、本地
  `-Installer`、`-DryRun` 与 `-Silent`；校验 `.sha256` 和固定 Authenticode 证书 SHA-1 后
  再启动安装包，不触碰 `%APPDATA%\Rime`。2026-12-29 改为
  `ProcessStartInfo` 精确参数、300 秒超时，并要求管理员终端。
- **卸载脚本与卸载器签名**：新增 `scripts/uninstall-windows.ps1`（`-DryRun`/`-Yes`），
  从卸载注册表定位卸载器，以 `/S /NORESTART` 运行并等待安装目录与卸载项消失；保留用户
  数据与 `HKCU\Software\Rime\Weasel`。`install.nsi` 在升级备份排除 `data\preview`、
  `data\opencc`，卸载只清理 `HKLM\Software\Rime\Weasel` 与空 `Software\Rime`，无残留时
  不强设重启标记；`package-windows-weasel.ps1` 通过 NSIS `!uninstfinalize` 调用
  `scripts/signing/sign-windows-uninstaller.ps1` 在编译期给卸载器签名。新包
  `weasel-0.18.0.4.a0e70af-installer.exe`（12,541,480 bytes，SHA-256
  `aefbb91d23fb029b1d97caccc8d0ed0fd3d4f69fbae5abde971cbaa014e93bf6`）已完成升级→
  卸载→重装生命周期回归（`passed=true`），安装后的 `uninstall.exe` 为
  `CN=RimeFlow Stable Signing, O=RimeFlow` 签名；交互会话真实输入 `nihao`→「你好」
  通过。重启后的 TSF 持久化/待重命名清理、带 MOTW 的 SmartScreen 交互点击、独立
  RimeFlow CLSID 共存仍未验证。
- **云端构建记录**：`client-weasel.yml` run `52450979338`（`rimeflow_build=true`、
  `require_signing=true`，首轮拉取 `setup-msvc-dev` 超时，重试后 6m17s 全绿通过）产出
  `weasel-0.18.0.3.4e2e8dc-installer.exe`（`file_version=0.18.0.3`，13,161,432 bytes，
  SHA-256 `fc334584aab3b0ce8528565c7ec9efc856eafa27c19b7f49a2b1a9f2bd30099f`）、
  `.exe.sha256` 与 `windows-appcast.xml`。CI 已实测确认 x64 与 Win32 两个
  `WeaselServer.exe` 均内嵌 RimeFlow HTTPS 更新源与固定 EdDSA 公钥，`.exe.sha256` 匹配，
  `windows-appcast.xml` EdDSA 签名校验与 Authenticode 指纹校验均通过。
  注意：现有 `v1.1.2` 草稿 Release 仍包含本轮改造前的旧 Windows 安装包，需下次打标签触发
  `release-draft.yml` 才会带入新的 `windows-appcast.xml` 与 `.exe.sha256`；Windows 实机
  WinSparkle 应用内跨版本升级与 `scripts/install-windows.ps1` 公网下载安装尚未实测。

### 4.3 当前 TSF 标识与共存风险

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
| 产品名 | Weasel / Squirrel / Trime | RimeFlow / 行云笺 |
| Windows CLSID / GUID | 上游固定值 | 生成独立 GUID，禁止重用 |
| macOS Bundle/Input Source ID | `im.rime.inputmethod.Squirrel*` | 已提供 `RIMEFLOW_BUILD=1` 独立标识构建并完成系统目录安装、输入源启用、系统设置显示与干净注销重登保持；全新安装首次自动注册与正式默认切换待验证 |
| Android applicationId | `com.osfans.trime`（debug 加 `.debug`） | 独立 RimeFlow applicationId |
| 用户数据/日志目录 | 各上游路径 | macOS RimeFlow 模式使用 `~/Library/RimeFlow` 与临时 `rimeflow`；迁移工具待实现 |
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
   Secrets 并校验 `certificate leaf`；Windows 草稿发布要求配置
   `WINDOWS_SIGNING_PFX_BASE64` / `WINDOWS_SIGNING_PFX_PASSPHRASE`，并校验固定证书 SHA-1
   `495491888456310D5F086EE86472320A28D8508E`。当前仍是开发验证包，不跳过人工复验。
   禁止用 ad-hoc 身份作为正式发布签名。
7. 生成 SBOM/第三方许可证清单和发布说明。
8. 版本标签触发 `.github/workflows/release-draft.yml`，只创建草稿预发布。
9. 至少一名维护者人工下载草稿产物复验后，才手动公开。

当前禁止：

- 未经测试自动公开新版本；
- 用官方账号或证书签署 RimeFlow 包；
- 泄露、复用或伪造签名密钥；
- 将未签名验证包描述为可安全分发的正式版本。

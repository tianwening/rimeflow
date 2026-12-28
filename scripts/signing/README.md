# RimeFlow 稳定自签名工具

本目录用于生成 RimeFlow 自己的**长期稳定自签名身份**，替代每次打包都会变化的
ad-hoc 签名。证书、私钥、PFX、Keystore 和口令都属于敏感材料，严禁提交到 Git。

三种签名身份的边界：

- Ad-hoc（macOS `codesign --sign -`）：无证书、无稳定发布者身份，仅适合本地冒烟。
- 自签名：证书指纹和 Authority 跨构建稳定，但系统默认不信任，用户需手动信任；
  不能公证，也不能消除 SmartScreen 首次提示。
- 商业证书：可公证/积累系统信誉，面向公众发布时再考虑，不是 Phase 0 的前置条件。

## macOS

生成自签名 Code Signing 证书和加密 PKCS#12：

```sh
scripts/signing/generate-macos-cert.sh
```

默认输出到 `~/.config/rimeflow/signing/macos/`，默认身份名为
`RimeFlow Development Signing`，有效期 10 年，可用环境变量
`RIMEFLOW_SIGNING_CERT_DAYS`、`RIMEFLOW_MACOS_SIGNING_NAME` 调整。

本机使用：

1. 将 `rimeflow-macos-signing.p12` 导入登录钥匙串，并允许 `/usr/bin/codesign` 访问其私钥。
2. 使用固定身份名签名：

```sh
codesign --force --sign "RimeFlow Development Signing" --entitlements <entitlements> <app-or-file>
```

3. 用 `codesign -dv --verbose=4 <app-or-file>` 确认 `Authority=RimeFlow Development Signing`。

CI 建议 Secrets：

- `MACOS_SIGNING_P12_BASE64`：PKCS#12 的 Base64 文本；
- `MACOS_SIGNING_P12_PASSPHRASE`：PKCS#12 口令。

工作流应创建临时 Keychain，导入 PFX/P12 并设置 partition list 后调用 `codesign`，
结束时销毁临时 Keychain。自签名包无法公证，Gatekeeper 仍会提示，需要用户明确允许。

当前状态：生成、临时 Keychain 导入、`codesign` 签名已在 macOS 本机实测通过；
`spctl` 对未受系统信任的自签名证书返回拒绝，符合预期。Squirrel 构建脚本尚未接入该身份。

## Windows

在 PowerShell 中生成自签名 Code Signing 证书、`.cer` 和受口令保护的 `.pfx`：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/signing/generate-windows-cert.ps1
```

默认输出到 `%USERPROFILE%\.config\rimeflow\signing\windows\`，默认 Subject 为
`CN=RimeFlow Development Signing, O=RimeFlow`，有效期 5 年。脚本会打印稳定指纹。

签名示例：

```powershell
signtool sign /fd SHA256 /f rimeflow-windows-signing.pfx /p "<passphrase>" <file>
```

如需本机/设备内受信任发布者，将 `rimeflow-windows-signing.cer` 导入
“受信任的根证书颁发机构”和“受信任的发布者”。即使如此，SmartScreen 仍可能对下载包提示。

CI 建议 Secrets：

- `WINDOWS_SIGNING_PFX_BASE64`：PFX 的 Base64 文本；
- `WINDOWS_SIGNING_PFX_PASSPHRASE`：PFX 口令。

当前状态：脚本已加入，但因当前开发机不是 Windows，尚未执行生成或 `signtool` 验证；
需在 Windows 人工或 CI 中复验后再标记通过。

## Android

生成长期 Release Keystore：

```sh
scripts/signing/generate-android-keystore.sh
```

默认输出到 `~/.config/rimeflow/signing/android/rimeflow-release.jks`，别名 `rimeflow`，
PKCS12，RSA 4096，有效期 10000 天。脚本拒绝覆盖已有 Keystore。

CI 建议 Secrets：

- `ANDROID_KEYSTORE_BASE64`：Keystore 的 Base64 文本；
- `ANDROID_KEYSTORE_PASSPHRASE`：Keystore 口令；
- `ANDROID_KEY_ALIAS`：默认 `rimeflow`；
- `ANDROID_KEY_PASSPHRASE`：Key 口令（PKCS12 默认与 Keystore 口令一致）。

当前状态：脚本已加入，但本机没有可用 Java Runtime，未在本地执行验证；
需在带 JDK 的环境或 Android CI 中复验。Gradle Release 签名配置尚未接入。

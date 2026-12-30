# RimeFlow 安装与卸载

本文说明 RimeFlow 开发验证包在 macOS 与 Windows 上的安装、升级、卸载方式及数据保留边界。
正式 Release 流程发布前，这些包仍属于 Phase 0/1 开发验证产物。

## 通用原则

- 安装与卸载都需要本机管理员授权；脚本不会保存、打印或记录管理员登录密码。
- 安装脚本先校验 SHA-256，再校验固定签名身份；自签证书在系统信任前会触发 Gatekeeper
  或 SmartScreen 提示，这是系统安全机制，不应通过关闭安全设置绕过。
- 安装与卸载都不修改用户 Rime 配置与词库：
  - macOS：保留 `~/Library/RimeFlow`、`~/Library/Rime` 和官方
    `/Library/Input Methods/Squirrel.app`。
  - Windows：保留 `RimeUserDir` 指向的用户目录（默认
    `C:\Users\<用户>\Documents\Rime`），并保留 `HKCU\Software\Rime\Weasel` 中的用户设置。
- 卸载不是“彻底清除用户数据”。本轮不提供删除用户配置或词库的选项。

## macOS

### 安装或升级

```sh
sh scripts/install-macos.sh
sh scripts/install-macos.sh --tag v1.1.2
sh scripts/install-macos.sh --tag v1.1.2 --arch arm64
sh scripts/install-macos.sh --pkg path/to/RimeFlow-1.1.2-arm64.pkg
sh scripts/install-macos.sh --pkg path/to/RimeFlow-1.1.2-x86_64.pkg --dry-run
```

- 不带参数时从 `tianwening/rimeflow` 最新稳定 Release 下载与本机原生架构匹配的
  `RimeFlow-<版本>-arm64.pkg` 或 `RimeFlow-<版本>-x86_64.pkg` 及其 `.sha256`；自动检测
  会识别 Apple Silicon 上的 Rosetta 终端，也可用 `--arch` 显式指定。
- `--tag` 指定版本；`--pkg` 使用本地包（若同目录有 `.sha256` 则校验）。
- 校验 SHA-256 后由 `installer` 安装到 `/Library/Input Methods/RimeFlow.app`；安装后
  复核 `CFBundleIdentifier`、`codesign --verify --deep --strict`、固定证书 leaf 的
  designated requirement 与安装后的实际目标架构。安装包的 `postinstall` 也会在架构不匹配
  时明确失败。
- `PackageInfo` 已移除 `postinstall-action="logout"`，安装不会强制注销。
- `postinstall` 先退出正在运行的 RimeFlow，再重试注册和启用输入源；完整升级
  （原先已启用）不会抢占当前输入法，全新安装（原先未启用）才会选中 RimeFlow。
- 输入源注册/启用失败会让安装失败退出，而不是静默成功。

### 卸载

```sh
sh scripts/uninstall-macos.sh --dry-run
sudo sh scripts/uninstall-macos.sh
sudo sh scripts/uninstall-macos.sh --yes
```

脚本执行顺序：

1. 以当前登录用户身份调用
   `/Library/Input Methods/RimeFlow.app/Contents/MacOS/RimeFlow --disable-input-source`，
   然后 `--quit`。
2. 把应用移动到 `${HOME}/.Trash/RimeFlow-uninstalled-<时间戳>.app`，并把该应用的归属
   改回当前登录用户，方便在 Finder 中清理；不做递归删除。
3. 使用 `lsregister -u` 取消 LaunchServices 注册。
4. 使用 `pkgutil --forget` 删除新旧两个包回执：
   `io.github.tianwening.inputmethod.RimeFlow` 与
   `io.github.tianwening.rimeflow.inputmethod`。

不会触碰 `/Library/Input Methods/Squirrel.app`、`~/Library/RimeFlow` 或
`~/Library/Rime`。卸载后若系统设置仍显示缓存条目，注销并重新登录即可刷新。

## Windows

在**以管理员身份运行**的 PowerShell 中执行。

### 安装或升级

```powershell
.\scripts\install-windows.ps1
.\scripts\install-windows.ps1 -Tag v1.1.2
.\scripts\install-windows.ps1 -Installer 'D:\path\to\weasel-0.18.0.4.a0e70af-installer.exe'
.\scripts\install-windows.ps1 -Installer '...\weasel-0.18.0.4.a0e70af-installer.exe' -DryRun
.\scripts\install-windows.ps1 -Installer '...\weasel-0.18.0.4.a0e70af-installer.exe' -Silent
```

- 校验安装包 SHA-256 与固定 Authenticode 证书指纹；自签根未受信任时脚本接受
  `UnknownError`/`NotTrusted` 并给出提示。
- `-Silent` 使用精确的 `/S /NORESTART` 参数，等待安装器最多 300 秒；失败或超时返回
  非零退出码。
- 升级会保留用户 Rime 目录与 `installation_id`；安装包自带的 `data\preview` 属构建
  生成物，不参与升级备份，避免旧预览残留。
- 非管理员终端会在启动安装器前直接报错，避免出现含义不清的 Win32 740 错误。

### 卸载

```powershell
.\scripts\uninstall-windows.ps1 -DryRun
.\scripts\uninstall-windows.ps1
.\scripts\uninstall-windows.ps1 -Yes
```

- 通过卸载注册表项定位已安装的 `uninstall.exe`（`InstallLocation`、`UninstallString`
  或 `WeaselRoot` 回退）。
- 以精确参数 `/S /NORESTART` 启动卸载器，等待后最多轮询 180 秒，直到安装目录与卸载
  注册表项都消失；超时或失败返回非零。
- 清理 Weasel 的 HKLM 注册项、卸载项、Run 项、WER 键、系统 `weasel.dll`、开始菜单、
  用户级 TSF TIP 注册和 `data\preview`；`HKLM\Software\Rime\Weasel` 删除后用
  `/ifempty` 删除空的 `HKLM\Software\Rime`，不误删其他 Rime 数据。
- 保留 `HKCU\Software\Rime\Weasel`、`RimeUserDir` 指向的用户数据目录及词库。
- 若文件被正在运行的进程占用，Windows 会排队在下次重启时完成重命名/删除；脚本会在
  仍有残留时设置非零退出码并请求重启，重启清理属于需单独验证的项目。

## 当前验证状态

详细证据见 [desktop-validation-2026-12-29.md](desktop-validation-2026-12-29.md) 第 10 节、
[testing.md](testing.md)。

- **Windows**：已使用固定自签名证书重建安装包，并完成升级 → 卸载 dry-run → 卸载 →
  重装 → 交互会话真实输入 `nihao` →「你好」的完整回归。安装后的 `uninstall.exe` 也由
  同一固定证书签名。重启后 TSF 持久化、待重启文件重命名清理、带 MOTW 的 SmartScreen
  交互点击、独立 RimeFlow CLSID 共存尚未验证。
- **macOS**：2026-12-30 已构建固定签名的纯单架构 `RimeFlow-1.1.2-arm64.pkg`（68,706,289
  bytes，SHA-256 `fc539415…`）和 `RimeFlow-1.1.2-x86_64.pkg`（69,014,693 bytes，
  SHA-256 `b7b5ec8f…`），均通过逐 Mach-O 架构检查、严格 codesign、解包载荷验证和
  `install-macos.sh --pkg ... --dry-run`；`uninstall-macos.sh --dry-run` 通过。真实卸载 →
  重装 → 输入回归**仍未执行**：需要在内建屏上输入管理员密码的授权流程因用户临时离开而
  取消，现场未作任何改动。下次用户在 Mac 旁时执行
  `sudo sh scripts/uninstall-macos.sh --yes` 后再执行
  `sudo sh scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.2.0-arm64.pkg`，
  并完成 TextEdit 输入与官方 Squirrel 对照。Gatekeeper 图形提示、升级后
  TCC/Keychain 继承和 x86_64 实际运行态尚未验证。
- **macOS 1.2.0 候选包（2026-12-30）**：已生成 `RimeFlow-1.2.0-arm64.pkg`（68,826,637
  bytes，SHA-256 `fb4527fd…`）和 `RimeFlow-1.2.0-x86_64.pkg`（69,141,884 bytes，
  SHA-256 `5ea15687…`），包内默认皮肤为横向 7 候选的 `rimeflow_ink_light/dark`。系统
  安装目录当前仍是 `1.1.2`，因此候选窗口仍显示旧皮肤；在有管理员权限时执行：
  `bash scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.2.0-arm64.pkg --dry-run`
  核验后，再执行
  `sudo bash scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.2.0-arm64.pkg`。
  安装后会终止旧进程并在下次输入时拉起 `1.2.0`；首次维护会因版本变化完整重部署配置。

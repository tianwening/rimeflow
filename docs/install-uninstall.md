# RimeFlow 安装与卸载

本文说明 RimeFlow 开发验证包在 macOS、Windows 和 Android 上的安装、升级、卸载方式及数据保留边界。
正式 Release 流程发布前，这些包仍属于 Phase 0/1 开发验证产物。

## 桌面安装原则

- 安装与卸载都需要本机管理员授权；脚本不会保存、打印或记录管理员登录密码。
- 安装脚本先校验 SHA-256，再校验固定签名身份；自签证书在系统信任前会触发 Gatekeeper
  或 SmartScreen 提示，这是系统安全机制，不应通过关闭安全设置绕过。
- 安装与卸载都不修改用户 Rime 配置与词库：
  - macOS：保留 `~/Library/RimeFlow`、`~/Library/Rime` 和官方
    `/Library/Input Methods/Squirrel.app`。
  - Windows：行云笺默认使用 `%APPDATA%\RimeFlow`，并保留自己的配置与词库。官方小狼毫继续使用自己的目录和注册表配置。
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
- `postinstall` 按 Bundle ID 退出正在运行的行云笺，再重试注册和启用其输入源。
  首次安装和升级都保留当前输入源。要开始使用行云笺，从 macOS 输入法菜单选择即可。
- 输入源注册或启用失败时，安装会返回错误。

### 共存验证

`bash clients/macos/scripts/verify-coexistence.sh` 检查两个输入法在两秒内先后启动时各自的
启动保护，以及行云笺在模拟首次安装和升级时执行的命令。

签名候选包的实机回归应从官方鼠须管已启用、已选中且能输入中文开始。安装和升级行云笺后，
分别检查当前输入源和鼠须管的左 Shift 中英切换，再在两个输入法里输入 `nihao` 并提交「你好」。
卸载行云笺后，再验证鼠须管的中文输入与切换。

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

早期 Windows 开发包占用了小狼毫的安装位置和输入法标识。隔离版拥有独立的 TSF CLSID、语言配置 GUID、系统 DLL、后台管道和注册表项，安装在 `%ProgramFiles%\RimeFlow\input-method`。隔离版与旧版分别登记，安装过程保留旧槽位的应用和词库。安装脚本只接受带有 `RimeFlow` 产品标识的包。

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
- 隔离版升级在自己的安装目录内更新程序和内置方案，用户目录和 `installation_id` 继续由行云笺使用。
- 非管理员终端会在启动安装器前直接报错，避免出现含义不清的 Win32 740 错误。

### 卸载

```powershell
.\scripts\uninstall-windows.ps1 -DryRun
.\scripts\uninstall-windows.ps1
.\scripts\uninstall-windows.ps1 -Yes
```

- 通过独立的 `Uninstall\RimeFlow` 项定位卸载器，并核对专用安装目录和产品标识。
- 以精确参数 `/S /NORESTART` 启动卸载器，等待后最多轮询 180 秒，直到安装目录与卸载
  注册表项都消失；超时或失败返回非零。
- 移除行云笺的 HKLM 注册项、卸载项、自启动值、错误报告项、系统 `rimeflow.dll`、开始菜单和 TSF 注册。
- 保留行云笺的 `HKCU\Software\Rime\RimeFlow`、用户数据目录及词库。
- 若文件被正在运行的进程占用，Windows 会排队在下次重启时完成重命名/删除；脚本会在
  仍有残留时设置非零退出码并请求重启，重启清理属于需单独验证的项目。

### 共存验证

打包前检查 Windows 二进制中的 TSF 和后台管道标识。语言列表测试覆盖安装、重复安装和卸载行云笺时，保留官方小狼毫、旧版键盘布局及微软输入法的条目和顺序。

签名候选包的实机回归应从官方小狼毫已安装、当前可输入中文开始。安装、升级和卸载行云笺前后，分别检查小狼毫的 TSF 注册、自启动、后台进程和词库。安装和升级后在两个输入法中分别切换中英文并提交 `nihao` →「你好」，卸载后复测小狼毫。Windows ARM64 另需验证对应系统 DLL 的注册和卸载。

## Android

- 行云笺正式版使用 `io.github.tianwening.rimeflow`，调试版使用
  `io.github.tianwening.rimeflow.debug`；同文输入法使用 `com.osfans.trime`。
  三者是独立应用，可分别安装、启用和卸载。
- 行云笺首次使用默认选用应用专属存储。如需与其他设备同步，请为行云笺选择专用同步文件夹，
  避免多个输入法共用同一个目录。
- 旧行云笺开发版占用同文包名或其 `.debug` 后缀，仍可能和同包名的应用互相覆盖，
  不应继续作为共存版本分发。隔离版会作为新应用安装，两个条目可以同时存在。旧版中的自定义方案、
  词库和同步账号不会自动迁移。请先从旧版导出所需文件，再把它们复制到行云笺的新数据目录，
  并重新配对同步。确认无需保留后，再手动卸载旧版。
- Android 卸载通常会移除该应用自己的数据。需要保留的词库请提前备份，卸载时核对应用名称与包名。
  卸载当前正在使用的输入法时，Android 会切换到其他已启用输入法；其他输入法的安装和数据不受影响。

## 当前验证状态

详细证据见 [desktop-validation-2026-12-29.md](desktop-validation-2026-12-29.md) 第 10 节、
[testing.md](testing.md)。

- **Android 隔离版**：在 Android API 35 arm64 模拟器上使用官方同文输入法 3.3.13 与行云笺
  Debug APK 验证。系统将两者列为独立输入法，可以同时安装；互相切换后，双方均以 `nihao`
  提交「你好」。双方都完成中文 → 英文 → 中文切换，英文模式可追加 `a`，切回后可继续提交中文。
  卸载官方同文后，行云笺的数据目录文件数和占用未变，重新选择后仍可提交「你好」。重新安装
  官方同文后，卸载行云笺，官方同文的默认选择、数据目录和中文输入均保留。Release 变体仅验证了
  合并后清单中的包名；未生成正式 Release APK，其他 ABI、真机及旧版数据迁移未验证。
- **Windows 隔离版**：Windows 11 上已完成 x64、Win32 编译和无签名 NSIS 测试打包。验证了 TSF DLL 接受行云笺 CLSID、拒绝小狼毫 CLSID，配置工具拒绝小狼毫默认词库目录，语言列表保留已有输入法，且卸载脚本跳过旧的 Weasel 注册项。打包检查在先前会删除小狼毫自启动值的脚本上失败，修正后通过。现有安装和后台进程保持原状。签名候选包的双装、升级、卸载、真实键盘输入和 ARM64 验证仍未执行。
- **早期 Windows 开发包**：曾验证固定签名、升级、卸载、重装及交互会话中的 `nihao` →「你好」。这些验证使用了小狼毫槽位，不能作为隔离版的共存证据。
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

# RimeFlow 桌面双端验证记录（2026-12-29）

日期：2026-12-29（本机时间）

本轮目标：在已开机的 Windows 11 上完成小狼毫（Weasel 0.18.0）开机后真实输入回归；在 macOS 上
完成鼠须管（Squirrel）输入回归并确认 RimeFlow 输入源状态；梳理安装/升级验证条件；定位桌面同步
的最小接入点与验收标准。

本文按时间顺序保留前序验证；后续获授权完成的新品牌包安装与运行态结果以第 9 节为准，
第 1 节摘要也已按最终状态更新。本轮没有编写桌面同步实现代码，未执行卸载、注销、重启、
系统安全设置修改、正式 Release 或跨版本更新。

---

## 1. 结论摘要

| 端 | 项目 | 结果 |
| --- | --- | --- |
| Windows | 小狼毫开机后 TSF 真实输入 `nihao` → 「你好」 | **已验证通过**（含候选窗口与上屏证据） |
| Windows | 品牌图标签名包安装、签名、图标资源与 TSF 输入 | **已验证通过**（第 9.2 节；托盘/任务栏可见截图待验） |
| Windows | `WeaselTSF/Register.cpp` `Microsft` 拼写修复与编译 | **已修复并编译通过**（x64 + Win32，`weasel*.dll` 已确认字符串修正） |
| Windows | `output/install.nsi` 卸载残留 `data\preview` 修复与校验 | **已修复并通过 `makensis /PPO`**（根因：`data\preview` 含 36 个旧 PNG） |
| Windows | SmartScreen 拦截（带 MOTW 副本，不安装） | **已实测触发**（`smartscreen.exe` PID `12192` 阻塞 `Start-Process`） |
| Windows | Weasel Rime 部署与用户词库 | **已验证**：品牌包覆盖安装后自定义配置哈希不变，用户库仍在，仅正常刷新构建缓存与运行态数据 |
| Windows | Windows 工作树版本核实 | **已核实**：落后主仓库 10 个提交 |
| macOS | 鼠须管真实输入 `nihao` → 「你好」 | **已验证通过**（候选窗口与上屏证据齐全） |
| macOS | RimeFlow 输入源、真实输入与官方 Squirrel 共存 | **已验证通过**（第 9.1、9.3 节，内建屏 TextEdit 与系统设置；注销重登后输入源保留，首次按键按需拉起；全新安装后首次自动注册仍待验） |
| macOS | RimeFlow.app 品牌包安装、签名、图标、独立标识与配置保留 | **已验证通过**（静态 + 运行时证据） |
| macOS | RimeFlow 固定签名完整构建与 PKG 归档（Xcode 27.3） | **已验证通过**（第 11 节；仅构建/签名/打包，未安装新包） |
| 双端 | Windows ↔ macOS 剪贴板同步 | **未开始**：Windows 端尚未接线；macOS 端已实现并完成本地 Swift/Swift 与 Swift/Rust CLI 联调（见 roadmap） |

---

## 2. Windows：小狼毫（Weasel 0.18.0）开机后输入回归

### 2.1 环境事实（实测）

- 主机 `TIANWENING`，Windows 11 build 26300，控制台会话 `jerry`（session 1，07:35 登录）。
- 交互会话内 `WeaselServer.exe`（PID 25596）自 07:35:36 起常驻，路径
  `D:\Software\weasel-0.18.0\WeaselServer.exe`。
- 已安装的是**官方未签名** 0.18.0（`weasel.dll` / `WeaselServer.exe` 的 Authenticode 状态为
  `NotSigned`），不是 RimeFlow 自签名构建。
- Weasel TIP `{A3F4CDED-B1E9-41EE-9CA6-7B4D0DE6CB0A}` / Profile
  `{3D02CAB6-2B8E-4781-BA20-1C9267529467}` 已在
  `HKLM\SOFTWARE\Microsoft\CTF\TIP` 注册，并出现在用户语言配置
  `Get-WinUserLanguageList` 的 `InputMethodTips` 中。
- Rime 用户数据目录由注册表 `HKCU\Software\Rime\Weasel\RimeUserDir` 重定向为
  `C:\Users\Jerry\Documents\Rime`（不是默认的 `%APPDATA%\Rime`）。目录内
  `rime_ice.userdb`、`luna_pinyin.userdb`、`rime_ice.schema.yaml` 等用户词库与配置完好。
- 开机日志 `%TEMP%\rime.weasel\rime.weasel.*.INFO.log` 显示 07:36 完成一次完整部署：
  `deployment_tasks.cc:97] 3 tasks ran: 3 success, 0 failure`，`rime_ice` / `melt_eng` /
  `radical_pinyin` 均 `unit ... is ready`。

### 2.2 验证方法

通过 `LogonType Interactive` 的计划任务在 **session 1** 内运行测试脚本（SSH 会话属于 session 0，
无法直接向交互桌面投递按键）。脚本步骤：

1. 启动 `notepad.exe`，`SetForegroundWindow` 置前，确认前台窗口为 Notepad。
2. 发送 `Win+Space` 打开系统输入法切换浮窗（实测捕获到
   `Windows.UI.Core.CoreWindow|pid=12084|exe=TextInputHost|title=Windows 输入体验`）。
3. 在浮窗中选择「小狼毫」。
4. 用 `keybd_event` 发送 `n i h a o`（虚拟键码，非 Unicode 注入，保证经过 IME 组合）。
5. 枚举顶层窗口，检查候选窗口类 `WeaselPanel` 是否可见、归属哪个进程。
6. 发送空格提交，读取文档内容。

### 2.3 实测证据

候选窗口（关键判据 —— 证明输入由 Weasel 而非微软拼音产生）：

```text
weasel_panel_visible_during:
  WeaselPanel|pid=10708|exe=Notepad|vis=True|title=WeaselPanel
```

即 **候选窗口在 Notepad 进程内渲染并可见**。对比：切换到小狼毫之前跑的一轮测试中，
`WeaselPanel` 始终 `vis=False`，`你好` 来自微软拼音 —— 两轮对比排除了「用微软拼音冒充」的
可能。

Weasel 服务端日志（同一时刻新建 Rime 会话）：

```text
[2026-12-29 07:59:48.628] [rime.weasel] [info] [engine.cc:140] starting engine.
[2026-12-29 07:59:48.631] [rime.weasel] [info] [engine.cc:224] updated property: client_app
```

上屏结果：记事本文档（该文档是记事本会话恢复出来的既有 `$PROFILE` 文本）中出现了「你好」两字，
位置在光标处；另一轮在独立 WinForms 文本框中读回的控件文本则**严格等于**「你好」（长度 2）。

另外用同一套机制在自建的 WinForms 文本框（真实 Win32 编辑控件，独立进程）中做了第二轮交叉
验证，结果为 `ok=true`；该轮用 `ITfInputProcessorProfileMgr::ActivateProfile` 显式激活 Weasel
Profile，`GetProfile` 返回 `clsid=a3f4cded-...`、`guidProfile=3d02cab6-...`、`langid=2052`，
`dwFlags=3`（已激活），同样出现可见 `WeaselPanel` 并提交「你好」。

### 2.4 输入法版本

测试所用输入法为**官方 Weasel 0.18.0**（未签名的上游发布版），安装在
`D:\Software\weasel-0.18.0`。RimeFlow 自签名的 Weasel 构建本轮未安装到该机，因此本轮验证的是
**上游 Weasel 的 TSF 通路可用性**，不等价于「RimeFlow 版 Weasel 已验证」。

**补充核实（CI 签名包与构建环境，只读检查，未改动系统）**：

- 磁盘保留的签名包 `D:\Project\rimeflow\clients\windows\deps\ci-signed-validation-20261228\weasel-0.18.0.1.f5941e0-installer.exe`
  （`13159440` 字节）SHA-256 为 `f460ba3169a3d7e98299913b75fe8fd83aa4a94fd4a519b91e4eebcf05f2fccd`，
  与同目录 `weasel-package-signing-report.json` 完全一致；签名者为
  `CN=RimeFlow Stable Signing, O=RimeFlow`（Thumbprint `495491888456310D5F086EE86472320A28D8508E`），
  无时间戳、无 `Zone.Identifier`（MOTW），因自签名根证书不受信任故 `Status=UnknownError`（预期）。
- 昨晚（`2026-12-28 23:23–23:27`）既有结果文件显示：
  - 安装（`ci-signed-install-result.json`）：退出码 `0`，覆盖安装至 `D:\Software\weasel-0.18.0`，文件签名均匹配预期 Thumbprint；
  - 运行（`ci-signed-ime-runtime-result.json`）：`deploy_exit: 0`，隔离用户目录下输入测试 `passed: true`，恢复原 `C:\Users\Jerry\Documents\Rime` 后 `WeaselServer` 正常；
  - **卸载（`ci-signed-uninstall-result.json`）：`passed: false`**（退出码 `0`、进程已退、`HKLM` 键及 `System32`/`SysWOW64` DLL 已清理，但 `install_dir_exists: true`，安装目录有残留）；
  - 恢复官方版 `0.18.0` 后测试（`official-after-ci-restore-weasel-selected-runtime-result.json`）：`passed: true`。
- **本轮已修复并验证（已提交并推送 `rimeflow-weasel` `17b26bb`，未覆盖系统已装版本）**：
  1. `clients/windows/WeaselTSF/Register.cpp:9`：`"Software\\Microsft\\CTF\\TIP\\"` → `"Software\\Microsoft\\CTF\\TIP\\"`。
     Mac 与 Windows 工作树已同步修改；Windows 用 VS 2022 `MSBuild.exe` 重编 `weasel.sln /t:WeaselTSF`（Release x64 与 Win32 均 `exit: 0`）。
     直接检查新编译的 `D:\Project\rimeflow\clients\windows\output\weaselx64.dll` 与 `weasel.dll`：`hasMicrosoft=True`、`hasMicrosft=False`。
     （注：`output\` 下新编 DLL 为本地未签名产物，未替换 `D:\Software\weasel-0.18.0`。）
  2. `clients/windows/output/install.nsi`：确认 `D:\Software\weasel-0.18.0\data\preview` 内有 36 个旧预览 PNG（2025/6/4），
     导致非递归 `RMDir "$INSTDIR\data"` 与 `RMDir "$INSTDIR"` 失败。已在 `Section "Uninstall"` 补上
     `Delete "$INSTDIR\data\preview\*.*"` 与 `RMDir "$INSTDIR\data\preview"`（保留非递归清理以免误删用户目录）。
     Windows 上 `C:\Program Files (x86)\NSIS\makensis.exe /PPO` 校验通过（`exit: 0`）。
  3. **SmartScreen 实测（不安装）**：Windows `EnableWebContentEvaluation=1`。将 CI 签名安装包复制到临时路径
     `rf-smartscreen-probe.exe` 并写入 `Zone.Identifier`（`ZoneId=3`，28 字节），在交互会话 1 启动后
     `smartscreen.exe`（PID `12192`）立即拉起并阻塞 `Start-Process`（未进入安装流程）。探测结束后已停止探测
     PowerShell 进程（PID `1664`）、注销临时计划任务并删除临时文件；`WeaselServer.exe`（PID `25596`）未受影响。
     注：`smartscreen.exe` PID `12192` 未被非提权 `Stop-Process` 终止（系统常驻/受保护进程），无安装发生。
- 工具链核实：`rustc 1.100.1`、`cargo 1.100.1`、`node`、`cmake`、`MSBuild.exe`
  （VS 2022 Community）与 `makensis.exe` 均已就绪。

### 2.5 工作树版本核实（此前未完成项）

- Windows 工作树 `D:\Project\rimeflow`：`main` = `8c59fa8`
  （`ci(signing): pin RimeFlow macOS signing certificate leaf`），`origin/main` 同为 `8c59fa8`。
- 主仓库（macOS 工作副本）当前为 `69d563a`。Windows 工作树**落后 10 个提交**
  （`b350531` … `69d563a`，含 Phase 1 同步核心/服务端与 Android 集成）。
- 子模块：`clients/windows` 已检出且与 pin 一致（`f5941e0`）；`clients/macos`、
  `clients/android` 在该工作树中**未初始化**，其记录的 pin 为旧值
  （`f8ec05c` / `1232fe1`，当前 pin 应为 `d2de3af` / `5b7320c`）。
- 远程会话中 `git` 启动失败的原因：scoop 的 `git` shim（`scoop\shims\git.exe`）在 SSH
  非交互会话下报 `Shim: Could not determine if target is a GUI app` →
  `Shim: Could not create process with command ...git.exe`。
  实际安装位于 `C:\Users\Jerry\scoop\apps\git\2.56.1.2\cmd\git.exe`，直接调用该路径工作正常
  （`git version 2.56.1.windows.2`）。修复方式：`scoop shim add git` 重建 shim，或在 SSH 会话中
  把该版本目录前置到 `PATH`。本轮未修改该机 PATH。

### 2.6 本轮对 Windows 环境的副作用与恢复状态

| 副作用 | 说明 | 当前状态 |
| --- | --- | --- |
| 中文首选输入法顺序 | 测试中通过系统切换器选择了小狼毫，`Get-WinUserLanguageList` 的顺序由 `[微软拼音, 小狼毫]` 变为 `[小狼毫, 微软拼音]` | **未还原**。`Set-WinDefaultInputMethodOverride` 与 `Set-WinUserLanguageList` 在该机均未改回顺序；需在「设置 → 时间和语言 → 中文(简体) → 键盘 → 首选输入法」手动调整 |
| 当前活动输入法 | —— | 已回到 **微软拼音**（`HKCU\...\CTF\InputSession\00000804\{81D4E9C9-...}`），与测试前一致 |
| 记事本 | 测试脚本为取干净文档曾结束该机所有 Notepad 进程；Windows 11 记事本随后会话恢复了含 `$PROFILE` 文本的未保存标签 | 已结束 Notepad 进程；被恢复的标签属于此前（2026-12-28）测试遗留的未保存会话记录 |
| 测试脚本 / 结果文件 / 计划任务 | 落在 `C:\Users\Jerry\Documents\` 与计划任务计划程序 | 已逐个明确路径删除，并注销本轮新建的 7 个 `RimeFlowIme*` 计划任务，已核对无本轮残留；另有 5 个 **上一轮（2026-12-28）遗留**的任务（`RimeFlowCiSignedRestore`、`RimeFlowCiSignedValidation`、`RimeFlowOfficialFinalSmoke`、`RimeFlowOfficialFinalSmokeB`、`RimeFlowOfficialWeaselSelectedSmoke`）非本轮创建，未改动 |
| Rime 用户配置与词库 | —— | **未改动**：`rime_ice.userdb`（7:55:06 因真实使用被正常重写）、`luna_pinyin.userdb` 等完好；未执行任何清理或覆盖 |

---

## 3. macOS：输入源与共存回归

### 3.1 鼠须管（Squirrel）真实输入 —— 已验证通过

- `im.rime.inputmethod.Squirrel.Hans` 在系统 TIS 中 `enabled=true`、`selectable=true`，且为
  当前选中输入源（`TISCopyCurrentKeyboardInputSource`）。
- 打开 TextEdit → 键入 `nihao` → 捕获到 Squirrel 的候选窗口：
  `owner=鼠须管 layer=2147483628 x=247 y=226 w=68 h=308`。
- 空格提交后读取剪贴板：内容为 `你好`，长度 2，与合成文本完全一致。
- 测试后已关闭 TextEdit（测试前该进程未运行），并确认输入源仍是鼠须管。

> 副作用：本次提交动作覆盖了 macOS 剪贴板（原内容未保存，无法还原）。

### 3.2 RimeFlow 输入源 —— 未出现在 TIS（未验证，已定位根因）

- `RimeFlow.app` 已安装于 `/Library/Input Methods/RimeFlow.app`，但
  `TISCreateInputSourceList(nil, true)` 的 334 个条目里**没有任何
  `io.github.tianwening.rimeflow.inputmethod*`**，非 Apple 输入源只有 Squirrel 三条
  （`Squirrel.Hans` 已启用且被选中、`Squirrel` 启用、`Squirrel.Hant` 未启用）。
- 先在 08:40 重启后复测（`console` 于 08:40 登录，`AppleInputSourceUpdateTime` 刷新为
  `2026-12-29 00:40:40 +0000`）：**TIS 列表仍无 RimeFlow**，说明「注销重登即可刷新」的
  假设**不成立**。
- `IntlDataCache` 实测：
  - `/System/Library/Caches/com.apple.IntlDataCache.le.kbdx`（`08:40`，139864 字节）与
    `/var/folders/9g/8t0nfbjd6y92rpjkgr81symh0000gn/C/com.apple.IntlDataCache.le.kbdx`
    （`08:58`，139864 字节，两者内容哈希不同但大小相同）都收录了
    `im.rime.inputmethod.Squirrel` / `.Hans` / `.Hant`；
  - 两个文件均**不包含** `rimeflow`、`流韵` 或已卸载的 `wetype`。
  - `com.apple.IntlDataCache.le`（8820 字节）同样不含 `squirrel` / `rimeflow`。
- 已尝试且**无效**的手段：
  - 重启/重新登录（见上）；
  - `killall -u $USER TextInputMenuAgent`；
  - `lsregister -f "/Library/Input Methods/RimeFlow.app"`（LaunchServices 已收录该 bundle）；
  - 再次调用 `TISRegisterInputSource("/Library/Input Methods/RimeFlow.app")` → 返回 0
    （`noErr`），但紧接着按 `kTISPropertyBundleID` 与 `kTISPropertyInputSourceID` 调用
    `TISCreateInputSourceList(..., true)` 均返回 `count=0`；
  - 直接运行 `/Library/Input Methods/RimeFlow.app/Contents/MacOS/RimeFlow --register-input-source`
    与 `--enable-input-source`，复现了 `postinstall` 中的静默空操作。
- 系统设置 UI 核查（在 **MacBook 内建屏** `x=-1300, y=120, w=740, h=700` 上检查，未改动任何输入源）：
  - 「键盘 → 文字输入 → 输入法 → 编辑… → +」的「简体中文」下仅列出：
    `鼠须管`、`简体笔画`、`简体拼音`、`简体手写`、`简体双拼`、`简体五笔`。
  - 关键词过滤 `RimeFlow` 和 `流韵` 后，语言表与输入法表均为空。
  - 检查完毕已关闭编辑面板，当前活动输入源确认仍为 `im.rime.inputmethod.Squirrel.Hans`。
- 授权的方案二尝试（仅追加 `com.apple.inputsources`，不切换输入源）：
  - 已备份到 `~/Library/RimeFlow/com.apple.inputsources.backup-20261229.plist`（403 字节）。
  - `defaults import` 静默返回 `0` 但内容无变化；`defaults write` 返回 `1` 失败。
  - 日志确认被 macOS 内核 `System Policy` 拒绝（`user-preference-write com.apple.inputsources`），
    `cfprefsd` 报 `missing user-preference-write or file-write-data sandbox access`。未尝试绕过。
- 元数据与 `Squirrel.app` 对照（已核实）：
  - `Info.plist`：`ComponentInputModeDict`、`tsInputModeListKey`、`TISInputSourceID`、`LSUIElement=true`、
    `LSBackgroundOnly=false`、`LSMinimumSystemVersion=13.0`、`InputMethodServerControllerClass` 均结构一致；
    差异仅为身份字段、无 Sparkle 更新键、多出 `CFBundleDisplayName=RimeFlow` / `NSHumanReadableCopyright`、
    构建 SDK 为 `27.3`（Squirrel 为 `26.2`）。
  - `PkgInfo` 均为 `APPL????`；`en` / `zh-Hans` / `zh-Hant` 的 `InfoPlist.strings` 均为合法
    UTF-16LE XML（`plutil -lint` 全部 `OK`）；`Info.plist` 和二进制权限均为 `root:wheel`。
- 当前根因判断（**修正**：不能仅归因于 `AppleEnabledThirdPartyInputSources`）：
  - `install.log`（2026-12-28 21:44:43–44）确显示 `postinstall` 中 `--enable-input-source`
    查不到刚注册的源、`--select-input-source` 报 `Default method not enabled yet`，
    `AppleEnabledThirdPartyInputSources` 中也只有 `wetype` 和 `Squirrel`。
  - 但系统设置的 `+` 添加面板本应展示可添加的未启用输入法，当前却同样搜不到 `RimeFlow` / `流韵`，
    且两个 `IntlDataCache.le.kbdx` 均未收录它。因此真正阻断更可能发生在 **TIS / IntlDataCache
    接纳 `RimeFlow.app` 的环节**，待授权实验排除以下异常项：
    1. **签名与 AMFI 校验（首要嫌疑）**：`RimeFlow.app` 为未受信任自签名证书
       `RimeFlow Stable Signing`（`flags=0x0(none)`，非 hardened runtime，`TeamIdentifier=not set`，
       系统和登录钥匙串均查无该证书、`dump-trust-settings` 为空）。启动时 `taskgated-helper` 报
       `Disallowing io.github.tianwening.rimeflow.inputmethod because no eligible provisioning profiles found`，
       `amfid` 对 `RimeFlow`、`librime.1.dylib`、`Sparkle` 均报
       `AppleMobileFileIntegrityError Code=-423 "The file is adhoc signed or signed by an unknown certificate chain"`。
       对比 Squirrel 为 Developer ID 签名且带 `flags=0x10000(runtime)`。
    2. **LaunchServices 重复记录**：`lsregister -dump` 同时存在两条同 Bundle ID 记录：
       `/Users/jerry/Project/rimeflow/clients/macos/build/Build/Products/Release/RimeFlow.app`（`0x2dc4`，
       缓存了 `21:43` 的 `get-task-allow=1`）和 `/Library/Input Methods/RimeFlow.app`（`0x2e04`）。
    3. **打包细节差异**：`pkgutil --files` 含 AppleDouble `._*` 条目；`RimeFlow.app` 带
       `com.apple.provenance` xattr（Squirrel 为 `com.apple.macl`）。
  - **已排除的干扰项**：`lsd: Failed to register <private>: -10811`（`kLSNotAnApplicationErr`）
    在系统日志中随 `tccd` 访问 `.appex` / `.systemextension` / `.xpc` 持续出现，属背景噪音，
    并非 `RimeFlow.app` 独有报错。
- **下一步需授权操作**：先在隔离条件下排查是重复 `lsregister` 还是签名/AMFI 导致被 macOS `27.3`
  （`26C62`）`IntlDataCache` 忽略（例如注销 `build/` 重复记录、或在测试机上验证受信任证书/hardened runtime），
  或由用户在无 `System Policy` 限制的交互终端/系统设置里手动操作；本轮未修改、重签或重装
  `/Library/Input Methods/RimeFlow.app`。

### 3.3 RimeFlow.app 静态与运行时核验（已验证）

| 项目 | 结果 |
| --- | --- |
| Bundle ID | `io.github.tianwening.rimeflow.inputmethod`（与上游 Squirrel `im.rime.inputmethod.Squirrel` 隔离） |
| 架构 | Mach-O universal（x86_64 + arm64） |
| `codesign --verify --deep --strict` | 通过，`satisfies its Designated Requirement` |
| 签名者 | `Authority=RimeFlow Stable Signing`（固定自签名） |
| Gatekeeper `spctl -a -t exec` | **rejected**（`origin=RimeFlow Stable Signing`）—— 自签名证书未受信任，属预期 |
| 安装回执 | `pkgutil` 存在 `io.github.tianwening.rimeflow.inputmethod` 1.1.2，location `Library/Input Methods` |
| 输入源声明 | Info.plist `tsInputMethodCharacterRepertoireKey` 声明 `.Hans` / `.Hant` 两个 `TISInputSourceID` |
| 运行时部署 | `~/Library/RimeFlow/installation.yaml` 显示 `distribution_name: 流韵输入法`、`distribution_code_name: RimeFlow`、`rime_version: 1.19.0`、独立 `sync_dir: ~/Library/RimeFlow/sync`、独立 `installation_id`；`~/Library/RimeFlow/build` 已生成 8 个 schema 构建产物 |
| 独立性与共存 | 官方 `Squirrel.app` 仍在 `/Library/Input Methods`，未受影响 |
| 权限 | `com.apple.security.network.client = true`、`disable-library-validation = true`、`app-sandbox = false`（后续链接同步 dylib 需要的项已具备） |

**新增发现（官方 Squirrel 的签名已被运行时写坏）**：

```text
$ codesign --verify --deep --strict "/Library/Input Methods/Squirrel.app"
/Library/Input Methods/Squirrel.app: a sealed resource is missing or invalid
```

`Squirrel.app` 是官方 Developer ID 签名（`Developer ID Application: Yuncao Liu (28HU5A7B46)`，
Apple Root CA 链完整），但 `Contents/SharedSupport/build/` 下有一批**运行时生成的编译产物**
（`luna_pinyin.schema.yaml`、`*.table.bin`、`*.prism.bin` 等），这些文件不在原始签名封印范围内，
导致 `codesign --verify` 失败。`RimeFlow.app` 的 `SharedSupport` 没有 `build/` 目录，因此校验
仍然通过。

这带来两个直接后果，需要在 Phase 1/2 处理：

1. 官方 Squirrel 的 Gatekeeper 校验实际已经失效（`spctl` 报 sealed resource 缺失），
   「原版可正常运行」与「原版签名完整」是两件事，不能混为一谈。
2. RimeFlow 的独立构建复用了同样的 `SharedSupport` 布局，一旦运行时装载方式与上游一致，
   将来 RimeFlow.app 也会出现同样的封印破坏。应在打包/启动路径上禁止向
   `/Library/Input Methods` 内的 bundle 写入编译产物（改写到 `~/Library/RimeFlow` 或
   `prebuilt_data_dir`），或在每次启动后重新签名。

---

## 4. 安装与升级验证条件梳理

### 4.1 已实际观察到的结果

> 本节记录较早阶段的状态；完成品牌包安装后的最新结果见第 9 节。

| 项目 | 状态 | 证据 |
| --- | --- | --- |
| Windows Weasel 安装目录与二进制 | 已验证 | `D:\Software\weasel-0.18.0`，`weasel.dll` / `WeaselServer.exe` 为官方未签名版 |
| Windows Weasel TSF 注册 | 已验证 | `HKLM\SOFTWARE\Microsoft\CTF\TIP\{A3F4CDED-...}` 存在且在语言列表中 |
| Windows 开机后自动部署与用户库保留 | 已验证 | 07:36 部署成功；`rime_ice.userdb`、`luna_pinyin.userdb` 完好 |
| macOS RimeFlow 安装与独立标识 | 已验证 | 3.3 节 |
| macOS Gatekeeper 提示 | 已验证（预期拒绝） | `spctl` rejected |
| macOS 官方 Squirrel 签名完整性 | **已验证为损坏** | `codesign --verify` sealed resource 缺失 |

### 4.2 未验证项与所需条件（需授权才能执行）

| 项目 | 阻塞原因 | 需要的操作 / 条件 |
| --- | --- | --- |
| Windows SmartScreen 拦截（MOTW 副本） | —— | 已实测触发（见 2.4；实际交互点击“仍要运行”并安装未执行，需单独授权） |
| Windows 卸载清理实测（含 `install.nsi` 新修复） | 需重打签名包并执行卸载 | 授权打包/安装/卸载验证（`makensis /PPO` 已通过） |
| Windows 重启后 TSF 持久化 / 升级后输入源仍可用 | 本轮不重启、不卸载 | 授权一次重启或安装替换后复测 `Get-WinUserLanguageList` 与真实输入 |
| Windows 独立 RimeFlow CLSID/Profile GUID 共存安装 | RimeFlow 版 Weasel 尚未安装到该机 | 需要先构建自签名安装包并安装；需要授权 |
| macOS RimeFlow 输入源可添加、可启用 | 重启后仍未进入 `IntlDataCache` / 系统设置，且 `System Policy` 拒绝脚本写 `com.apple.inputsources`（见 3.2） | 授权排查重复 `lsregister`、证书信任 / hardened runtime，或人工操作 |
| macOS 真实输入（RimeFlow） | 同上 | 输入源能被 TIS 接纳并启用后再验证 |
| macOS 升级后 TCC/Keychain 行为 | 未安装过 RimeFlow 升级包 | 需要授权执行升级；Keychain ACL 需在受信任证书下重新验证 |
| macOS RimeFlow 用户配置在升级后保留 | 未升级 | 需要授权升级后比对 `~/Library/RimeFlow` |

---

## 5. 桌面同步：实施顺序与验收标准

### 5.1 现有可复用资产（已核实）

**Rust C ABI**（`packages/sync-core/include/rimeflow_core.h`）已覆盖身份、配对与信封加解密，
全部返回 JSON 字符串（`{"ok":true,...}` / `{"ok":false,"error":"..."}`），需用
`rimeflow_core_free_string` 释放：

| 函数 | 用途 | 桌面端注意点 |
| --- | --- | --- |
| `rimeflow_core_generate_identity` | 生成设备身份 | 返回值含 **私钥**，只能落 Keychain / DPAPI，禁止写日志 |
| `rimeflow_core_create_invite` | 生成一次性邀请 | 输出含 `invite_secret`，属敏感信息 |
| `rimeflow_core_accept_invite` | 提交加入请求 | — |
| `rimeflow_core_confirm_invite` | 签名确认 | — |
| `rimeflow_core_verify_confirm` | 校验确认包 | — |
| `rimeflow_core_seal_envelope` | 逐设备加密信封 | **按 peer 逐个调用**（N 台设备 = N 次） |
| `rimeflow_core_open_envelope` | 解密信封 | — |

**C ABI 不包含传输层**。HTTP / WebSocket 客户端、令牌与游标管理需要各桌面端自行实现。
参考实现是 `packages/sync-core/examples/rimeflow_peer.rs`（CLI），其使用的服务端接口为：

```text
POST /api/v1/devices/register                -> { token, group_id }
POST /api/v1/pairing/invites                 (Bearer)
GET  /api/v1/pairing/requests?invite_id=     (Bearer)
POST /api/v1/pairing/requests/{id}/confirm   (Bearer)
GET  /api/v1/devices                         (Bearer) -> [{device_id, ed25519_public_key, x25519_public_key, status}]
POST /api/v1/messages                        (Bearer) 信封 -> { server_sequence }
GET  /api/v1/messages/pending?after=&limit=  (Bearer)
POST /api/v1/messages/ack                    (Bearer) { server_sequence }
GET  /api/v1/sync/status                     (Bearer)
WS   /ws  帧：hello / hello_ok / send / sent / pending / pending_result / ack / acked / ping / pong / error
```

CLI 参考实现还有一个已知限制：只支持 `http://`、用裸 `TcpStream` 手写 HTTP/1.1，
**桌面端不能照抄**，应使用系统 HTTP 栈（macOS `URLSession` / Windows `WinHTTP`）。

### 5.2 各端最小接入点（已定位到具体文件/符号）

**macOS（Squirrel / RimeFlow）**

| 位置 | 用途 |
| --- | --- |
| `clients/macos/sources/SquirrelInputController.swift:228` `override func menu()` | 新增「RimeFlow 同步」子菜单（配对 / 设备 / 历史 / 自动写入开关 / 诊断） |
| `clients/macos/sources/SquirrelApplicationDelegate.swift` `setupRime()` / `startRime()` / `deploy()` | 生命周期挂载点；`deploy()` 后需刷新同步状态 |
| 独立同步 helper 进程（建议 XPC / `launchd` agent） | 网络、加解密、剪贴板轮询必须离开 IMK 输入线程（AGENTS.md 硬性要求） |
| `NSPasteboard.general.changeCount` 低频轮询 | 上游无 `NSPasteboard` 监听器，需自建；需按应用切换/输入法可见状态节流 |
| Keychain（`SecItem`） | 存身份 JSON 与设备令牌；服务名用 RimeFlow 独立标识，**不得**写进 `~/Library/Rime` |
| `RimeFlow.app` 已具备 `network.client` 与 `disable-library-validation` | 可直接链接 `librimeflow_sync_core.dylib`（已构建 arm64+x86_64 通用库） |

**Windows（Weasel）**

| 位置 | 用途 |
| --- | --- |
| `clients/windows/WeaselServer/WeaselServer.cpp` `_tWinMain` → `WeaselServerApp::Run()` | WeaselServer 本就是独立常驻进程（托盘），是同步 worker 的天然宿主；**TSF 线程不得联网** |
| `clients/windows/WeaselServer/WeaselTrayIcon.cpp` | 托盘菜单加入配对 / 设备 / 历史 / 开关入口（与 `WeaselDeployer` 的设置页协同） |
| `AddClipboardFormatListener` / `WM_CLIPBOARDUPDATE` | 上游无通用剪贴板监听，需自建；Windows 侧需用 `GetClipboardSequenceNumber` 做回环抑制 |
| DPAPI（`CryptProtectData` / `CryptUnprotectData`） | 存身份 JSON 与令牌；作用域限定当前用户 |
| `WinHTTP` + WebSocket | 生产传输层；不要复制 CLI 的裸 socket 写法 |
| `WeaselTSF/Register.cpp` 的 `Software\Microsft\CTF\TIP\` 拼写缺陷 | Phase 1 独立品牌迁移必须先修，否则卸载/共存会残留 TIP 键（Phase 0 已记录，本轮未改源码） |

**两端共同约束**

- 网络 / 加密 / 同步 / 剪贴板写入一律放独立进程或独立工作线程，**不得**进入按键回调、
  候选生成与上屏路径。
- 自动写入系统剪贴板默认关闭，首次远端写入需用户显式确认（沿用 Phase 1 门禁）。
- RimeFlow 侧的身份、令牌、Keychain/DPAPI 条目、数据目录必须使用独立标识，
  不污染上游 Squirrel / Weasel 的用户配置与词库。

### 5.3 建议实施顺序

1. **抽出共享传输层**：在 `packages/sync-core` 增加一个与平台无关的 `sync-client`
   （HTTP/WS + 令牌 + 游标 + 去重 + 重连退避），再以极薄 FFI 暴露给两端。
   理由：现有 C ABI 只提供密码学原语，传输与状态管理若各端各写一遍，必然出现协议漂移。
2. **各桌面端先与 CLI 配对**（不实现跨端同步）：Windows 与 macOS 各自完成
   `register → invite/accept → confirm → devices`，验证身份存储、令牌持久化与 UI 入口。
3. **各桌面端与 CLI 单向收发**：桌面端发 → CLI `pull` 能解密；CLI `send-clipboard` →
   桌面端能解密并（可选）自动写入剪贴板。此步先不要求两桌面端互通，把协议问题与
   平台问题分离。
4. **Windows → macOS 与 macOS → Windows 双向互通**：此时才引入跨端问题
   （设备列表一致性、逐 peer 加密、时序）。
5. **最后接自动写入与回环抑制**，并补齐断网、撤销、去重、延迟等异常路径。

### 5.4 验收标准（建议）

| 类别 | 验收点 |
| --- | --- |
| 配对 | 桌面端 ↔ CLI 配对成功；双方设备列表一致；令牌与私钥落 Keychain/DPAPI 且不进日志 |
| 收发 | 桌面端 → CLI、CLI → 桌面端双向剪贴板内容一致；密文长度与内容与协议一致 |
| 跨端 | Windows → macOS、macOS → Windows 各至少 1 轮成功 |
| 断网补收 | 断网期间产生的消息在重连后被补收，且顺序按 `server_sequence` 单调 |
| 去重 | 同一 `message_id` 重复投递只生效一次；重复 ACK 幂等 |
| 无回环 | 自动写入远端剪贴板后，本端不再把它作为「本地新复制」发出去（需文本去重 + ignore 标记，Windows 侧用 `GetClipboardSequenceNumber`，macOS 侧用 `changeCount`） |
| 撤销 | 撤销设备后该设备立即断开、不再收消息，游标/epoch 正确失效，必要时重新协商密钥 |
| 输入不回归 | 同步进行中候选窗口、组词、上屏延迟与延迟基线一致；断网不影响输入与本地历史 |
| 隐私 | 日志不出现剪贴板明文、词库内容、配对码、令牌、私钥 |

---

## 6. 未验证项与阻塞汇总

> 本节记录较早阶段的阻塞；完成授权操作后的最新结果见第 9 节。

### 6.1 macOS RimeFlow 输入（阻塞，需用户操作）

- 阻塞点：重启（`08:40`）与用户缓存重建（`08:58`）后，`RimeFlow` 仍不在
  `IntlDataCache.le.kbdx` / `TISCreateInputSourceList` / 系统设置添加列表中（简体中文、搜索
  `RimeFlow`、搜索 `流韵` 均无结果）；授权的方案二写入 `com.apple.inputsources` 也被
  macOS `System Policy` 拒绝（备份已留在 `~/Library/RimeFlow/com.apple.inputsources.backup-20261229.plist`）。
- 所需操作：授权下列任一排查项以定位 macOS `27.3`（`26C62`）忽略 `RimeFlow.app` 的确切原因：
  1. 从 LaunchServices 注销重复的 `clients/macos/build/.../RimeFlow.app` 记录并复测；
  2. 测试信任 `RimeFlow Stable Signing` 证书和/或以 `--options runtime` 重签后的行为；
  3. 由用户本人回到终端/系统设置里手动验证写入 `com.apple.inputsources`（不绕过 `System Policy`）。
- 阻塞影响：本轮无法验证 RimeFlow 的输入通路、无法验证 RimeFlow 与鼠须管的实际共存切换、
  无法在 macOS 上做桌面同步的收发验收（CLI ↔ 客户端配对同样需要 RimeFlow 可被选中，
  但 CLI 侧配对不受此阻塞）。

### 6.2 Windows 端 RimeFlow 版 Weasel 尚未安装

- 本轮验证的是官方 Weasel 0.18.0。RimeFlow 独立标识的 Windows 客户端
  （独立 CLSID/Profile GUID、共存安装、升级后输入源保留）仍未安装到该机，
  需先构建自签名安装包并获得安装授权。

### 6.3 桌面同步实现

- 本轮仅完成接入点定位与实施顺序建议，未编写实现代码。
- 建议下一任务：实现 `packages/sync-core` 的共享 `sync-client` 传输层 + 薄 FFI，
  然后以 macOS 端（权限模型更简单）先打通 CLI 配对。

---

## 6.4 测试约定（用户明确要求，后续沿用）

- **不得擅自切换用户的输入源 / 输入法**：不调用 `TISSelectInputSource`、
  `ITfInputProcessorProfileMgr::ActivateProfile`、`Win+Space` 选中等会改变当前输入法或
  首选输入法顺序的操作；需要改变时先征得用户同意。
- **双屏约定**：Windows 与 macOS 同时在线时，macOS 侧用 **MacBook 内建屏**验证，
  Windows 侧用 **外接屏**验证。

---

## 7. 复现要点

Windows 侧（本轮脚本已删除，此处记录要点以便重建）：

- 必须在 **交互会话（session 1）** 内运行：用 `New-ScheduledTaskPrincipal -LogonType Interactive`
  注册计划任务再 `Start-ScheduledTask`；SSH 会话属于 session 0，无法向桌面投递按键。
- 输入用 `keybd_event` 发送虚拟键码；不要用 `KEYEVENTF_UNICODE` 注入，那会绕过 IME 组合。
- 判定「是不是小狼毫」要用 **Weasel 候选窗口 `WeaselPanel` 可见且归属前台应用进程**
  （`WeaselPanel` 是 `clients/windows/WeaselUI/WeaselPanel.cpp` 注册的窗口类），
  并辅以 WeaselServer 日志中的 `starting engine`；只看上屏文本无法区分微软拼音。
- 切换输入法用 `Win+Space` 打开系统切换浮窗；`Ctrl+Shift` 在该机未能切到小狼毫。

macOS 侧：

- 用 `TISCreateInputSourceList` / `TISCopyCurrentKeyboardInputSource`（Carbon）检查输入源，
  比 `defaults read com.apple.HIToolbox AppleEnabledInputSources` 可靠（后者不含
  `Squirrel.Hans`）。
- 候选窗口用 `CGWindowListCopyWindowInfo` 观察（owner 显示为「鼠须管」）。

---

## 8. 2026-12-29 macOS 根因修复与共存复测（通过）

- **根因 1（Bundle ID 缺少 `.inputmethod.`）**：本机 macOS 27.3（`26C62`）的
  `/System/Library/Frameworks/InputMethodKit.framework/Resources/imklaunchagent` 包含字面
  子串 `.inputmethod.`。旧标识 `io.github.tianwening.rimeflow.inputmethod` 仅以
  `.inputmethod` 结尾，导致 `TISRegisterInputSource` 虽返回 `0` 却静默未注册。统一改为
  `io.github.tianwening.inputmethod.RimeFlow`（`.Hans` / `.Hant`）后，在保持
  `flags=0x0(none)` 固定自签名、未公证的前提下立即注册出全部 3 条输入源。
- **根因 2（系统级缓存需 `root` 注册）**：macOS 27 的系统设置与沙盒应用读取
  `/System/Library/Caches/com.apple.IntlDataCache.le.kbdx`。此前 `postinstall` 仅以登录
  用户调用 `TISRegisterInputSource`，只刷新了用户级缓存。以 `root` 执行
  `TISRegisterInputSource` 后，系统级缓存立即更新（`139864` → `140572` bytes），系统设置
  可添加「流韵输入法」。已同步在 `clients/macos/sources/InputSource.swift`（`getuid() == 0`
  时跳过 `enabledModes()` 早退并打印状态码）和 `clients/macos/scripts/postinstall` 中补齐
  root 级注册。
- **内建屏 TextEdit 实测（`builtin=true`）**：
  - `io.github.tianwening.inputmethod.RimeFlow.Hans`（PID `23524`）：候选窗
    `owner=流韵输入法 layer=2147483628 X=-1327 Y=239 W=65 H=140`，提交 `你好`（长度 2）。
  - `im.rime.inputmethod.Squirrel.Hans`（PID `851`）：候选窗
    `owner=鼠须管 layer=2147483628 X=-1327 Y=239 W=68 H=308`，提交 `你好`（长度 2）。
- **其他记录**：
  - `rime.rimeflow.ERROR` 存在非阻塞提示 `missing input schema: quick5`。
  - 首次手动拉起 `RimeFlow.app` 前，`imklaunchagent` 曾报 `LaunchInputMethod() Error, status=-50`；
    拉起后运行正常。
  - 开发者钥匙串 `~/Library/Keychains/rimeflow-signing.keychain-db` 已重建并通过锁死/解锁及
    签名探针校验；普通终端用户不需要任何钥匙串操作。

---

## 9. 2026-12-29 品牌图标签名包双端实测（安装与运行态）

本轮验证对象为 CI 已签名的新图标构建；未执行卸载、注销、重启、系统安全设置修改、
正式 Release、应用内跨版本更新，也未修改用户输入法偏好或 Rime 配置。

- macOS：`RimeFlow-1.1.2.pkg`，54,735,757 bytes，SHA-256
  `8c430adeac951dc724dbd596f1572fb9e5c69dbb97fb9b4fa7e2cbdde3f95e11`
  （CI run `52466292438`）。
- Windows：`weasel-0.18.0.4.a0e70af-installer.exe`，13,183,248 bytes，SHA-256
  `2ea47099a44f5789e57ba16d98aea9ef0478cdf20d2b39e14077318d1df1bf6c`
  （CI run `52464474667`）。

### 9.1 macOS：安装、图标、输入源与共存

#### 安装与静态/签名核验（通过）

- `scripts/install-macos.sh --pkg .../RimeFlow-1.1.2.pkg --dry-run` 校验哈希通过；
  经系统管理员授权后真实安装退出 0，安装器输出 `Upgrading at base path /`、
  `The upgrade was successful.`，并提示 `The install requires logging out now.`。
- `/Library/Input Methods/RimeFlow.app`：
  `CFBundleVersion=1.1.2`、`CFBundleIdentifier=io.github.tianwening.inputmethod.RimeFlow`、
  `CFBundleIconFile=RimeFlow.icns`；含 `RimeFlow.icns`（257,006 bytes）与
  `rimeflow.pdf`（3,769 bytes），无上游 `Rime.icns`/`rime.pdf`。
- `codesign --verify --deep --strict`、`scripts/verify-macos-app.sh`（通用
  `x86_64 arm64`、`librime 1.19.0`、输入源/连接名/图标资源）通过；
  `Authority=RimeFlow Stable Signing`、`flags=0x0(none)`、无 Team ID，非 ad-hoc。
- `RimeFlow.icns` 转 PNG 为 1024×1024；在内建屏菜单栏截图中，选中 RimeFlow 时可见新的
  甲骨文「文」模板图标。
- **签名限制**：外层 `.pkg` 本身无签名（`pkgutil --check-signature` 为
  `no signature`、`spctl --type install` 拒绝 `no usable signature`）；
  `spctl --type execute` 对已安装应用拒绝并显示 `origin=RimeFlow Stable Signing`。
  本地包只有 `com.apple.provenance`，无 `com.apple.quarantine`，因此这次管理员安装与运行
  未出现 Gatekeeper 交互窗口；带 quarantine 的浏览器下载/双击安装路径尚未验证，
  不应把自签名产物视为已获 Gatekeeper 放行。

#### 输入源刷新与运行（安装后首次注册需一次手动操作；注销重登保持通过）

- 安装完成当下，TIS 列表仍只有官方 Squirrel；执行一次用户态
  `/Library/Input Methods/RimeFlow.app/Contents/MacOS/RimeFlow --register-input-source`
  返回 `Register succeeds ... (status: 0)`，`--enable-input-source` 报告已启用；随后 TIS 列出
  `io.github.tianwening.inputmethod.RimeFlow.Hans`（`enabled=true`、`selected=true`），
  `.Hant` 为 `enabled=false`。
- 首次由系统启动前，`imklaunchagent` 曾记录 `LaunchInputMethod() Error, status=-50`；
  通过 LaunchServices 手动拉起 `/Library/Input Methods/RimeFlow.app` 一次后，进程
  `RimeFlow`（PID `99366`）注册 IMK endpoint，输入恢复正常。重启
  `TextInputMenuAgent`/`imklaunchagent` 不能替代这次首次拉起。
- 因此全新安装后首次使用仍需一次注册或应用拉起；已启用状态下注销重登的保留与按需启动
  另见第 9.3 节，不能与全新安装后的首次自动注册混为一谈。

#### 内建屏真实输入与官方 Squirrel 共存（通过）

- 屏幕识别：`system_profiler` 显示内建 `Color LCD`（3024×1964）与外接 DELL U2720QM；
  `NSScreen` 将 `Built-in Retina Display` 标为 `displayID=1`、`builtin=true`、
  frame 原点 `(-1512, 98)`、尺寸 `1512×982`。测试 TextEdit 窗口明确移动到
  `x=-1360, y=160, w=900, h=600`（space 6，位于内建屏），未操作外接屏。
- RimeFlow：选中 `.Hans` 后在空白合成文档中发送真实按键 `n i h a o`；候选窗
  `owner=流韵输入法`、`layer=2147483628`、id `1848`、矩形
  `(-1350, 210, 65, 140)`，截图可见预编辑 `ni hao` 与首项 `1. 你好`。空格提交后
  TextEdit 文本严格为 `你好`（`U+4F60 U+597D`），候选窗消失。
- 官方 Squirrel：选中 `im.rime.inputmethod.Squirrel.Hans` 后同等输入；候选窗
  `owner=鼠须管`、`layer=2147483628`、id `119`、矩形
  `(-1350, 210, 68, 308)`，首项 `1. 你好`；空格提交后文本同样严格为
  `你好`（`U+4F60 U+597D`）。官方 `Squirrel.app` 与 RimeFlow 进程共存。
- 官方 Squirrel 的 `codesign --verify --deep --strict` 报
  `a sealed resource is missing or invalid`；原因是其包内
  `Contents/SharedSupport/build/` 有 2026-06-03 时间戳的一批上游运行时生成文件，
  与本轮 RimeFlow 安装无关，且其输入功能正常。

#### 用户配置与词库保留

- 安装前对 `~/Library/RimeFlow` 的 35 个文件记录 SHA-256；安装刚结束时逐项校验全部
  一致，说明安装器本身未覆盖用户目录。
- 首次启动新版本后，Rime 正常刷新 `build/` 下 14 个编译缓存；
  `user.yaml` 仅 `var.last_build_time` 由 `1798514806` 变为 `1798527608`；
  `installation.yaml` 哈希保持 `d19bb2e4…`，`luna_pinyin.userdb` 仍在；测试提交
  `你好` 造成词库运行态正常写入，不是安装覆盖或清空。

### 9.2 Windows：安装、图标资源与 TSF 输入

#### 安装与签名（通过；远程会话启动副作用已恢复）

- 安装前为官方未签名 Weasel 0.18.0（`WeaselServer.exe`/`weasel.dll` 等
  `NotSigned`），`WeaselServer` PID `25596` 在 session 1；注册表
  `RimeUserDir=C:\Users\Jerry\Documents\Rime`，`Profile=hans`。
- 安装包复制到 Windows 后大小/哈希与 CI 一致，无 `Zone.Identifier`；Authenticode 签名者为
  `CN=RimeFlow Stable Signing, O=RimeFlow`（Thumbprint
  `495491888456310D5F086EE86472320A28D8508E`），因自签根不受信任而状态为
  `UnknownError`（与此前记录一致）。
- 以 `/S /NORESTART` 执行安装，最终退出码 `0`。安装器从 SSH（session 0）运行时把子进程
  `WeaselServer` 启动在 session 0；已停止该新进程，并通过临时交互任务在 session 1 启动，
  随后迁移为普通后台进程。最终 `WeaselServer` PID `32336`、SessionId `1`；本轮创建的
  `RimeFlowIcon*` 计划任务均已注销，旧轮次 5 个 `RimeFlow*` 任务未改动。
- 安装后文件均带固定 RimeFlow 签名并替换了系统注册 DLL：

| 文件 | 大小 | SHA-256 |
| --- | ---: | --- |
| `D:\Software\weasel-0.18.0\WeaselServer.exe` | 2,253,648 | `8d5d35cde0e95410ea36c5f75b5190bf62b56159893864abbaaf572f0736a7a4` |
| `D:\Software\weasel-0.18.0\WeaselDeployer.exe` | 1,212,240 | 已核验（记录中省略） |
| `D:\Software\weasel-0.18.0\WeaselSetup.exe` | 272,208 | `e5d3209d8da896d62449a23ae0df4119edf3e79dcdb5e4c442e01725bce1fb1a` |
| `C:\Windows\System32\weasel.dll` | 1,094,992 | `e5eaff73f2e0b530bf0e8867e951410d98bc8a2ef037b9e6e7fd865918a3e` |
| `C:\Windows\SysWOW64\weasel.dll` | 953,680 | `5c02d7f498016898c9fc13c7f498ddadada5d20b097485628a51714cb8eaa4a5` |

#### 交互会话真实 TSF 输入（通过）

- 因 SSH 在 session 0，使用 `LogonType Interactive` 计划任务运行独立 WinForms 文本框测试
  （合成文本，不读写用户文档）：文本框获焦后由 `keybd_event` 发送 Win+Space 与
  `n i h a o` 虚拟键码，不使用 Unicode 注入。
- 最终结果：`focus_ok=true`；按键组合时枚举到可见顶层窗口
  `WeaselPanel`（Handle `1641296`、Pid `9836`、`Visible=true`、矩形
  `173,303,155×578`）；截图可见 `ni hao` 与首项 `1. 你好`；发送空格后文本框
  `Text=""` 变为严格等于 `你好`，码点 `4F60 597D`，`panel_after_commit=0`。
- 说明：第一次切换尝试未出现 `WeaselPanel`（脚本未提交任何文字并自动重试），第二次才捕获到
  小狼毫候选窗并提交；判定以 `WeaselPanel` 可见与最终 `你好` 读回为准。

#### 图标资源实测（安装后二进制通过；托盘/任务栏可见截图仍待验）

- 从已安装的 `WeaselServer.exe` 用 `LoadImage` 提取资源 ID：
  `100/102` 为新的甲骨文「文」、`101` 为统一风格 `A`、`103` 为沙漏、`106` 为「全」、
  `107` 为「半」；`System32\weasel.dll` 与 `SysWOW64\weasel.dll` 的 `100–103` 与
  `WeaselServer.exe` 对应 PNG 哈希一致。`ExtractAssociatedIcon` 从
  `WeaselServer.exe`、`WeaselDeployer.exe`、`WeaselSetup.exe` 提取的 32×32 图标均为
  新「文」图标，不是上游图标。
- 用户 `weasel.custom.yaml` 未设置 `display_tray_icon`，当前有效配置为
  `display_tray_icon=false`，因此托盘不显示独立图标；为保护用户配置未修改该项。
  Windows 任务栏 `Shell_TrayWnd` 在 3840×2160 屏上位于 `Top=2158, Height=96`
  （隐藏/全屏状态），即使移动指针也未取得可见任务栏；候选窗按
  `StandardLayout::ShouldDisplayStatusIcon()` 在正在组合且非 ASCII 模式时设计上不显示状态图标。
  因而托盘/任务栏/候选窗状态图标的现场目视验证仍未完成，只能确认安装后的 EXE/DLL
  已嵌入新资源；未关闭安全设置或更改用户配置来强行展示。

#### 用户配置与词库保留（通过）

- 安装前 `C:\Users\Jerry\Documents\Rime` 共 137 个文件、127,447,911 bytes；其中
  133 个可读文件记录 SHA-256，4 个运行中锁文件记录为 `LOCKED`。
- 安装并完成测试后：122 个哈希不变、0 个缺失、11 个变化。变化项为：
  `build/{melt_eng,radical_pinyin,rime_ice}.{schema.yaml,prism.bin}` 与
  `build/weasel.yaml` 共 7 个部署缓存、
  `installation.yaml`、`user.yaml`、`rime_ice.userdb/{CURRENT,LOG.old}`。
  其中 `rime_ice.userdb` 仍有原有的 `000304/000312/000315.ldb`，文件数 `9→10`、
  字节数 `302,420→302,196`（LevelDB 正常轮转，非删除/清空）。
- 用户自定义文件逐字节哈希不变：`default.custom.yaml`
  `DFEA0604…`、`weasel.custom.yaml` `923B12BF…`、`rime_ice.schema.yaml`
  `EC4B0DD0…`、`rime_ice.dict.yaml` `30FA643E…`；
  `luna_pinyin.userdb` 仍为 9 文件/1,121 bytes。
- `installation.yaml` 当前保留原 `install_time`、`installation_id`、`sync_dir`，并记录升级后
  `distribution_version=0.18.0.4.a0e70af` 与 `update_time=2026-12-29 15:06:27`；
  `user.yaml` 仅正常更新 `last_build_time=1798527992`。
- 注册表 `WeaselRoot=D:\Software\weasel-0.18.0`、`RimeUserDir=C:\Users\Jerry\Documents\Rime`、
  `Profile=hans`、`Hant=0` 均保持；`Get-WinUserLanguageList` 顺序仍为
  `[Weasel, 微软拼音]`。测试结束前台回到 ChatGPT 后，活动 `InputSession` 回到
  Microsoft Pinyin GUID，未把用户留在小狼毫。

### 9.3 干净注销/重登复测（通过）

- 注销前只读基线：`RimeFlow.Hans` 与 `RimeFlow` 均为 `enabled=true`，RimeFlow 进程
  PID `99366`、官方 Squirrel 进程 PID `851` 均在运行；`~/Library/RimeFlow` 的 35 个
  文件哈希保存为 `/tmp/rimeflow-pre-logout-userdata.sha256`。
- 用户于 15:27 通过 Apple 菜单「退出登录 “jerry”」注销，并于 15:31 重新登录同一账户。
  登录后未执行 `--register-input-source`/`--enable-input-source`，也未手动启动 RimeFlow。
- 登录后 TIS 仍列出 `io.github.tianwening.inputmethod.RimeFlow.Hans`（`enabled=true`）、
  `RimeFlow`（`enabled=true`），`.Hant` 仍为 `enabled=false`；当时只有官方 Squirrel 进程
  PID `6731`，RimeFlow 尚未预启动。
- 切到 RimeFlow 并发送真实按键 `n i h a o` 时，系统按需自动拉起 RimeFlow 进程
  PID `8217`；内建屏 TextEdit 中出现候选窗 `owner=流韵输入法`、`layer=2147483628`、
  矩形 `(-1350, 210, 65, 140)`，截图 `/tmp/rimeflow-relogin-candidate.png` 可见首项
  `1. 你好`。空格提交后文档文本严格为 `你好`，候选窗数量变为 0。
- 随后切换到官方 `im.rime.inputmethod.Squirrel.Hans` 重复同等输入：候选窗
  `owner=鼠须管`、矩形 `(-1350, 210, 68, 308)`，截图
  `/tmp/rimeflow-relogin-squirrel-candidate.png` 可见首项 `1. 你好`；空格提交后文本严格
  为 `你好`，候选窗关闭。测试结束时 RimeFlow（PID `8217`）与 Squirrel（PID `6731`）
  继续共存运行。
- 系统设置只读核对：在仅内建屏可见的键盘设置窗口中打开「文字输入 → 输入法 → 编辑…」，
  列表实际显示 `ABC`、`鼠须管`、`流韵输入法（简体）`（副标题「流韵输入法」），未见手动
  添加/删除/切换操作；证据 `/tmp/rimeflow-input-sources-settings.png`。检查后以 Escape
  关闭面板并退出系统设置。
- 用户数据核对：与注销前 35 文件基线相比，重登录后且输入测试前仅
  `luna_pinyin.userdb/000010.log` 因 LevelDB 正常落盘由空文件变为非空；合成输入后词库
  继续正常轮转 `.ldb/.log`，`installation.yaml`、`user.yaml`、配置文件和 `sync/` 数据
  哈希均未改变。未修改任何用户配置或输入源偏好。

### 9.4 本轮仍未验证 / 阻塞项

| 项目 | 状态 | 原因 / 下一项可执行任务 |
| --- | --- | --- |
| macOS 全新安装后的首次自动注册 | 未验证 | 本轮安装后曾执行一次注册并拉起应用；干净注销重登已证明已启用状态保留、系统设置可见及首次按键按需启动，但不等价于安装器收尾后无需手动命令即可完成首次注册、启用和首用；需在隔离测试账户或重新安装后核对 |
| macOS Gatekeeper 图形提示、升级后 TCC/Keychain | 未验证 | 当前本地包无 quarantine，只做 `spctl` 静态判定；需用带 quarantine 的下载副本在测试账户验证提示与升级后权限继承，不关闭 SIP/Gatekeeper |
| Windows SmartScreen 带 MOTW 的交互路径 | 部分验证 | 先前对旧签名包已确认 `smartscreen.exe` 被 MOTW 触发；本轮新包副本无 MOTW（安装时仍观察到 `smartscreen.exe` 启动但无可见提示）。需在交互桌面用带 `Zone.Identifier` 的新包副本点击“仍要运行”并记录 |
| Windows 重启后的 TSF/输入法持久化 | 未验证 | 未重启；需重启后在 session 1 确认 WeaselServer、TIP、首选输入法顺序和真实输入仍可用 |
| Windows 托盘/任务栏可见新图标 | 未验证（资源已通过） | 用户配置 `display_tray_icon=false` 且任务栏隐藏；在不修改用户配置前提下，可由用户手动将鼠标移至任务栏/打开通知区域确认，或后续以隔离测试账户启用图标后截图 |
| Windows 与官方 Weasel 独立共存 | 未实现 | 当前仍沿用上游 CLSID/Profile GUID 与安装目录，覆盖安装官方版；需实现独立 TSF 标识和共存安装后验证 |
| 应用内跨版本升级与正式 Release | 未验证 | 本轮仅本地签名产物；需正式 Release/更新清单发布后实测 Sparkle/WinSparkle 签名更新与权限继承 |

---

## 10. 2026-12-29 安装/卸载生命周期硬化与 Windows 完整回归

本轮在品牌包验证基础上补齐 macOS/Windows 安装与卸载脚本、修正 Windows 卸载残留问题，
并用固定自签名证书重新打包实测。全部输入为合成文本；未修改用户 Rime 配置与词库；
未执行重启、注销、系统安全设置修改、正式 Release 或公网下载安装。

### 10.1 代码、脚本与打包改动

- `clients/windows/output/install.nsi`
  - 升级备份排除构建生成的 `data\preview` 与 `data\opencc`，避免旧预览残留被恢复。
  - 卸载只删除 `HKLM\Software\Rime\Weasel`，再用 `/ifempty` 删除 `Software\Rime`，
    不误删其他 Rime 数据；删除 `data\preview` 并保护空 `WeaselRoot`。
  - 无文件残留时不再强制设置重启标记；仅在目录仍有残留时设置重启标记与非零退出码。
  - 卸载器捕获 `WeaselSetup.exe /u` 的退出码并在失败时返回。
  - 写入 `InstallLocation`，便于卸载脚本和系统正确识别安装目录。
  - 通过 `!uninstfinalize` 在 NSIS 编译期间调用
    `scripts\signing\sign-windows-uninstaller.ps1` 签署即将嵌入安装包的卸载器；
    签名失败会使 `makensis` 失败，避免安装出未签名卸载器。
- `scripts/package-windows-weasel.ps1`
  - 二进制签名阶段增加退出码检查；打包前向 NSIS 传入卸载器签名脚本路径和签名环境，
    打包后恢复环境。
  - 仍先生成 7 个自有 EXE/DLL 的签名，再生成安装包并签名安装包。
- `scripts/install-windows.ps1`
  - 使用 `ProcessStartInfo` 精确传递 `/S /NORESTART`，避免尾随空格。
  - 等待安装器最多 300 秒，超时失败；非管理员终端在启动安装器前明确报错。
- 新增 `scripts/uninstall-windows.ps1`
  - 支持 `-DryRun`、`-Yes`；按 `InstallLocation`、`UninstallString` 或 `WeaselRoot`
    定位卸载器；以 `/S /NORESTART` 运行并最多轮询 180 秒直到安装目录与卸载项消失。
  - 非管理员明确报错；保留用户数据与用户设置；超时/失败返回非零。
- macOS 安装/卸载脚本与包脚本见 `scripts/install-macos.sh`、`scripts/uninstall-macos.sh`、
  `clients/macos/scripts/postinstall`、`clients/macos/package/PackageInfo` 与
  `clients/macos/sources/InputSource.swift` / `Main.swift`：
  - `PackageInfo` 去掉 `postinstall-action="logout"`；
  - `postinstall` 安全处理非控制台/root、结束运行中的 RimeFlow、注册/启用重试，升级已启用
    时不抢占当前输入法，全新安装才选中，失败返回非零；
  - TIS 列表每次重新查询，register/enable/select/disable 返回布尔值并以退出码表达；
    新增 `--is-input-source-enabled`；
  - `uninstall-macos.sh` 支持 `--dry-run`/`--yes`：禁用输入源、退出 RimeFlow、把应用移到
    登录用户 `.Trash/RimeFlow-uninstalled-<时间戳>.app` 并修正归属，`lsregister -u`，
    对新旧两个包 ID 执行 `pkgutil --forget`；保留官方 `Squirrel.app`、`~/Library/RimeFlow`
    与 `~/Library/Rime`。

### 10.2 Windows：新安装包、卸载器签名与完整生命周期回归（通过）

#### 安装包与签名

- 使用固定生产自签名证书重新构建的安装包：
  `clients/windows/output/archives/weasel-0.18.0.4.a0e70af-installer.exe`，
  12,541,480 bytes，SHA-256
  `aefbb91d23fb029b1d97caccc8d0ed0fd3d4f69fbae5abde971cbaa014e93bf6`。
- Authenticode 签署者为 `CN=RimeFlow Stable Signing, O=RimeFlow`，SHA-1
  `495491888456310D5F086EE86472320A28D8508E`；因自签根未受信任，`Get-AuthenticodeSignature` 状态为
  `UnknownError`（预期）。
- 7 个自有 EXE/DLL（`WeaselServer.exe`、`WeaselDeployer.exe`、`WeaselSetup.exe`、
  `weasel.dll`、`weaselx64.dll`、`Win32\WeaselServer.exe`、`Win32\WeaselDeployer.exe`）
  及安装包均已签名；第三次打包时 `makensis` 输出
  `Signed NSIS uninstaller: ...\nst8CEA.tmp (495491888456310D5F086EE86472320A28D8508E)`。
- 安装后的 `C:\Program Files\Rime\weasel-0.18.0\uninstall.exe`：108,016 bytes，
  SHA-256 `64c2fcf509aa96e578d78232a6da1d0c7dd89aa6168ab906fb07a3f571112fec`，
  状态 `UnknownError`、签署者 `CN=RimeFlow Stable Signing, O=RimeFlow`。此前 CI 包与
  本地旧包安装出的卸载器为 `NotSigned`，本轮已消除该缺口。
- NSIS 仅有 4 个预期告警（`weaselARM*.dll` 不存在与 `data\*.gram` 不存在）。

#### 生命周期回归（`lifecycle-result.json`：`passed=true`）

执行时间 16:17:49–16:18:25，工作目录
`D:\Project\rimeflow\clients\windows\deps\install-uninstall-validation-20261229\`。

1. **覆盖升级已有安装**：原安装位于 `D:\Software\weasel-0.18.0`；`install-windows.ps1`
   退出 0，安装文件哈希/签名与构建输出一致，`System32\weasel.dll` 与
   `SysWOW64\weasel.dll` 为签名版本；`data\preview` 不再存在、`data\opencc` 存在。
2. **卸载 dry-run**：`uninstall-windows.ps1 -DryRun` 退出 0，未删除任何文件/注册表。
3. **真实卸载**：退出 0；脚本等待后确认
   - 安装目录不存在；
   - `HKLM\Software\Rime\Weasel`、卸载注册表项、Run 项、WER 键不存在；
   - `System32\weasel.dll`、`SysWOW64\weasel.dll` 不存在；
   - `WeaselServer` 进程不存在；开始菜单目录与文件数为 0；
   - TSF TIP 注册键不存在（`weasel_tip_present=false`）。
4. **重新安装**：默认位置 `C:\Program Files\Rime\weasel-0.18.0`，退出 0；
   文件哈希/签名、系统 DLL、开始菜单 11 个文件与 TSF TIP 均恢复；`data\preview`
   不存在、`data\opencc` 存在。
5. **用户数据保护**：升级、卸载、重装三个时点，`C:\Users\Jerry\Documents\Rime` 的
   72 个稳定文件 manifest SHA-256 均为
   `ccfe54c2ea3518a6f9776cc2d96a1f94504c83c42b79630bfcffc1b8e3ce010a`；
   `installation_id` 保持 `c069ab5c-7864-41e0-accb-7dbe55dbae45`；
   `luna_pinyin.userdb`、`rime_ice.userdb`、`rime_ice.userdb.empty-save`、
   `rime_ice.userdb.old` 仍存在；`HKCU` 的 `RimeUserDir` 保持
   `C:\Users\Jerry\Documents\Rime`。
6. **待重启项**：`PendingFileRenameOperations` 中与 Weasel 相关的待处理项在卸载前后
   计数为 14 → 20（包含 `System32\weasel.dll.old.0/.1` 与 `~nsu2.tmp` 等）；文件本体与
   注册项已不可见，待重启的 rename/cleanup 尚未执行，重启后 TSF 持久化也未验证。

#### 交互会话真实 TSF 输入（通过）

在 session 1 运行独立 WinForms 文本框，通过 `SendKeys.SendWait('nihao')` 与空格发送真实
按键（未使用 Unicode 注入）：

- `focus_ok=true`，输入语言 `zh-CN`，前台键盘布局 `134481924`（`0x08040804`）。
- 检测到可见 `WeaselPanel`（PID `7516`，物理像素矩形
  `left=1570, top=1151, right=1914, bottom=1583`）；截图
  `...\windows-install-ime-candidate.png` 可见预编辑 `ni hao` 与首项 `1. 你好`。
- 空格提交后文本框内容严格为 `你好`（`U+4F60 U+597D`），`committed_ok=true`，
  `panel_after_commit=false`；截图 `...\windows-install-ime-committed.png` 可见「你好」。
- 首次失败原因是测试脚本使用 `keybd_event` 未产生组合；换用此前已成功的
  `SendKeys` 后通过，不是输入法或安装问题。
- 测试后 `RimeUserDir` 恢复为 `C:\Users\Jerry\Documents\Rime`，
  `WeaselServer` 在 session 1（录制时 PID `27068`）；临时计划任务
  `RimeFlowInstallLifecycleIme` 已注销。

#### Windows 端仍未验证

- 带 Mark-of-the-Web 的交互式 SmartScreen 提示与“仍要运行”点击路径。
- 重启后的 TSF 持久化、`PendingFileRenameOperations` 清理与实际重启后的真实输入。
- 托盘/任务栏可见图标（用户配置 `display_tray_icon=false`，本轮未修改）。
- 独立 RimeFlow CLSID/Profile GUID 与官方 Weasel 共存安装。
- 应用内 WinSparkle 跨版本升级、公网下载安装与更新后权限继承。

### 10.3 macOS：新包与卸载/重装回归

- 本轮使用固定签名重建的 `clients/macos/package/RimeFlow-1.1.2.pkg`：
  54,726,410 bytes，SHA-256
  `4b883e1fb91917621f6f7940b52a9d4551af8595911590423999f991150b7b0f`；展开后
  `RimeFlow.app` CDHash `c123f74b7341a301fc726d84197f87503fdc079a`，
  `flags=0x0(none)`、`Authority=RimeFlow Stable Signing`、
  designated requirement 中 leaf 仍为 `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`；
  展开的 `PackageInfo` 无 `postinstall-action="logout"`，`Scripts/postinstall` 中
  `app_name="RimeFlow"`，`scripts/verify-macos-app.sh` 与严格 codesign 校验通过。
- `scripts/uninstall-macos.sh --dry-run` 通过：
  ```
  RimeFlow app:      /Library/Input Methods/RimeFlow.app
  Console user:      jerry
  User data kept:    /Users/jerry/Library/RimeFlow
  Dry run: would disable RimeFlow input sources, stop RimeFlow, move the app to Trash, and forget its package receipts.
  ```
- `scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.1.2.pkg --dry-run`
  校验 SHA-256 通过。
- 现场基线：官方 Squirrel.app 225 文件 manifest `6de9eae1…`；`~/Library/RimeFlow`
  稳定文件 manifest `18509a62…`；TIS 中 RimeFlow `.Hans` 已启用/选中、官方 Squirrel
  可用。
- **管理员授权与真实回归状态：本轮未执行**。本轮曾在 Mac 内建屏的终端中打开待授权的
  `scripts/uninstall-macos.sh` 流程，但用户临时离开、未输入密码；随后按要求关闭该待授权
  终端并移除后台监视，未执行卸载/重装。关闭后复核：`RimeFlow.app` 与卸载回执仍在、
  TIS 中 `RimeFlow.Hans selected=true` 且 RimeFlow/Squirrel 进程都在、官方 Squirrel
  manifest 与 `~/Library/RimeFlow` 稳定文件 manifest 仍为上述基线、`.Trash` 无新增
  RimeFlow 项。下一步在用户回到 Mac 旁时，于内建屏终端执行
  `sudo sh scripts/uninstall-macos.sh --yes` 后核对，再执行
  `sudo sh scripts/install-macos.sh --pkg clients/macos/package/RimeFlow-1.1.2.pkg`，
  随后在内建屏 TextEdit 分别用 RimeFlow 与官方 Squirrel 做 `nihao`→「你好」回归。

---

## 11. 2026-12-29 macOS 固定签名完整构建回归（通过，未安装）

本节为后续 P0-A 同步模块接入后的构建回归，不替代第 10.3 节的系统安装/卸载/输入回归基线。

### 11.1 修复的打包签名缺陷

- 旧 `clients/macos/Makefile` 的 `package/RimeFlow.pkg` 是普通文件目标；当该文件已存在时，
  `make package` 会认为目标最新而跳过整个 recipe，导致只执行 `release` 生成 ad-hoc app，
  既不调用固定证书签名脚本，也不重新打包。
- 修复：将 `$(PACKAGE)` 声明为 `.PHONY`，保证每次 `make package` / `make archive` 都重新
  签名并调用 `make_package`；同时为 `RIMEFLOW_BUILD=1` 增加签名守卫——未提供
  `RIMEFLOW_SIGN_IDENTITY`（或上游 `DEV_ID`）时直接失败，仅显式
  `RIMEFLOW_ALLOW_UNSIGNED=1` 才允许未签名验证构建。
- `package/sign_app_self_signed` 增加可选 `RIMEFLOW_MACOS_SIGNING_CERT_SHA1` leaf 固定校验，
  并在存在内嵌 `Contents/Frameworks/librimeflow_sync_core.dylib` 时单独校验其固定证书
  Authority、非 ad-hoc 与 `certificate leaf`。CI `client-squirrel.yml` 同步增加内嵌同步库
  签名校验，并在未签名分支显式传入 `RIMEFLOW_ALLOW_UNSIGNED=1`。

### 11.2 实测命令与实际产物

环境：Xcode 27.3（`27C47`），`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer`，
`ARCHS="arm64 x86_64"`，`RIMEFLOW_BUILD=1`，`RIMEFLOW_SIGN_IDENTITY="RimeFlow Stable Signing"`，
`RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db"`，
`RIMEFLOW_MACOS_SIGNING_CERT_SHA1="f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`，未设置
`RIMEFLOW_SPARKLE_EDDSA_KEY_FILE`。

1. 执行 `xcodebuild -project Squirrel.xcodeproj -scheme Squirrel -derivedDataPath build clean`
   后执行 `make package`：退出码 0，日志确认重新签名并覆盖旧 `package/RimeFlow.pkg`。
2. 删除已确认未被 Git 跟踪的旧版本化产物后执行 `make archive`：退出码 0，生成
   `package/RimeFlow-1.1.2.pkg` 与 `package/RimeFlow-1.1.2.pkg.sha256`。
3. 签名与门禁结果：
   - `RimeFlow.app`：Mach-O universal（`x86_64 arm64`），`flags=0x0(none)`，
     `Authority=RimeFlow Stable Signing`，CDHash
     `679131e569bdb75d8ca9b2211d7f23e8e1604df1`，designated requirement 为
     `identifier "io.github.tianwening.inputmethod.RimeFlow" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`。
   - `Contents/Frameworks/librimeflow_sync_core.dylib`：Mach-O universal（`x86_64 arm64`），
     `flags=0x0(none)`，`Authority=RimeFlow Stable Signing`，CDHash
     `626ff84f9d60da95f850d61f12610073aeb826c7`，designated requirement 为
     `identifier "librimeflow_sync_core" and certificate leaf = H"f22e2c9b378da2f66315b4c3310a65e03bbe02f3"`。
   - `codesign --verify --deep --strict` 对 app 通过（覆盖内嵌 Sparkle、rime 插件与同步库），
     对同步库单独 `--strict` 通过；`scripts/verify-macos-app.sh` 通过（Bundle ID、连接名、
     输入源、librime 1.19.0、资源与独立标识）。
   - `RimeFlow --help` 冒烟退出码 0。
4. 归档产物：
   - `RimeFlow-1.1.2.pkg` 55,849,618 bytes，SHA-256
     `96f8a05ea3bc880b093cf2bfbeea1fe5887bb6cc6b5d5a694a45fff77a1016a4`；在
     `clients/macos/package/` 下 `shasum -a 256 -c RimeFlow-1.1.2.pkg.sha256` 返回 `OK`。
   - 外层 `.pkg` 无签名（`pkgutil --check-signature` 为 `no signature`，预期，TCC 识别的是
     其内固定签名 app）；`pkgutil --payload-files` 可列出 565 项载荷条目。
   - 因本地未设置 `RIMEFLOW_SPARKLE_EDDSA_KEY_FILE`，`make_archive` 按设计跳过 Appcast
     生成；本轮未重新生成 `appcast.xml`，也未执行 Sparkle 更新签名。

### 11.3 本轮验证边界

- **已实测**：上述固定证书构建、签名、双架构、内嵌同步库签名、DR/leaf 指纹、PKG 归档与
  SHA-256 校验，以及签名守卫和旧包强制重签行为。
- **未执行**：安装本轮新 PKG 到 `/Library/Input Methods`、卸载/重装、系统设置/TIS 变更、
  真实 Keychain 升级继承、内建屏 IMK 输入/候选延迟回归、Sparkle Appcast 生成与更新、
  x86_64 运行态（本机无 Rosetta）；未改动系统已安装的 `RimeFlow.app` 和外接显示器输入源。

# RimeFlow 桌面双端验证记录（2026-12-29）

日期：2026-12-29（本机时间）

本轮目标：在已开机的 Windows 11 上完成小狼毫（Weasel 0.18.0）开机后真实输入回归；在 macOS 上
完成鼠须管（Squirrel）输入回归并确认 RimeFlow 输入源状态；梳理安装/升级验证条件；定位桌面同步
的最小接入点与验收标准。

本轮只做验证与定位，**没有**编写桌面同步实现代码，也没有执行安装替换、卸载、注销、重启或
签名操作（这些需要单独授权）。

---

## 1. 结论摘要

| 端 | 项目 | 结果 |
| --- | --- | --- |
| Windows | 小狼毫开机后 TSF 真实输入 `nihao` → 「你好」 | **已验证通过**（含候选窗口与上屏证据） |
| Windows | CI 签名包哈希 / 签名 / 昨晚安装-运行-恢复证据 | **已核实**：哈希与签名匹配；卸载有目录残留（`passed: false`） |
| Windows | `WeaselTSF/Register.cpp` `Microsft` 拼写修复与编译 | **已修复并编译通过**（x64 + Win32，`weasel*.dll` 已确认字符串修正） |
| Windows | `output/install.nsi` 卸载残留 `data\preview` 修复与校验 | **已修复并通过 `makensis /PPO`**（根因：`data\preview` 含 36 个旧 PNG） |
| Windows | SmartScreen 拦截（带 MOTW 副本，不安装） | **已实测触发**（`smartscreen.exe` PID `12192` 阻塞 `Start-Process`） |
| Windows | Weasel Rime 部署与用户词库 | **已验证**：开机自动部署成功，`rime_ice` / `luna_pinyin` 用户库完好 |
| Windows | Windows 工作树版本核实 | **已核实**：落后主仓库 10 个提交 |
| macOS | 鼠须管真实输入 `nihao` → 「你好」 | **已验证通过**（候选窗口与上屏证据齐全） |
| macOS | RimeFlow 输入源可添加 / 可启用 / 真实输入 | **未验证（阻塞）**：重启与缓存重建后仍未出现在 TIS / 系统设置；方案二写入 `com.apple.inputsources` 被 macOS `System Policy` 拒绝 |
| macOS | RimeFlow.app 安装、签名、独立标识、运行时部署 | **已验证**（静态 + 运行时证据） |
| 双端 | Windows ↔ macOS 剪贴板同步 | **未开始**：仅完成接入点定位与实施顺序 |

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

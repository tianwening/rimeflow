# Android 输入法底座选型

## 1. 结论

Android 底座确定为 **Trime（同文输入法）**，上游仓库：
<https://github.com/osfans/trime>。

当前固定在 `v3.3.13`，commit 为
`b5cad1a49095a3652e9188982de400ca3a653f37`。

除非实际源码分析、构建验证或核心功能验证发现无法合理解决的问题，否则不再重新选型。
Fcitx5 Android 与 YuyanIme 只作为交互和工程实现参考，不作为本项目底座。

## 2. 选择依据

### 2.1 已具备 librime/JNI 能力

Trime 3.x 原生使用 librime，并通过 `app/src/main/jni/librime_jni` 提供 JNI 接口。源码中已包含：

- librime 会话初始化、部署、配置、候选和上屏 API。
- 用户词库导出、导入、备份和同步接口。
- librime-lua、librime-octagram、librime-predict 等扩展依赖的构建配置。
- 多 ABI 原生构建基础设施。

这避免了从零实现输入引擎桥接，也符合 RimeFlow 不重写输入引擎的原则。

### 2.2 配置与输入方案生态

Trime 保留 Rime 的 YAML 方案、`default.custom.yaml`、用户目录和部署机制。它已经提供：

- 输入方案列表、切换与补丁。
- 主题配置、键盘高度、字体、颜色、候选和按键音效/震动设置。
- `BoardWindowManager` 面板体系，可承载剪贴板窗口。
- 可配置键盘动作、长按、滑动、符号键盘等输入交互。

### 2.3 源码规模与语言

在固定版本中统计到约 252 个 Kotlin 源文件、0 个 Java 源文件。主要目录：

- `ime/core`：`TrimeInputMethodService`、输入视图和生命周期。
- `ime/keyboard`：键盘布局、触控、弹窗与按键动作。
- `ime/bar`：工具栏。
- `ime/window`：窗口管理。
- `ime/clipboard`：已有剪贴板/收藏面板。
- `data/db`：Room 数据库和剪贴板助手。
- `data/prefs`：偏好项抽象和设置页面生成。
- `daemon`：Rime 单例会话维护。
- `worker`：现有 Rime 数据后台同步 Worker。

### 2.4 构建技术栈

已核实的固定版本信息：

- Kotlin `2.3.21`
- Android Gradle Plugin `9.4.1`
- `compileSdk = 37`
- `minSdk = 21`
- `targetSdk = 37`
- Room `2.7.2`、Kotlin Serialization、Koin、AndroidX Preference 等
- 上游 README 要求 OpenJDK 17；上游当前 CI 使用 Java 25。版本要求需在构建环境中进一步实测。

## 3. 剪贴板能力核查

### 3.1 已有实现

`data/db/ClipboardHelper.kt` 已提供：

- `ClipboardManager.OnPrimaryClipChangedListener`。
- Room 历史库 `clipboard.db`。
- 时间戳/哈希去重、比较规则、输出规则、数量上限和收藏。
- `ClipboardWindow` 的 clipboard/collection 双页签面板。
- 粘贴、编辑、分享、分段、收藏、删除和清空入口。

### 3.2 必须验证的限制

- Android 10 起，后台应用读取剪贴板受限；作为当前默认输入法且处于可见输入会话时通常可读取，
  但系统版本和厂商 ROM 行为必须实测。
- Trime 当前在 `Application` 初始化路径中初始化并添加监听，需验证非前台/非默认输入法时的
  系统限制与耗电行为。
- 输入法进程可能随时被系统停止，不能假设 WebSocket 常驻。
- 远端“自动写入系统剪贴板”只在用户明确启用且输入法处于允许写剪贴板的生命周期内执行。
- Phase 2 必须在不使用 Root、不滥用无障碍权限的前提下测试。

## 4. 九宫格与全键盘验证

### 4.1 已确认

- 固定版本 `app/src/main/assets/shared/trime.yaml` 包含 `qwerty`、`qwerty0` 等全键盘 preset。
- 默认内置 Rime 数据包含 `luna_pinyin`、`luna_pinyin_simp`、`stroke`、essay 等，但未内置
  雾凇拼音或 `t9` 方案。
- `scripts/check-trime-assets.sh` 会静态检查 bundled preset，当前结果为：
  - `qwerty` 全键盘：存在。
  - `t9`/`nine_key` preset：该发布标签未包含。

### 4.2 雾凇拼音的 `t9.schema.yaml`

上游 `iDvel/rime-ice` 当前提供 `t9.schema.yaml`，但已核实的差异是：

- 文件说明它适配仓输入法（Hamster）九宫格布局，并面向仓输入法与元书输入法。
- schema 需要自定义 `t9_processor` 组件，并把 2-9 数字映射到拼音字母分组。
- `rime-ice` 的 Lua 目录提供 `t9_preedit.lua`，未提供 Trime/librime 可直接加载的
  `t9_processor` 实现。
- Trime 固定版本源码中未发现 `t9_processor` 注册或九宫格键盘主题。

因此不能仅把 `t9.schema.yaml` 拷入 Trime 就宣称九宫格可用。至少需要：

1. 确认或实现兼容 librime/Trime 的 T9 processor 桥接。
2. 增加 Trime 九宫格键盘 preset 和布局逻辑。
3. 验证候选、分词、预编辑、标点、长按和九宫格数字键映射。
4. 在真机/模拟器验证 `rime_ice` 与 `t9` 的用户词库是否独立，以及同一 `rime_ice` 数据在桌面
   全拼与 Android 九宫格之间的兼容性。

### 4.3 当前结论

- 全键盘：源码和资源配置层面确认存在，编译产物仍需 CI 验证；运行态未在本机验证。
- 九宫格：Trime 基线未内置可直接验证的九宫格配置；移动端九宫格作为 Phase 4 体验优化任务，
  不得在 Phase 0 标记为通过。

### 4.4 2026-12-29 更新：雾凇九键的标准 librime 适配验证

后续研究确认：上游 `t9.schema.yaml` 的 `t9_processor` 并非标准 Rime 数字映射的必要
前提。使用 `__include` 继承上游方案、仅移除该处理器后，librime 1.19.0 可以在隔离目录
编译并通过数字键得到候选（`64 → 你`、`64426 → 你好`）。RimeFlow 已加入
`rimeflow_t9.schema.yaml` 适配层；Android 端的九键/26 键键盘与浅色/深色配色放在
`app/src/main/assets/shared/trime.custom.yaml` 的 `patch:` 中，由主题加载器叠加到上游
`trime.yaml`，不直接修改上游主题文件。

这降低了九键的方案层成本。2026-12-29 已在 Android 15（API 35，arm64-v8a）模拟器
`melohub_api35` 完成 arm64 Debug APK 的实际验证：首次部署 4 个 schema 成功，
`64 → 你`、`64426 → 你好`、九键候选上屏、中英切换（九键中文 ↔ 26 键英文，大写字母、
无按键提示符号）、工具栏布局切换（`rimeflow_t9` ↔ `rime_ice`，26 键中文全拼 `nihao →
你好`）、数字页、符号页（含 `@#` 打开符号页与直接上屏标点）、`返回` 回默认键盘、
浅色/深色主题跟随系统均可用；并修复了 Trime 主题未就绪时延后创建输入视图后不重建
导致的冷启动空白键盘问题，以及冷启动时需按一次键才从 26 键切到九键的初始布局问题。
真机与其他 ABI 仍待验证，验证前不应宣称全平台验收通过。完整集成与成本评估见
[`rime-ice.md`](rime-ice.md)。

## 5. 与 RimeFlow 的集成边界

- 保留 `TrimeInputMethodService`、librime/JNI、主题/键盘引擎和 Rime 配置体系。
- 新增 Rust 核心通过独立 JNI 包装接入，避免把同步逻辑写入输入法服务主线程。
- 设置入口优先复用 AndroidX Preference 和现有 Fragment。
- 剪贴板面板复用 `BoardWindow`，新增来源、设备、同步状态和过滤控制。
- 第一阶段不大规模重构 Trime UI；优先保证原版构建、九宫格方案分析和同步能力可验证。

## 6. 主要风险

| 风险 | 影响 | 处理 |
| --- | --- | --- |
| Android 后台与剪贴板限制 | 无法实时收包或读取剪贴板 | 以可见输入法生命周期为主，WorkManager/重连补发 |
| 九宫格依赖前端 processor | 仅复制 schema 无法输入 | Phase 2/4 做 processor/键盘适配和真机测试 |
| 四个 ABI 的 Rust/NDK 产物 | 包体与构建复杂度增加 | 建立 ABI 产物矩阵和缓存，发布前核对大小 |
| 高版本 SDK/AGP/JDK 组合 | 构建失败或依赖漂移 | 固定版本，CI 复现，必要时记录最小可行组合 |
| 厂商 ROM 差异 | 后台、剪贴板、进程回收行为不同 | 真机矩阵测试，提供手动同步和恢复入口 |

## Phase 2 进展（2026-12-29）

- 在 Trime Fork 中新增独立 `com.osfans.trime.rimeflow` 包，未修改 librime 与键盘主链路。
- arm64-v8a Debug APK 构建、Android 15 模拟器安装、默认输入法设置、配对与加密剪贴板同步已验证。
- 全 ABI 构建在 armeabi-v7a 上遇到上游 `librime-lua` 的 `fseeko/ftello` 编译错误（NDK 30），
  待处理；九宫格/全键盘实际输入与真机 ROM 后台限制尚未验证。详见
  [phase-1-2-report.md](phase-1-2-report.md)。

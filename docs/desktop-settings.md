# 行云笺桌面设置中心设计与实施说明

适用 macOS 与 Windows。本文记录已确认的界面方向、原生实现状态与验收范围，供开发与验收使用。
交互稿包含新增的自定义皮肤批量管理。设计参考图来自示例数据，原型中的「应用」、部署、
剪贴板、设备、托盘和皮肤删除均不代表真实客户端行为。

实现状态（2026-12-31）：macOS 与 Windows 已按本稿完成统一设置中心的功能实现；“外观与皮肤”
常用页与自定义皮肤弹窗已改为 macOS / Windows 共用的离线页面（`packages/settings-ui`，见第 8 节），
客户端保留原生回退。macOS 已通过未签名 Debug 构建和真实窗口截图验证，Windows 已通过可用工具链的
语法与工程文件校验，但尚未在 Windows 真机上使用 MSVC 编译、运行或截图。具体范围见第 7 节与第 8 节。

## 1. 界面与入口

两端共用一套信息架构、页面布局、组件状态、文案和操作流程。沿用各客户端原生窗口、系统菜单、
字体、按键及存储接口。可以共用的设计参数和行为用例维护一份。平台选择器和模拟桌面仅供演示，
不要在产品中加入平台切换，也不要把原型打进安装包。两端的本机配置独立，操作皮肤不触发跨设备删除。

| 入口 | 行为 |
| --- | --- |
| macOS 菜单栏现有 Logo | 点击打开菜单，选择「行云笺设置…」或直接选择下方功能 |
| Windows 现有托盘图标 | 右键提供相同入口，保留原有左键行为。开始菜单也能打开设置，尤其要覆盖隐藏托盘图标的情况 |
| 外观与皮肤、输入规则、词库管理 | 聚焦同一个设置窗口，直达对应页。外观直达常用设置 |
| 剪贴板历史、设备管理 | 直达「剪贴板」下对应标签，侧栏底部连接状态也可进入设备管理 |
| 重新部署、同步用户数据 | 保留原来的独立操作。其他已有菜单命令继续可达，避免重复打开窗口 |

不修改中文名、Logo、状态栏或托盘图标、Shift 切换浮层、输入源注册、候选窗绘制引擎。
这里的「输入规则」指按应用切换中英文，保留原来的方案选择及输入源管理入口。

### 视觉基准

- 设置窗口与 SayMint 保持一致：默认内容区 900 × 640 逻辑像素，最小 860 × 600，可自由拉伸；
  侧栏约 200，右侧内边距 32。页头和底部操作区固定，
  中间内容滚动。标题约 22，正文 13–14，辅助文字 12。优先使用系统字形和可访问字号。
- 浅色背景白色，侧栏 `#F6F7F9`，正文 `#191D29`，强调色 `#375EE2`，选中底色 `#EAF0FF`。
  深色背景 `#1C1E25`，侧栏 `#181A20`，卡片 `#22252E`，强调色 `#92ACFF`。
  用细分隔线、约 12 的圆角和留白组织设置，皮肤配色只影响样例和候选窗。
- 选择状态同时有勾选和颜色。窄窗口下双列改为单列，长列表滚动，底部按钮始终可达。
  支持键盘导航、焦点、读屏名称、三态复选框、深色模式和 Windows 显示缩放。

## 2. 外观与皮肤

[常用页与批量管理入口](assets/desktop-settings/appearance.png) ·
[文字与格式](assets/desktop-settings/type.png) · [边框与效果](assets/desktop-settings/effects.png)

常用页从上到下为跟随系统/浅色/深色、实时预览、皮肤色板、候选排列、每页候选数、候选字体和字号。
实时预览在横向和竖向下使用同样的高度，最多展示前 4 个候选。右上角的「放大预览」按当前字号和排列展示完整一页，
窗口空间不足时可在弹窗内滚动查看。弹窗只读。候选窗标题右侧打开「高级设置」，两层共用草稿。
切换分组、进入其他页面再返回时保留草稿。取消回到上次应用值，恢复默认先进入预览，应用成功后
更新已保存状态。失败保留草稿并提示原因。预览不应反复写 YAML 或重新部署。

| 高级分组 | 需要覆盖的控件 |
| --- | --- |
| 文字与格式 | 候选、序号、注解独立字号。Mac 支持候选字体、三种格式预设与自定义模板，保留 `[label]`、`[candidate]`、`[comment]` 和空格。Windows 支持三类独立字体、序号格式、标记文本、缩写长度、字体渲染 |
| 排列与间距 | 横向、竖向、候选数、候选行距或间距、编码间距。Windows 另含文字竖排、全屏、对齐、边距、高亮间距与水平/垂直内边距、基线、行距百分比、自动换向、竖直从右到左、竖排从左到右与换行 |
| 边框与效果 | 面板与选中圆角分开，边框宽度。Mac 有边框高度、不透明度、高亮阴影、半透明毛玻璃。Windows 有阴影半径及双轴偏移、最小/最大宽高 |
| 显示与行为 | 编码位置。Mac 有输入框预览候选词、翻页箭头、记忆尺寸、状态提示。Windows 有编码显示方式、悬停、滚轮翻页、点击截屏、托盘显示、英文提示跟随光标、增强定位及独立暗色主题 |

原生默认值、可选范围、单位和持久化键以客户端当前代码为准。先逐项建立旧控件到新入口的映射，
确认能读回并保存。未在截图展开的颜色、字段、菜单和异常提示仍需保留。
内置皮肤只读，可复制。自定义皮肤保留新建、复制、重命名、编辑、单删、打开主题目录等能力。
浅色和深色分别编辑，保留原有边框色、圆角、边框尺寸、字号、十六进制输入、系统取色和未知扩展字段。

## 3. 自定义皮肤批量删除

![批量选择三项的状态](assets/desktop-settings/skin-batch.png)

[查看确认弹窗与当前皮肤回退提示](assets/desktop-settings/skin-review.png)

1. 存在可管理的自定义皮肤时，在「复制当前皮肤」旁显示「批量管理」。即使当前选中内置皮肤也能打开。
   没有可管理项时隐藏入口，保留复制和新建。
2. 在弹窗中仅展示可删除的自定义皮肤。每项显示色板、名称、勾选框，标出「使用中」「预览中」或独立深色引用。
   一对浅色和深色方案按一个皮肤计数。点击行只改变勾选，不切换正在使用的皮肤。
3. 初始不选，显示「已选 0 / N」，禁用「删除所选」。全选支持未选、部分选中、全选三态。
   部分选中再点全选会补全，再点清空。完成、关闭或 Esc 退出管理，不产生删除操作。
4. 「删除所选」打开第二次确认，列出数量、完整名称和将发生的回退。重名时提供文件名或来源区分。
   键盘焦点默认在取消。取消、关闭或 Esc 回到管理弹窗，保留勾选。只有「确认删除」执行操作。
   单删共用同一套确认和校验。明确告知确认后立即生效，外观页的取消无法恢复已删除皮肤。
5. 删除已应用皮肤时回退到客户端内置默认皮肤。仅删除正在预览的皮肤时回到已应用皮肤。
   独立的深色引用被删除时改为跟随当前皮肤。未被删除的选择、其余外观草稿和无关配置保持不变。
   内置默认皮肤不可用且需要回退时，停止操作并说明原因。
6. 成功后刷新列表和预览，显示成功数量。全部删完仍能使用内置皮肤。部分失败时列明成功数、
   失败项及原因，保留失败项供重试，不要把失败当成成功。配置写入或重载失败时提示恢复方法。

### 原生实现约束

- 选择集使用稳定标识，不依赖列表位置、名称或色板。确认时重新读取目录并核实来源、标识、
  文件身份及引用。外部修改、同名替换、文件失效或权限变化时要求刷新，禁止把旧选择套用到新记录。
- 只允许操作客户端明确管理、能独立移除的用户皮肤。复用或强化现有校验，只处理用户主题目录内
  经逐项确认的普通文件。拒绝目录、越界路径、符号链接、重解析点、内置资源和第三方共享配置。
  多个方案共用一个文件时，不能因删除某条记录而删除其他方案。没有可靠归属时保留只读。
- 先校验回退和配置写入条件，保证不会留下悬空引用。按明确标识处理结果，成功项合并更新注册表和
  应用配置，每批至多触发一次必要重载。对写入失败、部分失败、恢复失败分别处理并重新读回。
  不调用通配符、递归清理或批量删除命令。开发测试只用内存模拟或隔离样本，遵守仓库文件操作规则。

## 4. 输入规则、词库管理和剪贴板

| 页面 | 原生交互要求 |
| --- | --- |
| [输入规则](assets/desktop-settings/rules.png) | 按应用切换总开关。其他应用默认模式可选跟随当前、中文或英文。搜索、添加、移除规则，逐应用选择中文或英文，手动切换后记住最后使用的模式。按平台稳定应用标识匹配。关闭保留规则，变更即时保存，有失败提示 |
| [词库管理](assets/desktop-settings/dictionaries.png) | 雾凇基础字词常开。可选项按来源、分类、单项三级展示，支持折叠、搜索、三态及已选数、体积、版本、来源与许可。父项作用于整组，搜索不改变操作范围。仅开一项不能自动导入其兄弟项 |
| [剪贴板历史](assets/desktop-settings/history.png) | 同步和自动写入分开，自动写入默认关闭。停用同步时禁用自动写入操作。支持按内容或来源搜索、手动复制、来源和时间、真实连接状态、重连与错误提示 |
| [设备管理](assets/desktop-settings/devices.png) | 区分本机，保留添加设备、展示或核对配对信息、通过链接加入、刷新、撤销其他设备及现有重置入口。撤销需确认，本机不可自撤销 |

词库目录取自受管资源，详见 [扩展词库边界](rime-dictionary-catalog.md) 和 [雾凇拼音](rime-ice.md)。
目前目录为雾凇 3 项、LufsX 16 项、水杉 6 项，默认关闭，数量与体积动态计算。使用随包版本，
不在切换时拉取上游。检查现有 Mac 受管文件保护，在 Windows 接入同等保护后才允许写入。
禁止覆盖用户手改配置及第三方方案。保持[用户词库同步](rime-dictionary-sync.md)、坚果云合并、
个人词频、短语和[剪贴板同步](clipboard-sync.md)原有语义。网络、部署和磁盘操作不能阻塞按键处理。

## 5. 接手顺序和验收

先看 [架构](architecture.md)、[开发流程](development-workflow.md)、仓库与子模块约定，再查工作树现状。
原生实现建议依次完成菜单与窗口路由、外观与皮肤及批量管理、输入规则、词库、剪贴板与设备。
每步对照两端现有功能，复用已有服务。下面是定位入口，不代表两端已具备相同后端能力。

| macOS，位于 `clients/macos/sources/` | Windows，位于 `clients/windows/` |
| --- | --- |
| `SquirrelInputController.swift`、`SquirrelApplicationDelegate.swift` | `WeaselServer/RimeFlowTrayMenu.h` 及菜单命令处理 |
| `RimeFlowThemeUI.swift`、`RimeFlowTheme.swift` 中的主题目录、`deleteTheme`、`deleteUserTheme` 和注册逻辑 | `WeaselDeployer/UIStyleSettingsDialog.cpp`、`include/WeaselStyleKeys.h`。先核查自定义方案存储和可管理范围 |
| `RimeFlowAppRulesUI.swift`、`RimeFlowAppRules.swift`、`RimeFlowDictionaryUI.swift`、`RimeFlowDictionary.swift` | `include/RimeFlowAppRules.h`。扩展词库页面及受管写入需按当前代码核实并补齐 |
| `RimeFlowSyncUI.swift`、`RimeFlowSyncManager.swift` | `WeaselServer/RimeFlowSyncDialogs.cpp`、`WeaselServer/RimeFlowSyncService.cpp` |

### 交付检查

- [ ] 两端菜单直达、窗口复用、关闭重开、键盘使用、浅深色、缩放和窄窗口通过。用户保留的旧命令仍可达。
- [ ] 对照旧控件逐项验证预览、取消、恢复默认、应用、重新打开和重载失败。两端平台独有设置互不覆盖。
- [ ] 验证 0、1、多项、全选、取消、Esc、同名、使用中、预览中、独立深色、全部删完再新建。
      模拟文件失效、链接、无权限、替换、部分失败和重载失败，检查内置资源、未选皮肤、非受管配置保持不变。
- [ ] 应用规则关闭再打开不丢失。词库单选、分类和全选的导入表准确，手改文件受保护，既有同步合并不受影响。
- [ ] 使用合成数据验证剪贴板与设备管理的空列表、断线、复制、自动写入、配对与撤销。不得记录敏感内容。
- [ ] 交付改动清单、旧功能映射、测试命令及结果、两端截图、未验证项。遵守 [开发流程](development-workflow.md)，
      未确认前不签名、打正式包、安装或替换系统客户端。

**当前验证范围**　详见第 7.4 节。macOS 的主题存储、批量删除和词库存储测试通过，并已有未签名
Debug App 的真实窗口截图；Windows 已完成源码与 MinGW 语法检查，尚未进行真机构建、运行和截图。
浏览器交互稿与真实客户端截图均不能代替 Windows 真机结果。

## 6. 给实现模型的提示词

```text
请在 RimeFlow 仓库中按 docs/desktop-settings.md 和 docs/assets/desktop-settings/ 的参考图，
实现行云笺 macOS 与 Windows 桌面设置中心。先读 AGENTS.md、子模块约定和开发流程，
检查工作树，保留已有改动。对照两端源码列出旧功能到新入口的映射，然后直接分步实现和测试。

两端共用一套布局、交互和文案，复用现有原生控件、存储与服务。完成菜单直达和窗口复用、
外观与皮肤（常用页、四组高级设置、实时预览）、输入规则、词库管理、剪贴板与设备管理。
保留原有高级选项和平台专属能力。不要引入原型的平台切换器、模拟桌面、示例数据或固定状态。

重点按第 3 节实现自定义皮肤批量管理，覆盖全选三态、二次确认、取消保留选择、使用中与深色
引用回退、异常及部分失败。只处理明确选中且可验证归属的自定义皮肤。测试使用内存模拟或
隔离样本，严禁操作真实用户文件，遵守仓库删除限制。不要修改品牌图标、Shift 浮层、
librime、同步协议、用户词库或坚果云合并逻辑。

按第 5 节逐项验收。提供改动文件、功能映射、实际执行的测试及结果、两端截图和未验证项。
某平台无法实测时写清原因，继续完成其他可验证部分。未经确认不打正式包、不签名、不安装、
不替换系统客户端、不提交或推送。
```

## 7. 实现状态与功能对应清单（2026-12-31）

### 7.1 总体状态

| 范围 | 已实现 | 已验证 | 未验证 |
| --- | --- | --- | --- |
| macOS | 统一设置窗口、五个入口路由、外观与皮肤（共享离线页面承载常用页与自定义皮肤弹窗，四组高级设置保留原生；实时预览、配色编辑、批量删除）、输入规则、词库管理、剪贴板与设备管理 | 未签名 arm64 Debug 构建成功（含共享页面 bundle 复制与锁校验）；主题存储与批量删除测试通过；词库存储测试通过；共享包 10 项测试与产物校验通过；真实 Debug App 五张页面截图 | 管理员安装后的真实菜单栏/候选窗交互、系统重启持久化、长时间运行的设备网络与剪贴板同步、WKWebView 内共享页的真机点击回归（共享页面交互已在浏览器 mock 中验证） |
| Windows | 统一设置窗口、托盘/开始菜单/命令行路由、外观与皮肤（共享离线页面承载常用页与自定义皮肤弹窗，高级设置保留原生并含旧对话框全部样式键与字体键）、输入规则、词库管理（含受管写入与手工文件保护）、剪贴板与设备管理 | 9 个页面源码文件（含新增 `RimeFlowSettingsWebView.cpp`、`RimeFlowSettingsSharedBridge.cpp`）通过 MinGW `-fsyntax-only`；`WeaselServer.vcxproj` 与 `.filters` XML 解析通过；共享包测试/构建/锁校验通过；WebView2 SDK pin JSON 校验通过 | MSVC/xmake 完整编译链接与 WebView2 头文件编译、PowerShell 准备脚本真实执行、Windows 真机 WebView2 Runtime 初始化与共享页交互、托盘与开始菜单直达、DPI/深色标题栏/键盘与输入法焦点、设备网络与词库部署、皮肤批量删除的真实文件操作 |

### 7.2 入口与旧功能映射

| 平台 | 原入口或原功能 | 新入口与行为 |
| --- | --- | --- |
| macOS | 菜单栏「行云笺设置…」、原 `RimeFlowThemeUI`「外观与皮肤」 | 统一设置窗口「外观与皮肤」；保留常用页、高级设置、配色编辑、实时预览、恢复默认、取消/应用和主题目录 |
| macOS | 原 `RimeFlowAppRulesUI`「按应用输入规则」 | 统一设置窗口「输入规则」；复用 `RimeFlowAppRules.swift` 的规则存储与匹配逻辑 |
| macOS | 原 `RimeFlowDictionaryUI`「词库管理」 | 统一设置窗口「词库管理」；复用 `RimeFlowDictionary.swift` 的目录解析、受管覆盖与保护逻辑 |
| macOS | 原「剪贴板历史」「设备管理」及同步菜单 | 统一设置窗口「剪贴板」的历史记录/设备管理两个标签；同步子菜单新增「剪贴板历史」入口；保留「部署」「同步用户数据」等原命令 |
| macOS | 侧栏底部连接状态 | 点击进入设备管理标签 |
| Windows | 原 `WeaselDeployer` 的 `UIStyleSettingsDialog`（样式键、字体设置、配色方案编辑） | 统一设置窗口「外观与皮肤」；常用页与四组高级设置覆盖原 39 个 `WeaselStyleKeys.h` 样式键及 6 个字体键，配色字段编辑保留在自定义皮肤内 |
| Windows | 原 `/apprules` 独立应用规则入口 | 统一设置窗口「输入规则」；复用 `RimeFlowAppRules.h`，托盘与同步子菜单旧命令 ID 继续兼容 |
| Windows | 原独立词库管理入口 `/dict` | 统一设置窗口「词库管理」；旧托盘「用户词典管理」和开始菜单快捷方式仍可达 |
| Windows | 原同步中心、`/sync` 与剪贴板/设备对话框 | 统一设置窗口「剪贴板」历史记录/设备标签；原同步菜单的添加设备、通过链接加入、同步开关、自动写入开关、重连、重新部署保持独立可达 |
| Windows | 托盘图标 | 右键菜单顶部新增「行云笺设置…」「外观与皮肤」「输入规则」「词库管理」「剪贴板历史」「设备管理」；原「输入法设定/设置」重复项被顶部统一入口替代；左键/双击默认行为保留 |
| Windows | 开始菜单「设置」快捷方式 | 指向 `RimeFlowServer.exe /settings`，覆盖隐藏托盘图标的场景 |
| Windows | 命令行 | `/settings`、`/settings/appearance`、`/settings/rules`、`/settings/dictionaries`、`/settings/clipboard`、`/settings/devices`；已有服务器运行时通过 IPC 转发，不重启服务，未运行时先记录待打开路由 |

### 7.3 高级设置四组对应关系

macOS 高级设置沿用 `RimeFlowStylePreferences` 与 Rime 用户配置，字段范围按客户端原生限制校验；
Windows 高级设置沿用 `WeaselStyleKeys.h` 的键名，数值与开关最终写入 `weasel.custom.yaml`，
每页候选数写入 `default.custom.yaml` 的 `page_size`，独立暗色主题写入 `style/color_scheme_dark`。

| 分组 | macOS 控件 | Windows 控件与持久化键 |
| --- | --- | --- |
| 文字与格式 | 候选字体、候选字号、序号字号、注解字号；三个格式预设（`1 词`、`1. 词`、`1 词 注`）与自定义模板，支持 `[label]`、`[candidate]`、`[comment]` 与空格 | 候选/序号/注解三类独立字体与字号（`style/font_face`、`style/font_point`、`style/label_font_face`、`style/label_font_point`、`style/comment_font_face`、`style/comment_font_point`）；序号格式 `style/label_format`；标记文本 `style/mark_text`；候选缩写长度 `style/candidate_abbreviate_length`；字体渲染 `style/antialias_mode` |
| 排列与间距 | 候选排列（横向/竖向）、每页候选数、候选行距、编码间距 | 布局方向 `style/layout/type`（含文字竖排与全屏组合值，并同步清理旧 `style/fullscreen`、`style/vertical_text`、`style/text_orientation`）；对齐方式 `style/layout/align_type`；每页候选数；左右边距 `style/layout/margin_x`；上下边距 `margin_y`；编码与候选间距 `spacing`；候选间距 `candidate_spacing`；高亮间距 `hilite_spacing`；高亮水平/垂直内边距 `hilite_padding_x`/`hilite_padding_y`；基线 `baseline`；行距百分比 `linespacing`；竖直自动换向 `vertical_auto_reverse`；竖排从左到右 `vertical_text_left_to_right`；竖排自动换行 `vertical_text_with_wrap`；竖直从右到左 `vertical_right_to_left` |
| 边框与效果 | 面板圆角、选中圆角、边框宽度、边框高度、面板不透明度、高亮阴影、半透明毛玻璃 | 面板圆角 `style/layout/corner_radius`；选中圆角 `hilited_corner_radius`；边框宽度 `border`；阴影半径 `shadow_radius`；阴影水平/垂直偏移 `shadow_offset_x`/`shadow_offset_y`；最小/最大宽度 `min_width`/`max_width`；最小/最大高度 `min_height`/`max_height` |
| 显示与行为 | 编码显示位置、输入框预览候选词、翻页箭头、记忆候选窗尺寸、状态提示 | 编码显示方式 `style/preedit_type`；内联编码 `style/inline_preedit`；悬停效果 `style/hover_type`；滚轮翻页 `style/paging_on_scroll`；点击截屏 `style/click_to_capture`；显示托盘图标 `style/display_tray_icon`；英文提示跟随光标 `style/ascii_tip_follow_cursor`；增强定位 `style/enhanced_position`；独立暗色主题 `style/color_scheme_dark` 与浅深配色字段编辑 |

旧 `UIStyleSettingsDialog` 的 39 个 `style/*` 键（含 `style/color_scheme`、`style/color_scheme_dark`）
均已在新界面中覆盖；其中 `style/layout/type` 的六种旧枚举值（含竖排/全屏组合）原样保留。
Windows 新实现的受管词库写入只修改带管理头与 SHA-256 摘要的 `rime_ice.dict.yaml`，
检测到手工维护内容、符号链接/重解析点、未知条目或摘要不匹配时停止自动写入并保留原文件。

### 7.4 已执行验证与未验证项

已执行：

- `bash clients/macos/scripts/verify-theme-store.sh`：内置皮肤只读、用户主题隔离、未知字段保留、配置清理、
  批量删除的全选/部分选中/使用中回退/预览中/独立深色引用/同名校验/失效与权限变化/部分失败/
  配置写入失败/重新加载失败/删完后新建等检查全部通过（`ALL THEME STORE CHECKS PASSED`）。
- `bash clients/macos/scripts/verify-dictionary-store.sh`：目录 schema v2、三组 25 项词库层级、
  总开关/分类开关/单项选择、版本迁移、手工词库保护与摘要校验全部通过。
- macOS 未签名 arm64 Debug 构建成功，并从真实 Debug App 获取页面截图：
  `clients/macos/build/verification/appearance.png`、`rules.png`、`dictionaries.png`、
  `clipboard.png`、`devices.png`。
- Windows 使用 `x86_64-w64-mingw32-g++ -std=c++17 -fsyntax-only` 检查通过：
  `WeaselServer/RimeFlowSettingsTheme.cpp`、`RimeFlowAppearanceSession.cpp`、
  `RimeFlowSettingsWindow.cpp`、`RimeFlowSettingsAppearance.cpp`、`RimeFlowSettingsRules.cpp`、
  `RimeFlowSettingsDictionaries.cpp`、`RimeFlowSettingsClipboard.cpp`、以及新增的
  `RimeFlowSettingsWebView.cpp`、`RimeFlowSettingsSharedBridge.cpp`。
- `python3` 解析 `WeaselServer/WeaselServer.vcxproj` 与 `WeaselServer.vcxproj.filters` 均通过；
  `node scripts/verify-pins.mjs` 输出 `All Phase 0 submodule pins are consistent.`；
  `git diff --check` 退出码为 0。
- `cd packages/settings-ui && npm test && npm run build && npm run verify`：10 项测试通过，
  产物 `dist/v1/index.html`（93395 字节，SHA-256 `ffe2b2a638b221804dd178c78fc2c11c34eedf0ccadc8e7ec8c1eac47eea5d9f`）；
  `node packages/settings-ui/scripts/verify-lock.mjs clients/macos/RimeFlowSettingsUI.lock.json clients/windows/RimeFlowSettingsUI.lock.json`
  两个锁文件校验通过。浏览器 mock 验证横向、竖向预览的首个候选均带 `is-selected` 高亮，
  「时间」「事件」注解均为 `shi'jian`；放大预览弹窗无输入控件，默认 7 项、竖向 9 项 28 px
  和横向 9 项 28 px 均无内部溢出或滚动条，超出展示空间时以「另有 N 个」收束。
- 共享设置页交互修复轮：`npm test`（10 项）与 `npm run verify` 通过，两个客户端锁文件同步到
  当前产物；mock 浏览器在 1280×720、900×600、620×720、900×460 下复核：字号下拉完整显示，
  窗口缩放后实时预览重新收束或展开，竖向默认 7 项全部显示（9 项 28 px 时以「另有 N 个」收束），
  矮窗口自定义弹窗正文滚动且底部按钮可见，编辑未应用皮肤后切回已应用皮肤不再误报「待应用」，
  恢复默认清除未应用状态，选中皮肤后焦点保留并支持方向键，色值可输入十六进制，
  读取失败时禁用控件并显示「重试」。
- 共享设置页交互修复后完成 macOS arm64 Release 构建与固定签名打包：产物
  `clients/macos/package/RimeFlow-arm64.pkg`（74,339,475 字节，SHA-256
  `2900216ddc02c5649aea4a7c9aa520006fba70cf038816ab2e445c37ba030dac`，覆盖此前 73,404,840
  字节的旧包），包内 `Resources/settings-ui/v1/index.html` 与当前 `dist/v1` 逐字节一致、锁文件校验通过；
  `scripts/verify-macos-app.sh`、`codesign --verify --deep --strict`（Authority=`RimeFlow Stable Signing`，
  leaf `f22e2c9b378da2f66315b4c3310a65e03bbe02f3`）、`shasum -a 256 -c`、`scripts/install-macos.sh --dry-run` 均通过，
  `RimeFlow --help` 启动冒烟正常。本轮未执行安装，系统内 `/Library/Input Methods/RimeFlow.app` 仍是
  当日 07:29 安装的上一版，等待用户自行安装验证。

未验证（当前开发机为 macOS arm64，没有 MSVC/ATL、Windows、Wine 或 Windows 桌面环境）：

- Windows 的 MSVC/xmake 完整构建与链接、NSIS 安装包内容、RimeFlowSyncCore DLL 联调；
- Windows 的 WebView2 宿主：`WebView2Loader.dll` 运行时加载、Evergreen Runtime 初始化、
  WebView2 消息往返、共享页与原生高级设置切换、WebView2 SDK 下载/校验 PowerShell 脚本的真实执行；
- Windows 真机上的托盘菜单与开始菜单直达、窗口复用、键盘 Tab/Enter/Esc、输入法组合态搜索、
  DPI 缩放、深色标题栏与控件绘制；
- Windows 上对真实用户配置的样式读写、批量皮肤删除、词库部署、设备网络与配对撤销、剪贴板同步；
- macOS 管理员安装后的真实系统菜单栏、候选窗与重启持久化（本次只验证了未签名 Debug App 与存储测试）。

以上未验证项不得在交付说明中表述为已通过；正式打包、安装、签名、提交或推送均需等待用户明确确认。

## 8. 公共外观设置页（macOS / Windows 共用）

两端「外观与皮肤」常用页与自定义皮肤弹窗使用同一套离线页面，源码位于 `packages/settings-ui/`，
通过内嵌 WebView 承载；两端只负责数据读写、系统能力和原生高级设置：

| 项目 | 位置 / 说明 |
| --- | --- |
| 共享源码 | `packages/settings-ui/src/`（`domain.js`、`mock.js`、`bridge.js`、`app.js`、`styles.css`、`index.html`） |
| 构建产物 | `packages/settings-ui/dist/v1/index.html`、`manifest.json`（当前 `@rimeflow/settings-ui@0.1.0`，93395 字节，SHA-256 `ffe2b2a638b221804dd178c78fc2c11c34eedf0ccadc8e7ec8c1eac47eea5d9f`） |
| 固定锁文件 | `clients/macos/RimeFlowSettingsUI.lock.json`、`clients/windows/RimeFlowSettingsUI.lock.json` |
| 校验命令 | `npm test`、`npm run build`、`npm run verify`、`node scripts/verify-lock.mjs <锁文件…>` |
| macOS 宿主 | `sources/RimeFlowSharedSettingsUI.swift`：`WKWebView` + `WKScriptMessageHandler`，读取 bundle `Resources/settings-ui/v1` |
| Windows 宿主 | `WeaselServer/RimeFlowSettingsWebView.{h,cpp}`：WebView2，运行时从程序目录加载 `WebView2Loader.dll`，读取 `data\settings-ui\v1` |
| Windows 桥接 | `WeaselServer/RimeFlowSettingsSharedBridge.cpp`；`ThemeStore::CreateThemeFromEdits` 负责带编辑内容的新建自定义皮肤 |
| 原生回退 | 共享资源缺失、manifest/字节数/SHA-256 校验失败、WebView 不可用（macOS WebKit 初始化失败 / Windows 缺少 `WebView2Loader.dll` 或 Evergreen Runtime）或 `RIMEFLOW_BUILD=0` 时，继续使用原原生常用页与高级设置 |

共享页按 700–800 逻辑像素内容区设计：内容区宽 700 时皮肤与候选窗保持左右双栏，
宽度不超过 640 才切换单列；高度不超过 680 时压缩预览区与页边距，使 900 × 640 默认窗口下
皮肤列表和候选窗常用项首屏可见。

### 8.1 Bridge 协议

页面通过 `bridge.js` 与原生通信：JS → 原生发送 `{id, method, params}` JSON；原生返回
`{id, ok, result}` 或 `{id, ok: false, error}`（macOS 通过
`window.RimeFlowNative.respond(...)`，Windows 通过 `window.chrome.webview` 消息）；原生主动刷新时
发送 `{event: "refresh"}`。已实现的方法：

`getState`、`getDefaults`、`apply`、`createTheme`、`updateTheme`、`deleteTheme`、`manageThemes`、
`openFolder`、`openAdvanced`。

macOS 的 `openAdvanced` 返回原 `RimeFlowAppearanceSettingsPage`；Windows 进入原生高级设置页，
点击「返回常用设置」后重新显示共享页并发送刷新事件。原生桥接请求的超时窗口为 5 分钟，覆盖
确认弹窗、批量管理与重新部署等待。

### 8.2 Windows 映射与约束

- 主题列表来自 `ThemeStore::LoadCatalog()`；自定义皮肤通过 `CreateThemeFromEdits` /
  `SaveUserTheme` 写入用户主题目录，保留未知 YAML 字段，并按该主题 `color_format` 把 5 个 CSS
  `#RRGGBB` 颜色先解析为 RGB 分量，再按 `abgr` / `argb` / `rgba` 打包为 Rime 颜色值，避免默认
  `abgr` 主题下红蓝通道互换。
- 共享页的 4 个窗口指标在 Weasel 中是全局样式键而非每主题字段：圆角 →
  `style/layout/corner_radius`、边框高 → `style/layout/shadow_offset_y`、边框宽 →
  `style/layout/border`、字号 → `style/font_point`。自定义皮肤弹窗保存的指标以“待应用”方式保留在
  内存草稿中，`getState` 会持续回显，切换页面或经高级设置返回不会丢失；`apply` 时写入
  `weasel.custom.yaml` 并触发一次重新部署。重新打开已关闭窗口、删除或批量管理皮肤后会丢弃尚未应用的
  指标草稿。
- `apply` 基于当前 `AppearanceSnapshot` 复制草稿，保留原生高级设置里未在常用页出现的全部
  `style_values`；常用页不改写独立暗色主题引用（`independent_dark`）。
- 单删确认、批量管理、打开主题目录沿用原有 Win32 对话框与校验；`manageThemes` 先返回响应，再在
  窗口消息中打开原批量管理窗口，结束后发送刷新事件。
- 共享页激活时隐藏 `content_hwnd_`，WebView 覆盖侧栏右侧的整个客户区；`Relayout()` 在共享页激活
  期间只同步 WebView 边界，避免原生控件叠在 WebView 上。
- Windows 构建 `RIMEFLOW_BUILD=1` 时：`build.bat` 与 `xbuild.bat` 都会先运行共享包 build / verify /
  锁校验并把产物复制到 `output\data\settings-ui\v1`；`scripts\prepare-webview2-sdk.ps1` 按
  `scripts\webview2-sdk.pin.json` 下载并校验 `Microsoft.Web.WebView2 1.0.3595.46`，把
  `WebView2Loader.dll`（x64 / x86）放到输出目录；NSIS 安装包仅在 RimeFlow 构建中打包
  `WebView2Loader.dll`、共享页面与 `licenses\webview2\`。`RIMEFLOW_BUILD=0` 不依赖 Node、
  WebView2 头文件或 `WebView2Loader.dll`。
- WebView2 运行时使用系统 Evergreen Runtime，不随 RimeFlow 安装包分发；SDK 的 NuGet 包 SHA-256 与
  逐文件 SHA-256 记录在 `scripts/webview2-sdk.pin.json`，许可证与 NOTICE 正文保存在
  `licenses/webview2/`。

### 8.3 当前验证范围

- 已通过：`packages/settings-ui` 的 10 项单元测试、`npm run build`、`npm run verify`、两个客户端锁文件校验；
  macOS arm64 未签名 Debug 重新构建（bundle 内资源与锁文件一致）；
  `bash clients/macos/scripts/verify-theme-store.sh`、`bash clients/macos/scripts/verify-dictionary-store.sh`；
  `node scripts/check-licenses.mjs`（含 WebView2 许可证与 SDK pin 校验）与 `node scripts/verify-pins.mjs`。
- 已通过（静态）：`RimeFlowSettingsWebView.cpp`、`RimeFlowSettingsSharedBridge.cpp`、
  `RimeFlowSettingsWindow.cpp`、`RimeFlowSettingsTheme.cpp`、`RimeFlowSettingsAppearance.cpp` 经
  `x86_64-w64-mingw32-g++ -std=c++17 -fsyntax-only`（`UNICODE`、`RIMEFLOW_BUILD=1`）检查；vcxproj /
  filters / props 与 SDK pin / lock / manifest JSON 解析通过；本地 WebView2 SDK 头文件与
  `WebView2Loader.dll` 的 SHA-256 与 pin 一致。
- 未验证：Windows 上 MSVC/xmake 完整编译链接、PowerShell 准备脚本真实执行、WebView2 Runtime 初始化与
  共享页面消息往返、`WebView2Loader.dll` 随安装包安装、Windows 真机上的共享页与原生回退切换及重新部署流程。

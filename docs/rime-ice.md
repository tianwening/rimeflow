# 雾凇拼音集成与九键适配说明

> 状态日期：2026-12-29。本文明确区分“已实现”“已实测”和“尚未验证”，不把配置存在
> 等同于真机功能通过。

## 1. 固定版本

RimeFlow 首版内置的官方中文输入方案固定为 **雾凇拼音（Rime Ice）**：

- 上游：<https://github.com/iDvel/rime-ice>
- Release / tag：`2026.06.30`
- commit：`6810e8916d160498620a16fef2135956fecbd485`
- 资产：官方 `full.zip`
- 大小：16,050,491 字节
- SHA-256：`675d23b070be00e1b800f9a6db033ef98f4493cd5b568ed8aa3b3541769c46ac`
- 压缩包内文件：70 个普通文件，解压后 50,466,134 字节
- 许可证：GPL-3.0-only（按上游 GPLv3 正文保守表述）

机器可读来源记录位于 `resources/rime-ice/pin.json`。构建脚本只接受这个精确版本和
SHA-256，不接受移动分支、`latest` 标签或未经校验的下载。

## 1.1 可选词库与默认策略

`resources/rime-ice/dictionaries.json` 记录基础导入、25 个可选词库、三级展示分组和
排列次序。准备资源时会写入 `.rimeflow/dictionaries.json`，并记录每个文件的真实大小
和 SHA-256。

macOS 已实现“词库管理…”页面（输入法菜单中），并按词库来源与层级分组：

- 雾凇随包词库：`41448`、`ext`、`tencent`，共 3 项；
- LufsX/rime：基础、扩展、专业、流行四层，共 16 项；
- 水杉专业词库：计算与工程、创意与自然两组，共 6 项。

所有可选词库随应用内置并固定来源 commit 与逐文件 SHA-256。首次启动默认只启用
`8105`、`base` 和 `others`，其余 25 项全部关闭。页面提供分组总开关、二级分类开关和
单个词库开关：打开总开关会全选该组的所有分类，关闭它只清除该组；只开二级分类时仅导入
该分类下的词库。部分选择会显示“已选 x/y”，不会把半个分组误显示为全选。

开关不会修改签名的 `.app`，而是在用户目录生成受管的 `rime_ice.dict.yaml` 并触发重新部署。
若检测到用户自己维护的覆盖文件，应用会停止自动改写并提示，避免覆盖个人配置。LufsX 的
`base_chars`、`base_core` 会与雾凇基础层重叠，界面明确标在 L1 基础层，只有用户主动启用
完整分组时才会导入。

第三方词库的固定版本、文件哈希和转换记录位于
`resources/rime-extensions/pins.json`，构建产物的许可与来源记录位于
`.rimeflow/extensions.json` 和 `.rimeflow/licenses/`。

截至 2026-12-31：

- macOS：页面、默认关闭、受管覆盖校验和隔离部署验证已实现；
- Windows / Android：仍共享完整内置资源，尚未接入各自的“词库管理”页面，待后续实现；
- 其他分类词库的调研与接入建议见 [`rime-dictionary-catalog.md`](rime-dictionary-catalog.md)。

## 2. 集成方式

### 2.1 不修改上游源文件

仓库不保存一份长期分叉的雾凇拼音源码。`scripts/prepare-rime-ice.mjs` 按 pin 下载
官方 `full.zip`，校验大小和 SHA-256 后解包到构建目录，再叠加两类 RimeFlow 内容：

1. `resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml`：新增九键适配方案，
   通过 `__include: t9.schema.yaml:/` 继承上游方案，同时移除标准 librime 不存在的
   Hamster 专用 `t9_processor`；
2. 在**生成的** `default.yaml` 中，把上游方案列表里的 `t9` 替换为 `rimeflow_t9`。

上游压缩包内的 `default.yaml`、`t9.schema.yaml` 等文件本身不被修改。生成目录的
`.rimeflow/provenance.json`、`.rimeflow/manifest.json` 和 `.rimeflow/licenses/` 记录
来源、全部文件 hash、上游许可证、第三方 Credits 和 RimeFlow 适配说明。

### 2.2 各端接入

| 平台 | 构建接入点 | 输出位置 | 当前验证状态 |
| --- | --- | --- | --- |
| macOS / Squirrel | Xcode 构建阶段 `Copy RimeFlow resources`，位于 `Copy Shared Support Files` 与 `Copy opencc Files` 之后、签名之前 | `.app/Contents/SharedSupport` 与 `SharedSupport/rimeflow` | 完整 `make release` 构建、资源合并与基于产物 `rime_deployer` 的隔离部署已实测（2026-12-29） |
| Windows / Weasel | `clients/windows/build.bat` 在 data 构建后调用 `scripts/install-rime-ice.ps1`；NSIS 安装子目录 | `output/data` 与 `output/licenses/rimeflow` | 脚本已实现；Windows 编译/安装器待 Windows 验证 |
| Android / Trime | Gradle 插件 `RimeFlowResourcesPlugin` 生成合并 assets；未设置 `RIMEFLOW_RIME_ICE_DIR` 时仍可原版构建 | APK assets 的 `shared/` 与 `rimeflow/` | Gradle 资源链路、arm64 Debug APK 构建、Android 15 模拟器首次部署与九键实际输入已实测（2026-12-29）；其他 ABI 与真机待验证 |

桌面端保留各客户端自己的 `squirrel.yaml` / `weasel.yaml`，不拿雾凇包内同名 UI 配置覆盖
RimeFlow 客户端设置。OpenCC 公共数据采用合并方式，不替换原有 `.ocd2` 和字典。

### 2.3 Android 资源入口

Android 的 `RIMEFLOW_RIME_ICE_DIR` 由根仓库脚本准备。Gradle 插件将原
`app/src/main/assets` 复制到 `build/generated/rimeflow/assets`，然后把
`RIMEFLOW_RIME_ICE_DIR/shared` 与 `.rimeflow` 内容叠加进去，再由既有
`DataChecksumsPlugin` 生成 checksum。未提供环境变量时不会叠加雾凇资源，原版 Trime
构建路径不受影响。

首次运行时如果 `shared/rime_ice.schema.yaml` 存在，
`UserDataManager.ensureDefaultCustomConfig()` 会写入
`rime_ice` + `rimeflow_t9` 的默认方案列表；已存在 `default.custom.yaml` 的用户不会被
覆盖。

## 3. 平台兼容性与依赖

| 项目 | macOS | Windows | Android |
| --- | --- | --- | --- |
| librime | 1.19.0 | 1.19.0 | 1.19.0 |
| librime-lua | 构建包含 | 官方包包含 | 源码子模块包含 |
| librime-octagram | 构建包含 | 官方包包含 | 源码子模块包含 |
| librime-predict | 构建包含 | 官方包包含 | 源码子模块包含 |
| 全拼 / 双拼 | 支持路径已存在 | 支持路径已存在 | 支持路径已存在 |
| Android 九键 | 不适用 | 不适用 | 适配 schema + Trime 键盘 preset 已实现；Android 15 模拟器基础输入已实测，真机与其他 ABI 待验证 |

当前构建包含的插件 commit 并不完全一致，后续兼容性验证应记录实际 commit 而不只是
librime 版本：

- macOS / Windows 官方 1.19.0 包：`librime-lua@e4f42df`、
  `librime-octagram@57d18b9`、`librime-predict@920bd41`；
- Android 源码子模块：`librime-lua@6da5d6c`、
  `librime-octagram@bd12863`、`librime-predict@67c2881`。

雾凇拼音的核心方案与 Lua 功能依赖 `librime-lua`；语法模型功能需要
`librime-octagram`，但当前 `full.zip` 不包含模型文件。`librime-predict` 是可选增强，
不是雾凇基础输入的必要条件。

## 4. Android 九键可行性、成本与取舍

### 4.1 已核实的事实

- 上游 `t9.schema.yaml` 明确面向 Hamster（仓输入法）与元书，并把 `t9_processor`
  放在处理器列表首位；
- 标准 librime 1.19.0 和 Trime 3.3.13 中没有 `t9_processor`；直接部署上游方案会记录
  `error creating processor: 't9_processor'`；
- 上游方案的词典、`speller/algebra` 数字映射本身仍然使用普通 Rime 规则。

### 4.2 已完成的低成本验证

在隔离目录中，把 `t9.schema.yaml` 通过 `__include` 继承并移除处理器列表中的
`t9_processor` 后，使用标准 librime 1.19.0 部署成功；用 C API 模拟数字键输入得到：

| 输入 | 首选候选 |
| --- | --- |
| `64` | `你` |
| `64426` | `你好` |
| `644263` | `你好饿` |
| `9464` | `行` |

这说明**基础九键输入不需要先移植原生 `t9_processor`**。RimeFlow 因而采用：

1. `rimeflow_t9.schema.yaml` 适配层；
2. Trime 键盘与主题补丁 `app/src/main/assets/shared/trime.custom.yaml`：在不修改上游
   `trime.yaml` 的前提下用 `patch:` 定义 `rimeflow_t9`（微信式九宫格）、`qwerty`
   与 `default`（26 键）、`number`、`symbols` 键盘，以及 `default`（浅色）/
   `rimeflow_dark`（深色）两套配色；九宫格中 `@#` 打开符号页，底行为符号、123、空格、
   中/英、回车；
3. 首次配置默认列出 `rime_ice` 与 `rimeflow_t9`。

2026-12-29 在 Android 15（API 35，arm64-v8a）模拟器 `melohub_api35` 上实际安装
arm64 Debug APK 验证：

- 首次向导选择应用私有存储后，Rime 部署结果 `4 success, 0 failure`
  （`rime_ice`、`rimeflow_t9`、`melt_eng`、`radical_pinyin`），无 `t9_processor` 报错；
  `default.custom.yaml` 自动写入 `rime_ice` + `rimeflow_t9`；
- 切换到 `rimeflow_t9` 后键盘自动匹配为三列九宫格；`64` 首选「你」、预编辑显示
  `ni`，`64426` 首选「你好」、预编辑显示 `ni hao`（由首选候选的 comment 映射而来），
  点选候选可正常上屏到系统设置搜索框；
- 九键预编辑拼音化实现于 Trime 的 `core/NineKeyPreedit.kt`，只在 `rimeflow_t9`
  方案、preedit 为数字/分隔符、候选 comment 的音节组数与输入一致且为纯拼音时生效；
  不满足条件（例如标点候选或 comment 为空）回退显示原始数字。转换时正确处理 librime
  在 preedit 中插入的光标符 `‸`（U+2038），并同步映射 `length`/`cursorPos`/选区偏移；
  退格后预编辑会从 `ni hao` 变为 `ni ha`，不会残留旧音节；
- 键盘主题：`trime.custom.yaml` 以 `patch:` 叠加，不修改上游 `trime.yaml`；浅色
  （`default`）与深色（`rimeflow_dark`）配色跟随系统深浅色自动切换；按键提示符号默认
  隐藏（`AppPrefs` 的 `hide_key_symbol` 默认值改为 `true`），26 键字母在中文/英文状态
  均显示大写（新增 `label_transform: always_uppercase`）；工具栏主按钮为品牌图标，
  其余按钮定义为剪贴板、表情、中/En、布局切换、设置与收起，居中排列（其中中/En、
  布局切换、设置按钮已实测，剪贴板、表情按钮尚未逐一点击验证）；
- 九宫格（`rimeflow_t9`）：左侧列为 `，` `。` `？`，中间 3×3 为 `@#` 与 2–9 数字键，
  右侧列为退格、回车、表情，底行为 `符号` `123` `空格` `中/英` 回车；`@#` 与 `符号`
  打开符号页；输入 `64426` 时候选栏显示预编辑 `ni hao` 与首选「你好」，点选候选可上屏；
- 中英切换：九宫格点击 `中/英` 后切到 26 键英文键盘并同步 Rime `ascii_mode`，切回中文
  时恢复九宫格；英文 26 键（大写字母、无按键提示符号）输入 `hi` 可直接上屏；
- 布局切换：工具栏键盘按钮在 `rimeflow_t9` 与 `rime_ice` 两个 schema 之间切换
  （`toggleRimeFlowLayout`），26 键中文全拼输入 `nihao` 候选栏显示 `ni hao` 与「你好」，
  可点选上屏；切换后回到当前 schema 对应的默认键盘；
- 数字/符号页：数字页包含 0–9、退格、返回、符号、`，`、`.` 与回车；符号页 5×6 包含
  30 个中文/ASCII 标点键，点击直接 `commit`（标签写在 inline token 内以保证 ascii
  模式下也可见）；`返回` 回到当前 schema 的默认键盘；
- 冷启动布局：`Rime.syncInitialStatus()` 在 Rime 启动/维护完成后把当前 schema 与状态
  推给 UI（首次未就绪时短暂轮询）；重装或冷启动后键盘首次弹出即显示 `rimeflow_t9`，
  不再先显示 26 键直到首次按键才切换；
- 一并修复了 Trime 的冷启动竞态：`onCreateInputView()` 在 `ThemeScope` 未就绪时返回
  null 后，主题就绪不会重建输入视图，导致键盘区域空白。修复在
  `clients/android/.../TrimeInputMethodService.kt`：记录延后创建标记，并在主题初始化完成后
  补建输入视图；重装/冷启动场景下已验证键盘会自动出现。

以上仅为模拟器与 arm64-v8a 结果；真机、其他 ABI 与长时稳定性仍待验证。

### 4.3 尚未获得的能力与成本

- **基础接入：已完成。** 资源适配、键盘 preset、Gradle/APK 构建和模拟器实际输入均已
  通过；微信式九键/26 键观感、深浅色、中英与布局切换已在模拟器完成第一轮打磨；
  参考截图中的语音输入、AI 等按钮尚未实现，剩余成本主要是真机与其他 ABI 回归、
  IME 冷启动/升级路径复测，以及分段选词、长按删除整音节、句子级候选等更深交互的补齐；
- **Hamster 级原生体验：中到高。** 上游/第三方实现的 `t9_processor` 还承担左侧音节
  候选、分段撤销、词频学习等交互；若要在 Trime 中达到同等体验，需要在客户端或
  librime 插件侧实现兼容处理器，预计至少 1–2 人周并需要专门回归测试。该复杂实现不是
  RimeFlow 首版九键的必要前提；
- **另一个 Android 底座：非常不划算。** Trime 已提供 librime/JNI、主题键盘、用户词库
  和同步接口；为九键更换整个底座会丢失既有输入、剪贴板和配置能力。当前证据表明先做
  schema/preset 适配更合理。

当前已在模拟器验证基础九键可用；在完成真机验证前不应对外宣称 Android 九键已全面
验收通过。

## 5. 第三方方案：万象拼音与小狼毫/鼠须管式导入

RimeFlow 首版**不内置、不自动下载**万象拼音。万象 Base 约 25.1 MiB（解压约
68.7 MiB），语法模型单独约 366 MiB，且数据/代码授权范围需要单独复核。

桌面端继续遵循标准 Rime 模型：

1. 用户将第三方方案放入自己的 Rime 用户目录；
2. 客户端调用标准部署流程；
3. 用户配置、用户词库和第三方方案文件都在用户目录，RimeFlow 不修改签名包内的资源。

这与小狼毫/鼠须管导入第三方 Rime 方案的方式一致，不需要为每个方案写一套客户端专用
实现。仓库提供通用隔离验证脚本：

```sh
bash scripts/validate-rime-profile.sh \
  --deployer /path/to/rime_deployer \
  --shared-dir /path/to/SharedSupport \
  --resource-dir /path/to/unpacked-third-party-profile \
  --mode user \
  --expect wanxiang
```

本次研究已在临时目录用上游万象 Base（不含 366 MiB 语法模型）跑通 `wanxiang` 部署；
这验证了标准用户目录导入链路，不代表其所有功能或授权已完成产品化验收。

## 6. 构建与验证命令

```sh
# 下载、校验并准备固定版本资源
node scripts/prepare-rime-ice.mjs --output build/resources/rime-ice

# 许可证、通知和准备后的资源完整性
node scripts/check-licenses.mjs --resource-dir build/resources/rime-ice

# 在隔离临时目录按标准 Rime 用户目录方式部署
bash scripts/validate-rime-profile.sh \
  --deployer /path/to/rime_deployer \
  --shared-dir /path/to/SharedSupport \
  --resource-dir build/resources/rime-ice \
  --mode user \
  --expect rime_ice \
  --expect rimeflow_t9
```

`scripts/build-client.sh` 会自动准备资源并设置 `RIMEFLOW_RIME_ICE_DIR`。离线构建可
通过 `RIMEFLOW_RIME_ICE_ARCHIVE` 指向已下载且 SHA-256 匹配的官方 `full.zip`。

### 6.1 2026-12-29 本地验证记录

- `node scripts/prepare-rime-ice.mjs --archive <full.zip>` 两次输出得到完全一致的
  `.rimeflow/manifest.json`；
- macOS：带 `RIMEFLOW_RIME_ICE_DIR` 完成 `make release`，`RimeFlow.app` 的
  `Contents/SharedSupport/default.yaml` 只暴露 `rime_ice` 与 `rimeflow_t9`，并用产物内的
  `rime_deployer` 在 `--mode none` 下成功编译 `rime_ice` 与 `rimeflow_t9`；
- Android：使用 OpenJDK 17 + Gradle 9.8.1 运行 `:app:mergeDebugAssets`，合并 assets
  包含 `shared/rime_ice.schema.yaml`、`shared/rimeflow_t9.schema.yaml`、
  `rimeflow/provenance.json` 与 `checksums.json`；取消 `RIMEFLOW_RIME_ICE_DIR` 后重新
  运行，合并 assets 中不再包含雾凇文件；构建 arm64-v8a Debug APK
  （`assembleDebug -Pandroid.injected.build.abi=arm64-v8a`）并安装到 Android 15 模拟器，
  完成 Rime 部署与九键实际输入（见 4.2）；
- `node scripts/check-licenses.mjs --resource-dir build/resources/rime-ice` 与
  `sh scripts/check-trime-assets.sh` 通过；
- 尚未验证：Windows 实际构建/安装、Android 真机与其他 ABI（全 ABI 构建仍受上游
  armeabi-v7a Lua 编译问题影响）。

### 6.2 2026-12-31 可选词库验证

- `node scripts/prepare-rime-ice.mjs` 使用固定提交缓存重建 104 个产物文件并通过可复现校验；
  `node scripts/check-licenses.mjs --resource-dir build/resources/rime-ice` 通过；
- `bash clients/macos/scripts/verify-dictionary-store.sh` 共 32 项通过，覆盖三级目录、默认关闭、
  总开关全选、二级分类独立选择、导入顺序、状态持久化、旧状态迁移、受管文件校验、手工覆盖
  保护和未知 ID 拒绝；
- 纯 `arm64` Debug 构建通过，产物内包含解析后的 `SharedSupport/rimeflow/dictionaries.json`；
- 在临时 Rime 用户目录用产物内 `rime_deployer` 分别部署默认、仅 LufsX L3、仅 msime、
  全选 25 项四种配置，均成功生成 `rime_ice.schema.yaml`。对应导入项数分别为 3、8、9、28，
  `rime_ice.table.bin` 分别为 17,683,928、18,534,456、18,240,264 和 67,499,392 字节，
  确认只开启二级分类或总开关时导入范围准确；
- 在隔离用户目录渲染真实词库管理页面，确认默认分组、展开 LufsX、只开启 L3 后显示
  5/25 及对应五个叶子开关；
- 尚未执行实际安装后的窗口点击回归；Windows 与 Android 的对应页面尚未接入。

## 7. 雾凇发布新版后的处理

短期：更新 `resources/rime-ice/pin.json` 的 tag/commit/资产大小/SHA-256，运行准备、
许可证检查和三端部署测试，再随应用发布新的内置资源。

中期：不要要求用户更新整个应用。客户端增加 RimeFlow 管理的资源版本库与一键更新入口，
由 CI 从上游固定 tag 构建经过验证和签名的资源包；用户下载后先在暂存目录验证，再原子
切换活动版本并保留回滚版本。详细设计见
[`rime-resource-updates.md`](rime-resource-updates.md)。用户词库、自定义短语和
`*.custom.yaml` 始终留在标准 Rime 用户目录，不进入资源包更新范围。

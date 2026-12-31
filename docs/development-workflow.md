# 开发验证与打包规范

本文是 RimeFlow 各客户端日常开发的默认工作规范：**先用最轻量的方式验证效果，确认满意后再打正式安装包**。
皮肤、配色、字号、圆角、候选窗布局、Rime 配置、键位绑定、输入规则和一般 UI/逻辑改动，不允许每改一点就
重新打 `.pkg`、安装器或发布 APK。

## 1. 核心规则

1. **未确认不打包**：未得到用户明确确认前，不得生成正式安装包或发布产物（macOS `.pkg`/`.dmg`、Windows
   NSIS 安装包、Android Release APK/AAB、发布归档等），也不得替换系统已安装的客户端。
2. **按最轻量方式验证**：能热重载配置就不编译；能 Debug 构建就不安装；能临时开发安装就不打正式包。
3. **只有系统级内容必须走正式安装**：输入源显示名、图标、Bundle ID、输入源/TSF 注册信息、版本号与安装路径、
   代码签名/公证、更新源、安装卸载脚本、系统权限（TCC）等，需要正式打包或在安装后验证。
4. **确认后再打包**：完成修改并用轻量方式验证后，先说明改了什么、怎么验证的、还有什么需要你看效果；待用户
   确认后再执行最终签名打包、全量校验和交付。用户明确说“打包/安装/发布”时除外。
5. **不混淆调试产物与发布产物**：Debug 构建、未签名包和临时安装只用于开发验证；验证结束后明确说明系统里
   当前装的是调试版还是正式版，不得把调试产物当作正式包交付。

## 2. 验证层级

| 层级 | 适用改动 | 常用做法 | 是否需要打包 |
| --- | --- | --- | --- |
| L0 热配置 | 皮肤、配色、字号、圆角、边距、候选窗排列、候选格式、Rime 方案/词库/键位/输入规则 YAML | 修改用户目录配置或 Rime custom YAML，再热重载/重新部署 | 否 |
| L1 编译与测试 | Swift / Kotlin / C++ / Rust 的 UI、逻辑、状态机改动 | Debug 构建、单元测试、隔离部署检查 | 否 |
| L2 开发安装 | 必须经过真实系统输入法/TSF/IME 链路才能确认的行为 | 把 Debug 产物直接装入开发机验证，不生成安装包 | 否（需要管理员权限，需用户授权） |
| L3 正式打包 | 用户确认后的交付；或系统级元数据变更 | 固定签名打包、产物校验、安装包交付 | 是 |

### 2.1 可以不打包的场景

- 内置/用户皮肤、`preset_color_schemes`、主题 YAML、颜色、字体、字号、圆角、边框、间距、候选窗布局和候选格式。
- Rime 方案、词库、输入规则、键位绑定（`default.custom.yaml`、`*.custom.yaml`、`*.schema.yaml`、
  `key_bindings.yaml` 等）以及应用层输入规则配置。
- 只影响本地 UI、文案、交互逻辑，且可通过 Debug 构建、单测或隔离部署确认的改动。
- 公共 Rust 包、服务端、脚本工具等不产生客户端安装包的改动，按其自身测试流程验证即可。

### 2.2 必须打包或必须经过正式安装的场景

- 输入法/输入源显示名、应用图标、Bundle ID、输入源 ID、TSF 注册信息、版本号和安装路径。
- 代码签名、公证、更新源、安装与卸载脚本、系统权限与 TCC 行为。
- 只有真实安装后才生效的系统扩展、输入法进程注册、服务注册或登录项。
- 用户明确要求交付可安装包的场景。

## 3. macOS 快速迭代流程

### 3.1 皮肤、排版、配色、Rime 配置和键位

不需要改 Swift 代码、不需要编译，也不需要生成 `.pkg`：

1. 直接调参可以用已安装应用菜单里的「外观与皮肤」窗口：左侧修改只刷新右侧实时预览，不落盘、
   不重启；满意后点「应用」，会写入 `~/Library/RimeFlow/squirrel.custom.yaml` 并生效。想保留一套
   自己的默认皮肤时，在皮肤列表里复制内置皮肤，生成 `~/Library/RimeFlow/themes/<名字>.yaml`，
   内置皮肤本身不改。
2. 也可以直接修改 `~/Library/RimeFlow` 下的用户配置，例如 `squirrel.custom.yaml`、
   `default.custom.yaml`、`themes/*.yaml` 或与当前输入方案相关的 custom YAML。
3. 让手改的配置生效：

   ```sh
   "/Library/Input Methods/RimeFlow.app/Contents/MacOS/RimeFlow" --reload
   ```

   或在输入法菜单中点击「重新部署」。`--reload` 依赖输入法进程正在运行，否则请先切换一次
   行云笺或从菜单重新部署。真实候选窗会按新配置刷新。
4. 调满意后，再把确认后的值同步回仓库的皮肤/方案源文件：
   - 候选窗样式、配色、字号、圆角、边框、间距、候选排列等内置默认值：
     `clients/macos/data/squirrel-rimeflow.yaml`，以及 `sources/RimeFlowTheme.swift` 中的
     `RimeFlowStylePreferences` / 皮肤默认常量（两处必须保持一致）。
   - 方案、词库、键位、输入规则：对应的 `*.schema.yaml`、`*.custom.yaml`、`key_bindings.yaml`
     或随包方案源文件。
   - 注意：内置皮肤由应用包内的 `Contents/SharedSupport/squirrel.yaml` 读取，所以未同步回仓库
     并重新构建的应用仍显示旧的内置默认值；用户目录里的 `squirrel.custom.yaml` 和
     `themes/*.yaml` 会覆盖内置值，适合在打包前快速试效果。

这一步不会修改 `/Library/Input Methods/RimeFlow.app`，也不需要管理员权限。

### 3.2 Swift UI 或逻辑改动

只做 Debug 编译和测试，不生成安装包、不替换系统应用：

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
RIMEFLOW_BUILD=1 \
RIMEFLOW_ALLOW_UNSIGNED=1 \
RIMEFLOW_REQUIRE_SYNC_CORE=1 \
RIMEFLOW_RIME_ICE_DIR="$PWD/build/resources/rime-ice" \
ARCHS=arm64 \
make -C clients/macos debug
```

产物在 `clients/macos/build/arm64/Build/Products/Debug/RimeFlow.app`，仅用于开发验证。相关测试：

```sh
bash clients/macos/scripts/verify-theme-store.sh
bash clients/macos/scripts/verify-theme-rime.sh clients/macos/build/arm64/Build/Products/Debug/RimeFlow.app
bash clients/macos/scripts/verify-version-policy.sh
```

需要检查 Rime 配置、方案和部署结果时，优先使用隔离目录（`rime_deployer --build <临时用户目录> ...`）或
`verify-theme-rime.sh`，不要为了看一下配置效果就打包或覆盖系统输入法目录。

### 3.3 必须走真实系统输入法链路时

如果改动只能通过真实系统输入法进程、键位事件或输入规则链路确认，可用开发安装替代正式打包：

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
RIMEFLOW_BUILD=1 \
RIMEFLOW_ALLOW_UNSIGNED=1 \
RIMEFLOW_REQUIRE_SYNC_CORE=1 \
RIMEFLOW_RIME_ICE_DIR="$PWD/build/resources/rime-ice" \
ARCHS=arm64 \
make -C clients/macos install-debug
```

`install-debug` 会把 Debug 产物直接放入 `/Library/Input Methods` 并刷新输入源，**不生成 `.pkg`**，但需要
管理员权限且会替换系统目录中的当前 `RimeFlow.app`。执行前必须先得到用户明确授权，并在验证后告知用户
当前安装的是 Debug 版；确认效果满意后再执行 §3.4 的正式替换。

### 3.4 确认后的正式打包

只有用户确认效果或明确要求交付时，才执行固定签名打包和最终校验：

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer \
RIMEFLOW_BUILD=1 \
RIMEFLOW_ARCHS=arm64 \
MACOS_ARCH=arm64 \
RIMEFLOW_SIGN_IDENTITY='RimeFlow Stable Signing' \
RIMEFLOW_SIGN_KEYCHAIN="$HOME/Library/Keychains/rimeflow-signing.keychain-db" \
RIMEFLOW_MACOS_SIGNING_CERT_SHA1='f22e2c9b378da2f66315b4c3310a65e03bbe02f3' \
RIMEFLOW_REQUIRE_SYNC_CORE=1 \
RIMEFLOW_RIME_ICE_DIR="$PWD/build/resources/rime-ice" \
make -C clients/macos package
```

打包后更新 `.pkg.sha256`，并执行 `scripts/verify-macos-app.sh`、`codesign --verify --deep --strict`、
`shasum -a 256 -c` 和 `scripts/install-macos.sh --dry-run`。正式替换系统应用仍需用户确认或明确授权。

## 4. Windows 与 Android 的对应原则

- **Windows / Weasel**：皮肤、候选窗和键位配置优先改 Rime 用户目录 YAML 并「重新部署」；修改 C++/UI 时先用
  Debug/Release 二进制构建（`clients/windows/build.bat data`、`build.bat release weasel` 或 `debug weasel`）
  验证，不运行 `installer` 目标和 `scripts/package-windows-weasel.ps1`。只有确认后或需要验证 TSF 注册、图标、
  版本信息、安装脚本时才打 NSIS 安装包。
- **Android / Trime**：先用 Debug APK（`clients/android/make debug` 或
  `./gradlew :app:assembleDebug`）和 `adb install -r` 在真机/模拟器上验证皮肤、候选窗、键位和输入行为；
  确认后再考虑签名 Release APK/AAB。资源/皮肤配置优先用构建变体或用户数据覆盖验证，不反复打 Release 包。

## 5. 完成一次改动的交付格式

代理或开发者完成改动后，至少说明：

1. 改了哪些文件/配置；
2. 用了哪一层验证（L0/L1/L2），命令和结果是什么；
3. 哪些效果需要用户实际查看或确认；
4. 是否已经打正式包；如果没有，明确告知等待用户确认后再打包。

## 6. 已知坑与回归检查：macOS 候选窗文字整体下坠

- **现象**：候选窗高亮胶囊的位置不变，但候选文字在候选列表变化后整体向下偏移约 4pt。
  从较长候选切到较短候选时更容易出现，例如连续输入 `you s` → `you sh` → `you shi`。
  该问题具有瞬时性，单张静态截图可能刚好抓到正常帧，应检查连续帧或录屏。
- **根因**：`SquirrelView` 内的 `NSTextView` 仍会自动调整高度。候选列表由长变短时，
  `textView.frame.height` 可能缩小（实测由 64 变为 60）；其父视图不是 flipped 坐标系，
  高度收缩会带动顶部坐标下移，导致文字在固定位置的高亮胶囊内下坠。
- **强制约束**：候选窗内容框必须由 `SquirrelPanel`/候选窗容器统一驱动，不能让
  `NSTextView` 自行调整尺寸。仅关闭 `textContainer` 的尺寸跟随不够，还必须同时关闭
  `NSTextView` 的自动缩放。`SquirrelView` 初始化时必须保持：

  ```swift
  textContainer.widthTracksTextView = false
  textContainer.heightTracksTextView = false
  textView.isVerticallyResizable = false
  textView.isHorizontallyResizable = false
  textView.autoresizingMask = []
  ```

- **回归验证**：布局完成后确认 `textView.frame.size.height` 等于候选内容高度，且不会随候选列表长度变化；
  使用 `you s` → `you sh` → `you shi` 连续输入，检查连续帧或录屏，确认候选文字始终在高亮胶囊内垂直居中。
- **验证状态**：已在 macOS arm64 Debug 构建中复现并验证修复；未生成或签名正式 `.pkg`，
  正式安装包需在用户确认后按 §3.4 验证。

# Third-Party Notices / 第三方软件与数据声明

本文件汇总 RimeFlow 分发物中需要保留的主要第三方署名、许可证和来源信息。它是工程
合规记录，不替代各组件完整的许可证正文；完整许可证保存在各仓库/子模块及其构建产物中。

## 1. RimeFlow 自身组件

| 组件 | 许可证 | 许可证位置 |
| --- | --- | --- |
| RimeFlow 主仓库、公共协议与同步核心 | Apache-2.0 | `LICENSE` |
| RimeFlow Server | AGPL-3.0-only | `server/LICENSE` |
| RimeFlow for Windows（基于 Weasel） | GPL-3.0-only（保守表述） | `clients/windows/LICENSE.txt` |
| RimeFlow for macOS（基于 Squirrel） | GPL-3.0-only（保守表述） | `clients/macos/LICENSE.txt` |
| RimeFlow for Android（基于 Trime） | GPL-3.0-or-later | `clients/android/LICENSE` |

“保守表述”表示当前保留的上游许可证正文为 GPLv3，且未找到明确的 “or later” 授权
说明，因此在完成上游确认前按 GPL-3.0-only 处理。

## 2. 随客户端分发的输入法引擎与基础组件

| 组件 | 许可证 | 源代码 / 许可证位置 |
| --- | --- | --- |
| librime 1.19.0 | BSD-3-Clause | <https://github.com/rime/librime>；各客户端 `librime/LICENSE` |
| librime-lua | BSD-3-Clause | <https://github.com/hchunhui/librime-lua>；Android 子模块 `LICENSE` |
| librime-octagram | BSD-3-Clause | <https://github.com/lotem/librime-octagram>；Android 子模块 `LICENSE` |
| librime-predict | BSD-3-Clause | <https://github.com/rime/librime-predict>；Android 子模块 `LICENSE` |
| OpenCC | Apache-2.0 | <https://github.com/BYVoid/OpenCC>；librime `deps/opencc/LICENSE` |
| plum | LGPL-3.0 | <https://github.com/rime/plum> |
| Sparkle（macOS） | MIT | <https://github.com/sparkle-project/Sparkle> |
| WinSparkle（Windows） | MIT | <https://github.com/vslavik/winsparkle> |
| QR Code generator（Windows 无服务器配对二维码） | MIT | <https://github.com/nayuki/QR-Code-generator>；许可证头随 `clients/windows/WeaselServer/qrcodegen.{hpp,cpp}` 保留 |

Weasel、Squirrel 与 Trime 还包含 Boost、LevelDB、marisa-trie、yaml-cpp、glog、Google Test、
7-Zip、curl 等上游依赖。其许可证与版权通知随对应客户端子模块、源码目录和安装包保留；
Android 的 Gradle 依赖清单由 AboutLibraries 生成并可在应用“开源许可证”页面查看。

### 2.1 Microsoft Edge WebView2（仅 Windows）

RimeFlow for Windows 使用 Microsoft Edge WebView2 承载与 macOS 共用的“外观与皮肤”离线
设置页。

- SDK：`Microsoft.Web.WebView2` `1.0.3595.46`（NuGet，包 SHA-256
  `f448c20859199ecd846a7d693710d143a8cd019ad1dcdc4cd6332d842d871054`）。下载 URL 与逐文件
  SHA-256 固定于 `clients/windows/scripts/webview2-sdk.pin.json`，构建前由
  `prepare-webview2-sdk.ps1` 校验并解压到 `clients/windows/third_party/webview2/`。
- 随安装包分发：`WebView2Loader.dll`（x64 与 x86 各一份）。许可证为 Microsoft 的
  BSD-3-Clause 风格条款，正文见 `licenses/webview2/LICENSE.txt`，第三方组件声明见
  `licenses/webview2/NOTICE.txt`；安装时复制到 `<安装目录>\licenses\webview2\`。
- 运行时：使用系统已安装的 Microsoft Edge WebView2 Evergreen Runtime，不随 RimeFlow
  打包。运行时缺失、`WebView2Loader.dll` 加载失败、共享页面资源缺失或 manifest/SHA-256
  校验失败时，客户端自动回退到原生“外观与皮肤”页面。
- 共享页面：`packages/settings-ui` 构建为单文件离线 HTML，按
  `clients/windows/RimeFlowSettingsUI.lock.json` 与
  `clients/macos/RimeFlowSettingsUI.lock.json` 固定版本、字节数与 SHA-256；两端运行时都会
  再次校验 manifest。

## 3. 内置输入方案：雾凇拼音（Rime Ice）

RimeFlow 当前内置并固定分发：

- 名称：雾凇拼音（Rime Ice）
- 上游：<https://github.com/iDvel/rime-ice>
- 稳定版本：`2026.06.30`
- 对应 commit：`6810e8916d160498620a16fef2135956fecbd485`
- 分发包：官方 Release 资产 `full.zip`
- 文件大小：16,050,491 字节
- SHA-256：`675d23b070be00e1b800f9a6db033ef98f4493cd5b568ed8aa3b3541769c46ac`
- 上游许可证：GPL-3.0-only（GPLv3 正文，保守表述）

雾凇拼音的完整 GPLv3 正文保存在仓库 `licenses/rime-ice/LICENSE`（与上述 `full.zip` 内
`LICENSE` 逐字节一致，SHA-256
`3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986`），并随每个
RimeFlow 产品安装包复制到 `licenses/rime-ice/LICENSE`（或应用内等价目录）。RimeFlow
没有更改上游压缩包；构建时只在生成目录中叠加以下适配内容：

1. `rimeflow_t9.schema.yaml`：通过 `__include` 引用上游 `t9.schema.yaml`，移除标准
   librime 中不存在的 Hamster 专用 `t9_processor` 处理器，供桌面与 Android 的基础九键
   输入使用；
2. 在生成的 `default.yaml` 中将方案列表的 `t9` 条目替换为 `rimeflow_t9`，未修改上游
   压缩包内的原文件。

适配层同样按 GPL-3.0-only 分发，源代码位于本仓库
`resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml`。

关于上游词库、脚本和数据来源的完整署名，见
[`licenses/rime-ice/CREDITS.md`](licenses/rime-ice/CREDITS.md)。该文件固定保存自上游 tag
`2026.06.30` 的 `others/docs/Credits.md`，覆盖但不限于：

- 通用规范汉字表、Unihan（Unicode License v3）、现代汉语常用词表、华宇野风词库；
- rime-essay-simp（LGPL-3.0）、THUOCL（MIT）、腾讯词向量（CC BY 3.0）；
- rime-melt（Apache-2.0）、rime-radical-pinyin（GPL-3.0）、librime-lua Unicode
  脚本（MIT）、数字/人民币大写脚本（LGPL-3.0）等。

雾凇拼音采用 GPLv3。随 RimeFlow 分发时，对应源代码、构建脚本和适配层源码的获取方式见
[`licenses/rime-ice/SOURCE_OFFER.md`](licenses/rime-ice/SOURCE_OFFER.md)。发布安装包或
APK 时，发布流程应在同一发布位置提供同一 RimeFlow 版本的源码归档或等价的 GPLv3 §6
源码提供方式，不能只链接上游而省略本项目的修改与构建脚本。

## 4. 随客户端内置的可选扩展词库

### 4.1 LufsX/rime 分类词库

- 上游：<https://github.com/LufsX/rime>
- 固定 commit：`d75467aa5a72fd6d8ab5e145fcd337e63fe1158b`（2026-12-25）
- 上游许可证：GPL-3.0
- 分发内容：`dicts/` 下 16 个 Rime 分库，全部随应用内置并由“词库管理”按组或按分类启用
- 仓库记录：`resources/rime-extensions/pins.json`、`licenses/lufsx/`

构建只复制该固定提交中的词库文件，逐文件校验 SHA-256，不读取上游主干或 `latest`。
分组启用方式由 RimeFlow 提供；词库文件内的来源说明和许可证保留，LufsX 的上游许可正文
保存在 `licenses/lufsx/LICENSE`。

### 4.2 水杉专业词库（msime-dictionary）

- 上游：<https://github.com/metasequoiaime/msime-dictionary>
- 固定 commit：`0c6b6be863cb47e1ab7410d6a27da691888dc015`（2026-12-23）
- 上游声明：`packs/` 下项目自编专业词库按 GPL-3.0 提供
- 分发内容：机器学习与大模型、编程开发、数学、石油工程、Unreal/Houdini、世界鸟类
  六个 `quanpin.txt`
- 仓库记录：`resources/rime-extensions/pins.json`、`licenses/msime/`

构建把固定版本的中文拼音词表转换为 Rime 词典格式，保留词语、读音和权重，不修改原始
来源文件；来源、许可和收录说明保存为 `licenses/msime/NOTICE.md`、
`licenses/msime/PACKS.md` 和 `licenses/msime/ATTRIBUTION.md`。

## 5. 未随首版内置的第三方输入方案

万象拼音（Rime Wanxiang）目前不随 RimeFlow 安装包、APK 或资源下标自动内置/下载。它以
标准 Rime 用户目录的第三方方案方式导入和部署。

原因包括但不限于：基础方案包与扩展组件、语法模型分别分发，完整模型体积约 366 MiB；
其仓库首页许可证、数据子仓库的 `LICENSE-SCOPE.md`/`NOTICE.md` 与第三方组件授权需要
逐项复核，不能仅依据仓库首页 License 推断整个组合的再分发条件。未经单独合规评审，
RimeFlow 不分发其源码包或语法模型。

## 6. 安装包内的通知副本

RimeFlow 构建会把本文件、雾凇拼音与扩展词库的许可证/署名/来源说明及固定版本元数据
复制到安装包的应用资源目录（macOS、Android）或安装目录的 `licenses` 目录（Windows）。
构建脚本保持上游 LICENSE、AUTHORS、版权头与 SPDX 标识不变。

## 7. 源码与许可证获取

- RimeFlow：<https://github.com/tianwening/rimeflow>
- Weasel fork：<https://github.com/tianwening/rimeflow-weasel>
- Squirrel fork：<https://github.com/tianwening/rimeflow-squirrel>
- Trime fork：<https://github.com/tianwening/rimeflow-trime>
- 雾凇拼音固定版本：<https://github.com/iDvel/rime-ice/releases/tag/2026.06.30>
- LufsX/rime 固定版本：<https://github.com/LufsX/rime/tree/d75467aa5a72fd6d8ab5e145fcd337e63fe1158b>
- msime-dictionary 固定版本：<https://github.com/metasequoiaime/msime-dictionary/tree/0c6b6be863cb47e1ab7410d6a27da691888dc015>

如发现遗漏的版权或商标通知，请通过项目仓库 Issue 提交具体文件路径与来源。

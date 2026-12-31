# 开源许可证分析

> 本文是工程合规分析，不构成法律意见。正式发布前建议由项目维护者复核，尤其是应用标识、
> 第三方资源、输入方案和商标。

## 1. 上游许可证核实

| 组件 | 许可证 | 依据 |
| --- | --- | --- |
| Weasel | GPL-3.0 | `clients/windows/LICENSE.txt` / README “GPLv3” |
| Squirrel | GPL-3.0 | `clients/macos/LICENSE.txt` / README “GPL v3” |
| Trime | GPL-3.0-or-later | `clients/android/LICENSE` 与源文件 SPDX 标识 |
| librime | BSD-3-Clause | `librime/LICENSE` |
| rime-ice（2026.06.30 起随 RimeFlow 内置） | GPL-3.0-only（保守表述） | `licenses/rime-ice/`、固定 `full.zip` 内 `LICENSE` |

Weasel 和 Squirrel 的许可证文件是 GPLv3 正文，未在项目元数据中给出清晰的 “or later”
授权；在获得维护者明确说明前，保守按 GPL-3.0-only 处理。Trime 源文件明确使用
`GPL-3.0-or-later`。

## 2. 上游第三方依赖

### Weasel README 列出的主要组件

- Boost Software License
- curl 的 MIT/X 衍生许可证
- google-glog BSD-3-Clause
- Google Test BSD-3-Clause
- LevelDB BSD-3-Clause
- librime BSD-3-Clause
- marisa-trie BSD-2-Clause / LGPL-2.1
- OpenCC Apache-2.0
- plum LGPL-3.0
- WinSparkle MIT
- yaml-cpp MIT
- 7-Zip LGPLv2.1+ 与 unRAR restriction（构建工具）
- Microsoft Edge WebView2 SDK `1.0.3595.46`（仅 Windows 设置页宿主）：Microsoft 的
  BSD-3-Clause 风格许可，正文与 NOTICE 见 `licenses/webview2/`；仅随安装包分发
  `WebView2Loader.dll`，运行时使用系统已安装的 Evergreen Runtime，不随包分发

### Squirrel README 列出的主要组件

- Boost、capnproto、darts-clone、glog、Google Test、LevelDB、librime
- OpenCC Apache-2.0
- plum LGPL-3.0
- Sparkle MIT
- UTF8-CPP Boost
- yaml-cpp MIT

### Trime README 列出的主要组件

- Boost、darts-clone、LevelDB、libiconv LGPL
- marisa-trie、glog、OpenCC、librime、snappy、utfcpp、yaml-cpp
- Android Traditional Chinese IME 的 Apache-2.0 来源
- AndroidX/Kotlin 等依赖主要通过 Gradle 元数据和 AboutLibraries 管理

这些依赖在安装包中应按各自许可证保留版权、许可证和 NOTICE；不能只保留项目自身的
LICENSE。

## 3. RimeFlow 自身许可证选择

当前仓库选择：

- 主仓库原创代码、`packages/protocol`、`packages/sync-core`：**Apache-2.0**。
- 服务端包：**AGPL-3.0-only**，确保用户通过网络使用修改版服务端时能够获得对应源码。
- 三个客户端：分别保留上游 **GPL-3.0 / GPL-3.0-or-later**，不重新许可为 Apache-2.0。

### 兼容性结论

- Apache-2.0 与 GPLv3 兼容，可在 GPLv3 客户端中链接/组合；组合分发时仍需满足 GPLv3 对整体
  的源码提供、许可证和安装信息要求，Apache 代码的部分不能因此被“改写成”GPL。
- Apache-2.0 不兼容 GPLv2-only，但本项目当前客户端均使用 GPLv3，该问题暂不触发。
- 服务端自身采用 AGPL-3.0-only；若服务端直接编译/链接 Apache-2.0 代码，AGPLv3 与
  Apache-2.0 可兼容，但分发整体时应按 AGPL 要求提供对应源码和许可证。
- 不同进程通过公开协议通信通常不使客户端受服务端 AGPL 约束；最终边界仍需按实际链接和
  分发方式核查。
- 不把 GPL 客户端代码复制到 Apache-2.0 公共包，也不移除上游许可证/版权。

## 4. 输入方案、词库、字体与图标

- 雾凇拼音（`iDvel/rime-ice`）固定为 `2026.06.30` 随 RimeFlow 客户端分发，许可证为
  GPL-3.0-only（上游 GPLv3 正文，未发现明确 “or later” 授权）。官方 `full.zip`
  的 SHA-256 固定在 `resources/rime-ice/pin.json`，构建时只叠加 RimeFlow 九键适配层和
  生成的 default 方案列表替换，不修改上游压缩包内文件。
- 雾凇拼音的第三方数据/脚本署名固定保存在 `licenses/rime-ice/CREDITS.md`；GPL 对应源码
  获取方式和 RimeFlow 修改说明保存在 `licenses/rime-ice/SOURCE_OFFER.md`。根目录
  `THIRD_PARTY_NOTICES.md` 汇总各客户端、librime 及内置资源的声明。
- 万象拼音（`amzxyz/rime-wanxiang`）不随首版安装包内置或自动下载。其基础包、数据子仓库
  的 `LICENSE-SCOPE.md`/`NOTICE.md`、第三方组件和独立语法模型需要单独授权复核；当前
  仅支持用户按标准 Rime 用户目录方式自行导入。
- plum 是 LGPL-3.0；随包分发时需保留许可证并满足 LGPL 对应源码/替换条件。
- 上游字体、图标、截图和第三方词典各有许可证，必须逐个记录，不得仅因源码开源而假定可用。
- Windows 的“外观与皮肤”共享页面由 WebView2 承载：`Microsoft.Web.WebView2` SDK 版本、
  NuGet 包 SHA-256 与逐文件 SHA-256 固定在 `clients/windows/scripts/webview2-sdk.pin.json`，
  许可证与 NOTICE 正文保存在 `licenses/webview2/` 并随安装包复制；运行时缺失时自动回退到
  原生页面，不把 Evergreen Runtime 打进安装包。
- RimeFlow 自有品牌图标于 2026-12-29 以甲骨文「文」为意象由项目重新绘制，母版
  （浅色、深色与单色字形）及预览保存在 `docs/assets/branding/`，随主仓库按
  Apache-2.0 提供；客户端仅以图标资源形式分发。该套图标未复用上游或第三方输入法的
  图标素材。
- 不复制其他输入法的私有代码、品牌标识、字体或受保护资源。

## 5. 名称与商标风险

非穷尽公开检索发现：

- “RIMEFLOW”已用于美国屋顶通风产品相关商标；
- “流韵”中文名称在多个商品/服务类别中存在使用。

目前未发现与输入法软件相同类别、相同名称的直接冲突，但公开搜索不等同于正式商标检索。
正式发布和申请标识前应：

1. 查询目标市场（中国、美国、欧盟等）第 9 类软件和第 42 类软件服务的商标数据库；
2. 检查 Google Play、App Store、Microsoft Store、GitHub 等平台名称冲突；
3. 保留检索记录，必要时咨询专业商标代理；
4. 如存在高风险，按流程评估更名，不在代码中提前大规模替换名称。

## 6. 合规工作项

- 发布包附带根 LICENSE、客户端上游 LICENSE、第三方 NOTICE 和 SPDX SBOM。
- 构建产物保留 commit、源码地址和对应构建方式。
- 不删除上游 `AUTHORS`、版权头、SPDX 标识和历史。
- 新增依赖先检查许可证，优先 MIT/Apache/BSD/ISC 等已评估兼容项。
- 引入 AGPL、LGPL、带广告条款/非商业条款的依赖前单独评审。
- CI 中持续运行许可证文件存在检查和依赖清单生成；正式发布前人工复核。

### 当前已落地的合规基线（2026-12-29）

- 已新增并随安装包复制 `THIRD_PARTY_NOTICES.md`、`licenses/rime-ice/CREDITS.md`、
  `licenses/rime-ice/SOURCE_OFFER.md` 与固定版本来源记录；
- `scripts/check-licenses.mjs` 已检查根 LICENSE、三端上游许可证、rime-ice pin/哈希、
  第三方文件存在性以及禁止误打包 Wanxiang 资源；CI 同时准备固定版本资源并核对解包后的
  文件清单；
- 雾凇拼音 GPLv3 正文逐字保存在 `licenses/rime-ice/LICENSE`，CI 校验其 SHA-256 与
  `resources/rime-ice/pin.json` 一致；准备资源时校验官方 `full.zip` 内 `LICENSE` 并复制到
  安装包与 APK 的 `licenses/rime-ice/LICENSE`（Android 位于 assets 的 `rimeflow/licenses/`）；
- 仍待补齐：正式发布产物附 SPDX/CycloneDX SBOM、桌面端应用内完整的第三方许可浏览入口、
  以及正式发布渠道对 GPLv3 §6 源码提供的流程演练。应用内完整许可 UI 不阻塞当前
  资源构建与 CI 基线，但属于正式发布前检查项。

## 7. 官网 / 网站展示（后续）

当前仓库还没有官网代码；网站落地时应把许可展示纳入页面，但不另造一套手工维护的清单：

- 以仓库根目录 `THIRD_PARTY_NOTICES.md`、`licenses/` 与各客户端 LICENSE 为唯一事实来源，
  在网站上提供“开源许可 / Licenses”与“第三方声明 / Third-Party Notices”页面；
- 页面至少列出：RimeFlow 主仓库/服务端/三端客户端的许可证，librime 及其插件、OpenCC 等
  基础组件，内置雾凇拼音的版本、上游地址、commit、许可证与对应源码下载入口，并明确
  万象拼音不随官方安装包内置或自动下载；
- 页脚与关于页应常驻链接到该页面；发布页应同时给出 GPLv3 对应的源码归档链接，
  与安装包内 `THIRD_PARTY_NOTICES.md` / `licenses/` 保持同一版本；
- 自动化上，网站构建可把 `THIRD_PARTY_NOTICES.md` 与 `licenses/rime-ice/*` 直接渲染或
  生成静态预览；CI 增加一致性检查，防止网页与仓库声明、发布版本漂移。

网站展示是公开透明与信息可发现性的补充，不替代安装包、APK 内应随附的许可证与声明。

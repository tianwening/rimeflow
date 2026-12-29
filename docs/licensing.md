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
| rime-ice（参考/未来可选） | GPL-3.0 | `iDvel/rime-ice/LICENSE` |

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

- 雾凇拼音（`iDvel/rime-ice`）当前许可证为 GPL-3.0；如果随客户端分发，必须满足 GPL 源码和
  许可证要求，并保留署名。
- plum 是 LGPL-3.0；随包分发时需保留许可证并满足 LGPL 对应源码/替换条件。
- 上游字体、图标、截图和第三方词典各有许可证，必须逐个记录，不得仅因源码开源而假定可用。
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

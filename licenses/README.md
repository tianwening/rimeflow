# Third-party license archive

本目录保存 RimeFlow 主仓库需要直接维护的第三方来源与许可证说明。随客户端源码分发的
大量依赖已经在各自子模块中保留完整许可证正文，本目录不重复复制这些正文。

## 目录

| 组件 | 许可证 | 说明 |
| --- | --- | --- |
| `rime-ice/` | GPL-3.0-only | 内置雾凇拼音 `2026.06.30` 的许可证正文、署名、来源和源码提供说明 |
| `lufsx/` | GPL-3.0 | LufsX/rime `d75467a` 的 GPLv3 正文与上游说明，覆盖 16 个可选分类词库 |
| `msime/` | GPL-3.0 | 水杉专业词库 `0c6b6be` 的署名、来源审计和收录说明，覆盖 6 个可选专业包 |
| `webview2/` | Microsoft WebView2 SDK License（BSD-3-Clause 风格） | `Microsoft.Web.WebView2` `1.0.3595.46` 的 `LICENSE.txt` 与 `NOTICE.txt`，仅 Windows 设置页宿主随包分发 `WebView2Loader.dll` |

## 上游正文位置

- librime、librime-lua、librime-octagram、librime-predict：BSD-3-Clause，见
  `clients/*/librime/LICENSE`、`clients/android/app/src/main/jni/*/LICENSE`；
- Weasel / Squirrel：GPL-3.0，见 `clients/windows/LICENSE.txt`、
  `clients/macos/LICENSE.txt`；
- Trime：GPL-3.0-or-later，见 `clients/android/LICENSE` 与源码 SPDX 标识；
- OpenCC：Apache-2.0，见 librime 的 `deps/opencc/LICENSE`；
- Android 构建依赖：由 AboutLibraries 与 `clients/android/app/licenses/` 管理；
- RimeFlow 主仓库与服务端：见根目录 `LICENSE` 与 `server/LICENSE`。
- Microsoft Edge WebView2 SDK：版本、NuGet 包与逐文件 SHA-256 见
  `clients/windows/scripts/webview2-sdk.pin.json`；许可证正文与 NOTICE 见 `webview2/`。

`rime-ice/LICENSE` 是从 `resources/rime-ice/pin.json` 固定的官方 `full.zip` 逐字复制的
GPLv3 正文（SHA-256 `3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986`）。
准备资源时会再次校验上游 `LICENSE` 哈希，并复制到构建产物的
`.rimeflow/licenses/rime-ice/LICENSE`；仓库内正文、上游归档与构建产物使用同一哈希约束。

`resources/rime-extensions/pins.json` 固定 LufsX/rime 与水杉专业词库的上游 commit
和每个输入文件的 SHA-256。LufsX 的 16 个 Rime 分库按原字节复制；水杉的 6 个
`quanpin.txt` 由构建脚本转换为 Rime 词典格式，转换结果、源文件哈希和输出哈希记录在
产物的 `.rimeflow/extensions.json` 与 `.rimeflow/manifest.json` 中。

## 维护规则

1. 引入新的随包资源前，先记录上游仓库、固定版本/commit、资产 URL、大小、SHA-256、
   SPDX 许可证以及第三方数据/脚本署名。
2. 不得只根据仓库首页的 License 推断整个资源包的授权；对混合来源的数据与脚本单独核对。
3. 更新许可证/署名文件时保留上游原文与版权信息，不做“清洗”或删改。
4. 运行 `node scripts/check-licenses.mjs` 检查必需文件、固定 hash、资源清单与禁用内容。

# 雾凇拼音源码与修改说明

本文件说明 RimeFlow 分发内置雾凇拼音时，对应源代码和修改的获取方式。

## 固定的上游版本

- 仓库：<https://github.com/iDvel/rime-ice>
- Release：`2026.06.30`
- Commit：`6810e8916d160498620a16fef2135956fecbd485`
- 源码归档：
  <https://github.com/iDvel/rime-ice/archive/refs/tags/2026.06.30.tar.gz>
- 官方二进制/数据资产：`full.zip`，SHA-256
  `675d23b070be00e1b800f9a6db033ef98f4493cd5b568ed8aa3b3541769c46ac`

## RimeFlow 的修改

RimeFlow 不修改上游发布压缩包，也不维护大范围私有 Fork。构建流程只增加：

1. `resources/rimeflow/rime-ice-overlay/rimeflow_t9.schema.yaml`：RimeFlow 新增的九键
   适配方案，通过 `__include` 继承上游 `t9.schema.yaml`，并移除标准 librime 不提供的
   `t9_processor`；
2. 在生成的 `default.yaml` 中将 `schema: t9` 替换为 `schema: rimeflow_t9`。

相关源码与构建脚本位于 RimeFlow 主仓库对应发布 tag：

- <https://github.com/tianwening/rimeflow>
- `scripts/prepare-rime-ice.mjs`
- `resources/rime-ice/pin.json`
- `resources/rimeflow/rime-ice-overlay/`

适配层按 GPL-3.0-only 分发。完整第三方数据、脚本与词库署名见同目录 `CREDITS.md`。

## 分发义务

发布包含雾凇拼音的 RimeFlow 安装包、APK 或资源包时，发布流程应：

1. 随产品提供上游 GPLv3 许可证正文、`CREDITS.md`、本说明和 RimeFlow 适配层许可证；
2. 在同一发布页面提供该版本 RimeFlow 的源码归档，或提供至少三年有效的书面源码提供
   承诺；源码范围应覆盖上述 RimeFlow 修改、构建脚本与对应构建方式；
3. 保留上游版权、许可证与数据署名，不删除或替换为更宽松的许可证声明。

以上是工程执行清单，不构成法律意见；正式商业发布前仍需由项目负责人复核 GPLv3 第 6 条
在实际分发渠道下的满足方式。

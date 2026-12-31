# RimeFlow 扩展词库调研与接入边界

> 调研日期：2026-12-31。本文区分“本次已接入”“后续候选”和“不适合直接做成开关”。
> 以下仓库许可证均为调研时根目录声明；含混合来源的项目仍需逐文件核对，不能把仓库级许可
> 自动套用到全部词条。

## 1. 本次已接入的范围

雾凇拼音 `full.zip`、LufsX/rime 与水杉专业词库均已随应用内置，用户切换开关时不需要联网。
应用不会修改签名包，而是在 `~/Library/RimeFlow/rime_ice.dict.yaml` 写入由 RimeFlow 管理的
导入表。首次启动固定只加载 `8105`、`base`、`others`；其余 25 项默认关闭。用户词库、
用户词频、`*.custom.yaml` 和自定义短语都不属于这组资源。

| 分组 | 数量 | 固定版本 | 许可证 | 内容 |
| --- | ---: | --- | --- | --- |
| 雾凇随包词库 | 3 | `2026.06.30` | GPL-3.0-only | 41448 生僻字、ext 扩展词、tencent 腾讯长词 |
| LufsX/rime | 16 | `d75467a`，2026-12-25 | GPL-3.0 | L1 基础、L2 扩展、L3 专业、L4 流行四层，约 9.01 MiB |
| 水杉专业词库 | 6 | `0c6b6be`，2026-12-23 | GPL-3.0 | AI/ML、编程、数学、石油工程、Unreal/Houdini、世界鸟类 |

页面按“来源分组 → 二级分类 → 单个词库”展示。总开关会全选或取消该组的所有叶子条目，
二级开关只影响对应分类。只打开某个次级分类时，生成的导入表只包含该分类下的词库。
部分选中时显示“已选 x/y”，避免把半个分组误显示为全选。

LufsX 的 `base_chars`、`base_core` 与 `ext_common` 属于它的基础体系，与雾凇固定基础层存在
重叠。它们仍作为 L1/L2 分类提供，以满足完整开关的能力，但界面明确提示，只建议希望完整
使用 LufsX 词层的用户开启。

若用户已经自行维护 `~/Library/RimeFlow/rime_ice.dict.yaml`，应用会识别为非受管文件并停止
自动改写，避免覆盖用户配置。受管文件还会附带内容校验值，手工编辑后同样会转为受管保护状态。

当前只有 macOS 接入了开关页面。Windows / Weasel 与 Android / Trime 共享准备好的资源目录，
但尚未接入对应原生页面，因此没有把这两个平台的默认导入表直接改轻。

## 2. 公开词库调研与后续候选

### 2.1 万象词库数据

- 仓库：[amzxyz/rime-wanxiang-data](https://github.com/amzxyz/rime-wanxiang-data)
- 最近提交：`eec6c4d`，2026-12-28
- 数据许可：CC BY 4.0；[LICENSE-SCOPE.md](https://github.com/amzxyz/rime-wanxiang-data/blob/main/LICENSE-SCOPE.md)
  明确词库与拼音数据按 CC BY 4.0 发布，项目代码没有同等开放许可。
- 覆盖分类：基础、兼容多音、错音错字、地名、名人、艺人、诗词、医学、药品、化学、
  动植物、方言、台风等，并提供 `extra-dicts.json` 分类目录。
- 规模参考：`jichu` 约 51.9 MB，`shici` 约 16.4 MB，`diming` 约 3.3 MB，
  `wuzhong` 约 2.4 MB，`yixue` 约 1.1 MB，`yaopin` 约 0.9 MB。
- 评价：目前最完整、更新最活跃、授权边界也写得最清楚的一组分类词库。主要问题是词条使用
  带调全拼和万象自己的权重体系，不能把文件原样塞进雾凇拼音。适合由 RimeFlow 固定提交、
  验证原始哈希后，在 CI 中规范化去调、去重、重标权重再生成独立资源包。

### 2.2 LufsX/rime 四层分类词库（已接入）

- 仓库：[LufsX/rime](https://github.com/LufsX/rime)
- 最近提交：`d75467a`，2026-12-25
- 许可：GPL-3.0
- 结构：[dicts/README.md](https://github.com/LufsX/rime/blob/master/dicts/README.md) 将 16 个词库
  分为基础、扩展、专业和流行四层，共 345,999 条、约 9.01 MiB。
- 分类示例：成语、古诗词、地名、人名、IT、财经、医学、饮食、动物、网络热词、
  ACG、Minecraft、Emoji。
- 评价：分类清楚、规模和去重规则完整，本次已按固定提交完整接入。GPL-3.0 与现有雾凇
  资源兼容，但部分来源本身是搜狗等词库，后续升级仍要核对每层的数据来源和署名要求。

### 2.3 THUOCL 清华大学开放中文词库

- 仓库：[THUNLP/THUOCL](https://github.com/THUNLP/THUOCL)
- 最近提交：`a30ce79`，2018-11-21
- 许可：[LICENSE](https://github.com/THUNLP/THUOCL/blob/master/LICENSE) 为 MIT
- 分类与规模：IT 16,000、财经 3,830、成语 8,519、地名 44,805、历史名人 13,658、
  诗词 13,703、医学 18,749、饮食 8,974、法律 9,896、汽车 1,752、动物 17,287。
- 评价：许可证清楚、分类稳定、适合作为可再分发的本地快照，但原始数据是词频表，
  最后更新停在 2017–2018 年，需要补充注音、去重、重新排序和现代词汇增量。

### 2.4 其他值得跟踪的项目

| 项目 | 许可与维护状态 | 适合程度 |
| --- | --- | --- |
| [iDvel/rime-ice](https://github.com/iDvel/rime-ice) | GPL-3.0-only；固定版本 `2026.06.30`；当前已内置 | 与现有方案天然兼容，作为随包可选词库 |
| [gaboolic/rime-frost](https://github.com/gaboolic/rime-frost) | GPL-3.0；最近提交 2026-12-30；词频重做、分类较全 | 更适合作为完整替代方案，不能当作雾凇的一个小开关 |
| [amzxyz/rime-wanxiang](https://github.com/amzxyz/rime-wanxiang) | 根目录 CC BY 4.0；最近标签 `v18.4.3` | 词库和语法模型强绑定，适合方案级接入，数据可另做规范化快照 |
| [CanCLID/rime-cantonese-upstream](https://github.com/CanCLID/rime-cantonese-upstream) | CC BY 4.0；最近提交 2026-12-27 | 粤语词库质量高，但使用粤拼，应作为独立方案，不能混入普通话拼音 |
| [tumuyan/rime-melt](https://github.com/tumuyan/rime-melt) | Apache-2.0 仅覆盖明确标注的作者文件，其他文件跟随各上游 | 有成语、诗词、流行、百科、ACG 分类；来源复杂，暂不适合直接分发 |
| [rime/rime-essay-simp](https://github.com/rime/rime-essay-simp) | LGPL-3.0；最后提交 2022-01-14 | 是八股文词汇和词频资源，适合语言模型研究，不适合当作可选词库开关 |
| [Chengxcy/rime_clinic](https://github.com/Chengxcy/rime_clinic) | 未发现根许可证；最后提交 2024-04-02；多份来自搜狗词库 | 医学分类丰富，但在来源和授权明确前不应内置或下载 |

## 3. 已采用的产品分层

1. **雾凇随包词库**：`41448 / ext / tencent`，离线可选。
2. **LufsX 分类词库**：固定 `d75467a` 的 16 个分库，按四层分类提供。其 L1-L3 虽然基于
   THUOCL 等较早词源，但经过本仓库补词、纠音、去重和重标频；L4 网络、ACG、Minecraft 与
   Emoji 更新更活跃，也更需要逐项试验。
3. **水杉专业词库**：固定 `0c6b6be` 的 6 个专业包。上游 `packs/` 是项目自编数据，
   有逐项来源和读音审校记录，中文词表由 RimeFlow 转成 Rime 词典格式，词语、读音和权重
   保持不变。
4. **独立输入方案**：白霜、万象完整方案、粤语等仍放在第三方方案导入路径，不作为当前
   `rime_ice` 的词库开关。

THUOCL 已移出主接入范围。它最后更新于 2017-2018，旧词源在专业库中的部分价值已经由
LufsX 的重算版本吸收；水杉专业词库又提供了更新、出处更具体的专业词条。客户端只读
`resources/rime-extensions/pins.json` 固定的文件，不会直连任何上游 `main` 或 `latest`。

## 4. 下载、审核与更新建议

### 4.1 由 RimeFlow 维护经过审核的本地快照

每次只把一个固定上游提交转换为 RimeFlow 自己发布的不可变资源包：

1. 记录上游仓库、tag、完整 commit、原始文件 URL、大小和 SHA-256。
2. 在受控 CI 中转换编码、去重、丢弃空值和不安全字符，并按固定算法重新排序。
3. 生成来源清单、许可证副本、归属说明、改动说明、文件级哈希、目标 Rime 版本和兼容方案。
4. 在隔离目录用 `rime_deployer` 编译并测试默认候选、重复词、长词、生僻字和卸载回滚。
5. 发布带版本号的不可变资源包和机器可读目录。目录与资源包的来源认证必须复用项目
   已有的发布签名流程，不能仅靠可被替换的下载链接或普通 SHA-256。
6. 升级上游时重新走同一流程，人工作出变更差异审核后再发布，不自动把上游新内容推给用户。

这样用户看到的是 RimeFlow 审核过的快照，同时原始 MIT / CC BY / GPL 归属和“已修改”说明仍然保留。

### 4.2 当前开关与更新流程

- 当前版本把 25 个可选词库全部随应用内置，开关即时生效，不需要下载。
- 准备脚本同时固定仓库 commit、每个源文件 SHA-256、许可证与转换输出哈希。任何哈希或
  格式不符都会使构建失败。
- 页面提供分组总开关、二级分类开关和单个词库开关；每次修改都会重建受管
  `rime_ice.dict.yaml` 并触发一次合并后的部署。
- 升级词库时先更新 `resources/rime-extensions/pins.json`，再重新构建并执行隔离
  `rime_deployer` 验证，客户端不会静默跟随上游更新。
- 用户词库、词频、自造词、`*.custom.yaml` 和短语文件永远不随扩展资源变化。
- 若未来分类包继续增大，可把内置快照替换成签名资源包下载；当前直接内置更简单，也可离线
  验证每个分类在 librime 中的真实编译结果。

Windows 与 Android 后续接入时沿用同一份 `dictionaries.json`、受管覆盖文件和三级选择语义，
避免三端出现不同的分类模型。

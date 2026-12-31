# 雾凇拼音资源锁

本目录只保存 RimeFlow 对上游 `iDvel/rime-ice` 的稳定版选择与校验信息，不保存
上游源码或压缩包副本。

`pin.json` 固定：

- 上游 Release tag 与对应 commit；
- 官方 `full.zip` 的地址、大小和 SHA-256；
- 方案声明的最低 librime 版本与本项目实际验证版本；
- 许可证与第三方署名文件位置；
- RimeFlow 适配层清单。

资源由以下命令按锁定值下载、校验并展开：

```sh
node scripts/prepare-rime-ice.mjs --output build/resources/rime-ice
```

`dictionaries.json` 声明基础导入、可选条目、三级展示分组及排列顺序。准备脚本会把
解析后的词库目录、真实大小和 SHA-256 写入输出的 `.rimeflow/dictionaries.json`。
所有可选词库默认关闭，客户端通过用户目录覆盖启用，不修改签名包。

分组支持总开关与二级分类开关：总开关会全选或取消该组中的所有叶子词库，二级开关只
影响它自己的条目。当前分组覆盖雾凇内置大词库、LufsX/rime 的 16 个分库和水杉专业词库
的 6 个中文拼音词库。第三方资源锁见 `resources/rime-extensions/pins.json`。

离线构建可通过 `--archive <path>` 或环境变量
`RIMEFLOW_RIME_ICE_ARCHIVE` 提供同一 SHA-256 的官方 `full.zip`。

升级雾凇拼音时，先更新上述 pin 文件，再运行仓库一致性检查与隔离部署验证；
不要把上游未发布的主分支直接当作客户端生产资源。

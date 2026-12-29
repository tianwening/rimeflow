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

离线构建可通过 `--archive <path>` 或环境变量
`RIMEFLOW_RIME_ICE_ARCHIVE` 提供同一 SHA-256 的官方 `full.zip`。

升级雾凇拼音时，先更新上述 pin 文件，再运行仓库一致性检查与隔离部署验证；
不要把上游未发布的主分支直接当作客户端生产资源。

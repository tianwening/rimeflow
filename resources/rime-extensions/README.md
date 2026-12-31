# 可选扩展词库资源锁

本目录固定 RimeFlow 词库管理页面中可选的第三方扩展来源。`pins.json` 记录：

- 上游仓库、固定 commit、版本日期和许可证；
- 每个输入文件的相对路径与 SHA-256；
- 目标文件路径，以及 `copy` 或 `quanpin-rime` 转换方式。

`scripts/prepare-rime-ice.mjs` 会按锁文件下载、校验并写入准备好的资源目录：

- LufsX/rime 的 16 个 Rime 分库原字节复制到 `rimeflow_extensions/lufsx/`；
- 水杉专业词库的 6 个 `quanpin.txt` 转换为 Rime 词典，
  写入 `rimeflow_extensions/msime/`；
- 许可证、来源说明与构建元数据写入 `.rimeflow/licenses/` 和
  `.rimeflow/extensions.json`。

这些文件随安装包内置。词库管理中的总开关只改变受管导入表，不会联网读取上游主干。
升级时必须显式更新锁文件、重新验证内容与部署结果，再发布新版本。

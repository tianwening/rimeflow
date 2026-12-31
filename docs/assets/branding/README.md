# RimeFlow 品牌图标

2026-12-30 改版。图标中心字形由「甲骨文『文』」替换为已确认的第二版「文」设计稿
精修稿：独立水滴形头部、舒展上扬的双臂、收腰、对称展开的双腿。底板仍沿用 A1 家族
规范，与 SayMint、Flickdash、Sonivela 保持一致（浅底 `#FFFFFF → #ECECEF` / 浅字
`#242428 → #0A0A0C` / 10% 黑边；深底 `#2E2F34 → #1A1B1F` / 深字 `#FFFFFF → #DFDFE4` /
顶部 24%→4% 微光细边；macOS 26+ 分层底板 `#FFFFFF` / `#24252A`）。

- `rimeflow-icon-light.svg`：浅色模式 1024×1024 母版
- `rimeflow-icon-dark.svg`：深色模式 1024×1024 母版
- `rimeflow-glyph-mono.svg`：透明底单色字形，供菜单栏与托盘小尺寸使用
- `rimeflow-glyph-v2-concept.svg`：获选效果稿的近似矢量参考（非最终母版）
- `rimeflow-icon-final-preview.png`：新旧对比、浅色/深色、尺寸序列与菜单栏预览

## 生成方式

所有母版与客户端资源由 `scripts/build-brand-icons.mjs` 从同一份字形定义生成，
字形路径直接写在该脚本顶部，避免母版与各端资源出现偏差：

```sh
node scripts/build-brand-icons.mjs          # 全部
node scripts/build-brand-icons.mjs docs     # 仅 docs/assets/branding
node scripts/build-brand-icons.mjs macos    # icns + Icon Composer 图层
node scripts/build-brand-icons.mjs windows  # Windows ico
node scripts/build-brand-icons.mjs android  # Android launcher / adaptive icon
```

脚本需要 Google Chrome（或 `$CHROME_BIN`）以确定性地渲染 SVG，并使用 macOS
`iconutil` 打包 `.icns`。

这些文件随主仓库按 Apache-2.0 提供。macOS 的 `resources/RimeFlow.icns`、菜单栏模板
`resources/rimeflow.pdf`（以及 `RimeFlow.icon` Icon Composer 源文件）、Windows 的
`resource/rimeflow/weasel.ico` 与 `zh.ico`、Android 的 `mipmap-*/ic_app_icon*.png` 与
`drawable/ic_app_icon_foreground.xml` 均由本目录母版生成；上游客户端默认构建继续
使用各自原始图标，SayMint、Flickdash、Sonivela 的图标不受影响。

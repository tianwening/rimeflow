# RimeFlow 品牌图标

2026-12-29 定稿。图标以甲骨文「文」为意象，使用现代毛笔书写的粗细顿挫重绘，
与 SayMint、Flickdash、Sonivela 采用统一的 A1 家族色板（浅底 `#FFFFFF → #ECECEF` / 浅字 `#242428 → #0A0A0C` / 10% 黑边；深底 `#2E2F34 → #1A1B1F` / 深字 `#FFFFFF → #DFDFE4` / 顶部 24%→4% 微光细边；macOS 26+ 分层底板 `#FFFFFF` / `#24252A`）。

- `rimeflow-icon-light.svg`：浅色模式 1024×1024 母版
- `rimeflow-icon-dark.svg`：深色模式 1024×1024 母版
- `rimeflow-glyph-mono.svg`：透明底单色字形，供菜单栏与托盘小尺寸使用
- `rimeflow-icon-final-preview.png`：浅色/深色、尺寸序列与状态栏预览

这些文件随主仓库按 Apache-2.0 提供。macOS 的 `resources/RimeFlow.icns`（以及
`RimeFlow.icon` Icon Composer 源文件）与 Windows 的 `resource/rimeflow/*.ico` 由本目录
母版生成；上游客户端默认构建继续使用各自原始图标。

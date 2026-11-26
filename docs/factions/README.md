# 卡牌资料

`card-specifications.json` 按 ID 保存核过的原图路径、图像摘要、卡名、颜色、费用、图标、印刷文字与未决问题。实现与公开准入以当前内核目录为准。[按阵营查卡](../STATUS.md)

运行时的静态 URL 形如 `/cards/JC125.jpg`。`web/public/cards` 按原有 URL 链接至源图，Vite 开发服务和生产构建共享这些链接。多数原图来自 `resource/ymsj-fun.github.io/cards`。BQ029 与 TK010 来自本目录中补回的原图，TK010 保留 PNG 格式。[补回的原图](recovered-originals/)

`import20-rulings-2026-10-24.json` 的批次 ID 由客户端印刷牌面测试使用。

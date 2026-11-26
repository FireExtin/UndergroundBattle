# Web 客户端

`GameApp` 连接房间 API，`Table`、`ChoicePanel`、`ResponseWindow` 根据当前席位投影展示合法操作。`DeckLibraryPanel` 使用服务端目录判定组牌准入。`cardScans.ts` 维护客户端可展示的卡面 URL。

从产品仓库根目录执行 `npm --prefix web run dev` 开发，执行 `npm --prefix web run build` 生成静态站点。组件与 Native 场景的测试入口见[本地门禁](../../../README.md)。

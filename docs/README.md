# 规则、架构与来源

- [卡牌与部署状态](STATUS.md)列出当前可交付范围。[卡牌规格](factions/card-specifications.json)保存版本、原图、印刷字段与规则疑点。
- [规则裁定](rules/)补充特定卡的目标、费用、恢复与区域解释。[原版说明与勘误](../resource/ymsj-fun.github.io/public/docs/)是核对印刷规则的依据。
- `rust-game/src` 中的 Game 管理规则状态，RoomEnvelope 管理房间身份、版本、席位视图和服务端时钟。Native 和 WASM 共用这两层。
- Native 宿主使用 Axum/SQLite。Sites 的 HTTP 入口鉴权，服务层核对请求意图，存储层在 D1 事务中提交房间版本、日志及回执。浏览器只消费服务端投影和合法动作。

UWPro 牌组导入中的模板标识和映射源自 RETORETO 的 UnderWorldPro，来源版本为 `0d60c78b68697867697f20f0c171e41445735cc4`。项目维护者已确认获得代码及插画作者的直接复用许可。逐项来源路径在客户端映射中保留。[UnderWorldPro 来源](https://github.com/RETORETO/UnderWorldPro/tree/0d60c78b68697867697f20f0c171e41445735cc4) · [映射](../web/src/game/uwDeckManifest.ts)

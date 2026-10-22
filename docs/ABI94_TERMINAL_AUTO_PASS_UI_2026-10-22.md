# c811 终局连续让过提示小修

固定基线 `c811cea9697d83fa3a0ba26530c515cff90d8bc3`；源码修复
`835acae7d89a5d67609e7ef2a9cfa9d077804b1f`。本次使用普通独立克隆
`UndergroundBattle-abi94-ui-terminal`，分支 `review/fix-abi94-terminal-auto-pass-ui-20261022`。
只有AutoPass的文案派生和对应测试变化，没有引入第四批或Bot分支。

## 问题及修复

国内c811真实双席试玩在第7回合以B8:A7结束，两席刷新后终局信息一致。QA-C811-UI-001
记录了一个低影响提示：连续让过先因置底选择停止，确认该选择并获胜后仍显示
“遇到选择，连续让过已停止，请先完成选择”；刷新才显示终局停止提示。
这份观察是一局人工双席试玩，不是全部213张或Bot验证。来源摘录及原文件哈希保存在
[source-qa-issue.json](evidence/abi94-terminal-ui-20261022/source-qa-issue.json)，未复制入桌链接或席位凭据。

原因是停止运行后 `notice` 保留历史原因，渲染时优先于当前权威视图的 `startBlocked`。
现在非playing视图直接采用当前停止原因；playing时仍保留原提示优先级。终局第一次重绘
即可显示“对局已结束，连续让过已停止”，无需刷新。没有修改计时器、动作提交、回执、
连续让过开启/停止规则、偏好存储、服务端状态或ABI94。

## 实际验证

- 两条修前反例均失败：本人待选和他人待选分别先停止连续让过，再投影finished且清除待选，
  都仍显示旧选择提示。原始失败日志保留，原有24项仅在该次定向运行中过滤未跑。
- 修后4个相关文件共44项通过：ContinuousPass、ContinuousPassRecovery、AutoPass、
  FinishedSummary。新两例确认终局立即覆盖旧提示、开始按钮禁用、推进模拟时间不发动作、
  活动轮询关闭，并与组件重挂载后的提示一致。既有回执恢复、响应时限和终局摘要覆盖继续通过。
- `npm run build` 通过，包括两份TypeScript配置的检查及Vite生产构建。
- Node24.22.1、单CPU31、nice19、Vitest单worker/不并行文件；使用与c811锁文件相同的
  现有依赖缓存，没有联网安装。node_modules和dist未入Git。

[verification.json](evidence/abi94-terminal-ui-20261022/verification.json) 绑定执行输入到固定源码，
保存红绿回执/日志及本地构建产物哈希。未重新试玩公开站或操作原QA保留标签；组件回归
不称为真实浏览器修后验收。未跑无关全套，也未改Rust、WASM、卡牌准入或任何生产牌桌。
本候选仅本地提交，待必要独立复审；没有推送、CI、部署或main动作。

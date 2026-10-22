# 三处附着角色查询与两个历史恢复入口修复

基线 `ecd0d16cb26c3b268729c3d5c6b5501b0972ea37`。规则修复固定为 `0386c74f066aa21e49864f2678dcd26a7cd1f59f`；可交独审的源码/测试固定为 `15d3b064640af5ffdb6df559e9d727ccdcb3e8b2`，后者只补测试房间 ID 和场景标签，两者产品运行源码、目录及锁文件完全相同。本文和证据提交不新增运行时行为。当前是作者修复及验证结果，等待父线程独立关闭两类 P2，不构成 main 或发布批准。

原独审在 ecd0 的 7 个用例中 2 通过、5 失败。本机先应用原测试并得到相同结果，随后修改四个产品文件，共 15 行增加、13 行删除：

- `exposure.rs::wm040_heal` 从现有 `region_characters` 收集符合本方、正面、原地区条件的 UID，再经 `board_mut` 清创，包含有效附着 BQ026。
- `next20_red.rs::jz34_sacrifice_options` 和 `world.rs::world_sacrifice_choice` 复用相同角色枚举；各自保留原地区／另一个角色／本方／正面的限制。没有改变牺牲执行端或双类型规则。
- JC055 付款历史、JZ23 现身历史先用可返回错误的目录查询，再检查卡种。未知定义在 Game/Room 统一恢复验证中返回 Err；没有捕获整个 reducer 的 panic，也没有要求历史对象仍在场。原付款数量、不可变身份、来源及观察约束均保留。

## 实际验证

| 范围 | 结果与限制 |
| --- | --- |
| 原反例复现 | ecd0：2 通过／5 失败，原日志、编译源哈希及 7 个完整输入保留 |
| 扩展原生定向 | 7／7。WM040 附着与地区对照真实支付、横置、增加暴露并清创；敌方和外地区受创角色保持原创伤。实际选择原 BQ026 完成 JZ34／莫斯科牺牲，宿主保留；JZ34 地区毁灭，莫斯科按包含持续加值的离场前防御 2 抓牌。敌方、隐藏、错误地区、来源自身及旧选择重交被拒绝且状态／日志不写入 |
| 历史恢复 | 两个未知历史卡号在 Game、Room 均不 panic 而返回 Err。两个合法离场／同印刷牌换新 UID 的显式中局正例均恢复成功；这些布局编辑不是玩家离场命令，不冒称自然完整历史 |
| 相邻原生 | next20_red、next20_blue_gray、exposure、batch3_bats 所选 68／68；lib 另 1531 项过滤未跑。与上面 7 项合计 75 个不同原生用例通过，未重跑全部 workspace |
| 当前 Native/WASM | 7 场景、62 命令、284 视图完整相等；其中 8 条拒绝命令。两个畸形状态通过既有 view/pollRoom/applyRoom 共 6 次返回明确领域错误，没有 trap；两个离场历史共 8 视图相等。全状态保持 Rust 导出的 opaque 字符串，不在 JS 重写 seed |
| Worker/D1 | 7／7，实际本地 HTTP 复放 54 条接受＋8 条拒绝、248 视图；两个损坏状态四席共 8 次返回 HTTP400/request_failed 和领域错误文本，坏状态未被写回；7 次数据库重开保持状态。不是浏览器试玩 |
| 构建及身份 | 既有 ABI94 配方离线构建新 guest；后续只有测试文件变化的再次构建输出逐字节相同。Web 两个类型检查及 Vite 构建、Worker dry-run 通过；Worker 测试验证单 WASM 文件与新 guest 摘要相等。无版本／schema／目录变化，未增加旧核 |

新 guest SHA256：`1b4a9f582888de95f08cde7a1ccc0c3d1fd2ecc75b8546fe5ec060222d6f34ef`。
完整 Rust 输入清单 SHA256：`a648d7c2d9d5782fbf071cd9c73ee69b9cec61173f1fef57601fc5697c6c2acc`。

初始布局由显式可恢复中局夹具产生，后续通过公开 Game/Room 命令推进。JZ26 的真实触发／Composing 正对照继续通过；其两次原生旧意图拒绝断言没有导出为额外跨端命令，跨端的 8 次拒绝不包含它们。WASM 继续只提供现有 Room API，没有新增独立 Game 恢复 ABI。

## 证据与未运行项

[verification.json](evidence/history-p2-repair-20261022/verification.json) 给出固定 SHA、配方、全产物大小／摘要、运行回执和失败分类；[完整输入清单](evidence/history-p2-repair-20261022/native-source-inputs.json) 与 [当前原生夹具](evidence/history-p2-repair-20261022/room.current.json.gz) 保留源清单／WASM／原始 JSON 长度和摘要的绑定，不重签旧夹具。`before/` 保存修前反例，`runs/` 保存每次原生日志、逐文件源码哈希、WASM 与 Worker 运行日志；`independent-original.rs.gz` 保留未改原测试。`runner.py` 是执行时脚本副本，原执行根目录为 task-3，不应在证据目录直接运行。

执行中保留了三类非最终结果：第一次修复仍漏莫斯科查询 6／1，纠正后通过；扩展负例中的低防御角色死亡导致 5／2 的夹具失败，改用能存活的角色后通过；Worker 首先因沙箱 localhost 监听 EPERM 未进入对局，受控本地运行后又发现原独立夹具的非十六进制 roomId 不匹配现有 HTTP 路由，修改测试 ID 后最终 7／7。驱动将 parity 误识别为 build 的一次备份保护错误发生在产品命令前，也有单独记录。没有删除失败日志、放宽断言或修改 HTTP 准入规则。

Web 产品代码未变，没有重复 69 项 Web 测试、原 1667 全量原生、483 广域 WASM 或完整浏览器对局；本次两类局部修复没有新完整局硬门槛。未混入第四批、A/B 或 Bot，未部署、合 main、重试 push、触发 CI 或更改安全设置。此前进度 push 的自动审批拒绝仍保留，等待父任务处理。

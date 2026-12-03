# P3 卡牌翻译清单

规格共 683 张。已实现 251 张，本清单收录未实现 327 张和部分实现 105 张，共 **432 张**。状态按 STATUS 的逐卡名单，地区、秘社、指示物和转变背面沿用规格的独立 ID。第 01–09 批共 172 张已在私有内核完成，保留原批次与公开状态。第 04 批的反面 ZHJZ65 与正面同在 dreamwalker-03.json。各阶段的分片见 translatedCards。

[第 01 批](batch-01.md) · [第 02 批](batch-02.md) · [第 03 批](batch-03.md) · [第 04 批](batch-04.md) · [第 05 批](batch-05.md) · [第 06 批](batch-06.md) · [第 07 批](batch-07.md) · [第 08 批](batch-08.md) · [第 09 批](batch-09.md) · [第 10 批](batch-10.md) · [第 11 批](batch-11.md) · [第 12 批](batch-12.md) · [第 13 批](batch-13.md) · [第 14 批](batch-14.md) · [第 15 批](batch-15.md) · [第 16 批](batch-16.md) · [第 17 批](batch-17.md) · [梦境行者三批原语排序](dreamwalker-02-04.md) · [帷幕守望四批原语排序](veil-05-08.md) · [圣贤四批原语排序](sage-09-12.md) · [猎魔人五批原语排序](hunter-13-17.md) · [逐卡 JSON](inventory.json) · [四人局用词](2v2-terms.md) · [梦境行者及通用裁定](rulings-梦境行者.md) · [帷幕守望首轮裁定](rulings-帷幕守望.md) · [圣贤首轮裁定](rulings-圣贤.md) · [猎魔人首轮裁定](rulings-猎魔人.md) · [王座会首轮裁定](rulings-王座会.md) · [鸣钟教派首轮裁定](rulings-鸣钟教派.md)

## 离线复现

从任务副本根目录运行。参考库参数指向同时包含两个参考仓库的目录。

~~~bash
. ~/Documents/Codex/hidden-world/toolchains/env.sh
python3 -B tools/migration/inventory.py ~/Documents/Codex/hidden-world/references
(cd tools/migration && python3 -B -m unittest test_inventory)
~~~

脚本读取规格、原图字节、STATUS、我方卡表和效果分片、IR 枚举、参考库目录和效果源码。逐图判断、逐卡原语归属及中立联测场景见 tools/migration/review.py，第 01–12 批历史能力与猎魔人预算算法见 batches.py，逐图读数与分歧见对应阵营的审读文件。默认命令重建当前清单、猎魔人缺口表、王座会与鸣钟教派首轮裁定和四席词表。用 python3 -B tools/migration/batches.py 可从清单单独生成猎魔人五表及总排序，第 01–12 批原备料表及此前已裁定的阵营文档保留编写时的规格。用户已定（2026-11-27）：按建议，共 15 项。用户已定（2026-11-28）另定 WM066、JC101 两项。第 02–08 批的 25 项裁定见 review.py。当前 IR 包含四项 2a 关键词、持续禁止、自身死亡、进场／封印观察、原地区生成和库底入手。2b 可以按实际子类观察、引用部分原生能力步骤、选择库底数量或地区角色集合。当前清单以 321de63a 为基线。第 01–12 批的既有备料表保留其编写时的基线。第 10–24 批在 current_ir.py 逐卡登记现有片段与整卡剩余工作。例如 BQ074 已支持博弈2，BQ075 的 firstRegion 只会结附地区，JC133 的墓地角色正面进入指定地区。这三种操作分别影响后续手牌发动、附属返场与角色返场的预算。

参考作者已授权使用。Underworld 由 SuezKrish 维护，卡文、FAQ、计划和双人语义取自 [Underworld ff0d920](https://github.com/SuezKrish/Underworld/blob/ff0d92026b9f4523fea9e9a15596aa9d6f90890f/README.md)。UnderWorldPro 由 RETORETO 维护，卡文及 C# 裁定取自 [UnderWorldPro 0d60c78](https://github.com/RETORETO/UnderWorldPro/blob/0d60c78b68697867697f20f0c171e41445735cc4/README.md)。

## 来源对账

| 对齐范围 | 未实现 | 部分实现 | 合计 |
| --- | --- | --- | --- |
| Underworld 的玩家牌计划 | 285 | 92 | 377 |
| Underworld 的地区、秘社计划 | 34 | 12 | 46 |
| Underworld 缺条目 | 8 | 1 | 9 |

Underworld 有 738 个编目实体，其中玩家计划 671 份、环境计划 67 份。在玩家计划内递归读取名为 effect 的字段，每张卡每个名字计一次，得到 155 个名字，76 个只出现在一张牌上。operation 另有 358 个名字；以同一对象的 (effect, operation) 为单位有 488 组，其中 404 组只见于一张牌。清单分别保留分发名、子操作、静态名、环境操作和关键词。engine 文件是对应字面量的定位线索；规则分歧还须读分支和 FAQ。

432 张都有规格所固定的原图，其中 12 张使用 docs/factions/recovered-originals 的恢复原图。inCatalog 只表示出现在 cards.json 的普通卡或世界牌条目，秘社公开状态以 STATUS 为准。两个外库都缺源的 9 张为 DQXQZY02、DQXQZY03、TEST015、TEST027、TEST033、TEST034、TEST042、TEST043、TEST052。Pro 在清单中有 399 份数据资源，380 份带可比较的正文，49 份有 PlayerCards 效果脚本，另有 6 份有独立秘社脚本。全库 135 份玩家牌效果脚本都能对上我方规格，其中 21 张在我方普通卡目录之外。空白地区提示字段仍算资源存在。

地区按系列与印刷顺序对齐全部 29 个编号（映射保存在 JSON 的 districtAliases）。例如 DQJC107–DQJC116 对应 DQ01–DQ10；洛杉矶 DQWM005 对应 DQ16，DQBQ01 对应 DQ20。本次 Underworld 改号表有 0 批；有历史批次时按旧 ID 和名称共同迁移，撤销身份与复用旧号的新牌分别处理。Pro 的数字补零只在同系列内消去。

## 全量统计

每张卡按最能说明其迁移工作的一个主族入表。次要能力参与原语覆盖和档位估算，例如 CQ33 的主族是批量触发，同时需要封印、事件与计分。

| 阵营 | 关键词/静态/白板 | 抽牌/检索/预测/弃牌 | 点数修正/隐秘对抗 | 结附 | 批量触发 | 其他长尾 | 合计 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 梦境行者 | 4 | 6 | 9 | 8 | 9 | 13 | 49 |
| 帷幕守望 | 1 | 10 | 8 | 8 | 8 | 18 | 53 |
| 圣贤 | 3 | 6 | 8 | 13 | 7 | 14 | 51 |
| 猎魔人 | 5 | 4 | 7 | 12 | 12 | 17 | 57 |
| 王座会 | 3 | 3 | 4 | 10 | 3 | 2 | 25 |
| 鸣钟教派 | 0 | 1 | 3 | 5 | 9 | 20 | 38 |
| 国家机构 | 2 | 1 | 2 | 7 | 3 | 10 | 25 |
| 方碑序列 | 2 | 3 | 1 | 2 | 6 | 6 | 20 |
| 中立 | 4 | 10 | 13 | 29 | 20 | 29 | 105 |
| 未标颜色 | 1 | 0 | 3 | 0 | 4 | 1 | 9 |
| 合计 | 25 | 44 | 58 | 94 | 81 | 130 | 432 |

| 整卡翻译档位 | 未实现 | 部分实现 | 合计 |
| --- | --- | --- | --- |
| 纯 JSON | 186 | 8 | 194 |
| 补参数 | 30 | 14 | 44 |
| 需新原语 | 93 | 63 | 156 |
| 需定制钩子 | 18 | 20 | 38 |

纯 JSON 可用当前私有内核的 IR 词汇表达全部印刷能力；补参数沿已有操作增加词条、谓词或可选值；新原语需要新的可复用效果；定制钩子涉及卡或子系统特有的跨区、战役或胜利语义。档位按整卡剩余工作取最高档。部分实现卡可已有专属逻辑，或只差公开验收。JZ62 可作已存在的纯 JSON 样本；JZ51 和 BQ036 已各有检索分片，其余能力另计。BQ058 的公开实现只差任务检索；将整卡译成 JSON 还需核心身份、持续授予、赢区后的移动替代。

| 卡文差异等级 | 张数 |
| --- | --- |
| 一致 | 6 |
| 仅格式差异 | 99 |
| 措辞差异 | 119 |
| 规则差异 | 208 |

逐卡保留规格原文和可用外库正文。逐字相同记一致，全半角、排版、标点或等值图标记法归一后相同记仅格式差异。其余用语变化在不改变受益者、数量、时点等规则时记措辞差异。原图、FAQ 或脚本揭示的实质冲突优先记规则差异。其中 17 张在费用、忠诚、领域、能力图标或防御等可比栏位存在不同，printedFieldDifferences 保留每方的值，空领域表示牌面无该图标。反面及地区、秘社的专用栏按原图另读。缺外库正文时仅报告规格与原图关系，comparisonScope 标明比较范围；归类不构成其余阵营的最终裁定。

## 已翻译的效果分片（含私有内核）

| 卡 | 阶段 | 公开清单状态 | 印刷能力 | 剩余工作 |
| --- | --- | --- | --- | --- |
| CQ30 | 2a | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JZ60 | 2a | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JZ64 | 2a | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| TK005 | 2a | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| BQ037 | 2b | 已实现 | 部分 JSON | 两实例分别饮血、从本人墓地或秘社封印区找鲜血、可选现身及每回合限次。 |
| BQ046 | 2b | 部分实现 | 部分 JSON | 库底一张入手已有分片，个人预测3及限次可用。普通行动付一名誉，核心预测单独发动。 |
| BQ080 | 2b | 已实现 | 部分 JSON | 本人墓地角色回手、公开和撤回已入 JSON；仍需观察本方圣甲虫产业附属进场后潜伏。 |
| CQ11 | 2b | 部分实现 | 整卡 JSON | handwritten 的进场生成 TK008 已承担整卡。 |
| CQ13 | 2b | 部分实现 | 部分 JSON | 强制离场、原地区群体消灭和 blink 均已有。需末日钟条件的地区毁灭与本次对抗获胜才闪烁。 |
| CQ27 | 2b | 部分实现 | 部分 JSON | 日形非资产、混乱、不能移动、graveAction、从墓地混乱入场与 TK001 已有。准备中的选角色置底是效果，墓地行动牺牲三角色才是费用。 |
| JC006 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JC007 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JC049 | 2b | 已实现 | 部分 JSON | 牺牲本方角色的费用，保留原来的对象选择和支付。 |
| JC052 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JC067 | 2b | 已实现 | 部分 JSON | 公开和声望均已迁；每地区额外一次完整势力对抗仍由原生对抗流程调度。 |
| JC075 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JC086 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JC131 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JZ31 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| JZ53 | 2b | 部分实现 | 部分 JSON | 墓地角色回手和目标地区生成均可用。需观察实际离开本人墓地或其总部的角色牌。 |
| JZ61 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| TK003 | 2b | 部分实现 | 整卡 JSON | handwritten 中的 public 已覆盖印刷正文。 |
| WM003 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| WM037 | 2b | 部分实现 | 部分 JSON | 弃一、两张库底入手与可选发起隐秘可用。尚缺计时者限定的展示后放标志及全场四时间条件。 |
| XQ38 | 2b | 已实现 | 部分 JSON | 墓地角色回本人手牌已入 JSON；进场遏制目标玩家三张、横置并弃手牌的行动费用仍在 Rust。 |
| XQ46 | 2b | 已实现 | 整卡 JSON | 全部印刷能力由 JSON 与通用规则承担。 |
| CQ32 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| DQBQ03 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC098 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC099 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC100 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC101 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC108 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC109 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JC110 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| JZ62 | P3-01 | 部分实现 | 私有内核已完成 | 整卡及通用规则见 expansion.json。 |
| TK002 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| WM066 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| WM083 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| WM095 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| XQ42 | P3-01 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker.json。 |
| BQ096 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ097 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ098 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ099 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ100 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ101 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| BQ102 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| CQ29 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| CQ31 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| DQBQ05 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| DQCQ01 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| DQCQ03 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| DQWM003 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| JC105 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| JC106 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| JC119 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| JZ63 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| TEST042 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| WM093 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| XG41 | P3-02 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-02.json。 |
| CQ33 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| DQBQ04 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| DQBQ06 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| DQWM005 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| JC111 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| JZ65 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| JZ66 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| JZ75 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| LC17 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| MSBQ04 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| MSJC17 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| MSWM04 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| TEST043 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM065 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM067 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM069 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM076 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM084 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| WM090 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| XQ51 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| ZHJZ65 | P3-03 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-03.json。 |
| DQWM004 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM068 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM070 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM071 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM072 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM073 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM074 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM075 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM080 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM081 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM089 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| WM098 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG29 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG30 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG31 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG32 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG33 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG34 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| XG35 | P3-04 | 未实现 | 私有内核已完成 | 整卡及通用规则见 dreamwalker-04.json。 |
| BQ001 | P3-05 | 部分实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ002 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ003 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ004 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ005 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ006 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ007 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ008 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ009 | P3-05 | 部分实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ010 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ011 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ012 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ013 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ014 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ015 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| CQ34 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| JC122 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| JC123 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| WM078 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| XG43 | P3-05 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-05.json。 |
| BQ103 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ01 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ02 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ03 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ04 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ35 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ39 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| DQBQ01 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| DQBQ02 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| DQBQ08 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| DQBQ09 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JC009 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JC010 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JC011 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JC012 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JC013 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JZ01 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JZ03 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JZ05 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| JZ72 | P3-06 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-06.json。 |
| CQ36 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| DQCQ02 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| JC117 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| JZ04 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| JZ06 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| JZ07 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| LC18 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| LC28 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| MSCQ01 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| MSJC10 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| MSLC01 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM001 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM002 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM004 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM005 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM006 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM007 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM008 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| WM094 | P3-07 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-07.json。 |
| BQ106 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| CQ37 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| TK004 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| WM009 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| WM010 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| WM077 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| WM092 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG01 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG02 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG03 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG04 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG05 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG06 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XG42 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XQ01 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XQ02 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XQ04 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XQ05 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| XQ06 | P3-08 | 未实现 | 私有内核已完成 | 整卡及通用规则见 veil-08.json。 |
| BQ068 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ069 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ070 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ071 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ072 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ073 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ074 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ075 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| BQ076 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| CQ20 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| CQ21 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| CQ22 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| CQ23 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| JC072 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| JC079 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| JC081 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| JC124 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| JC133 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |
| WM087 | P3-09 | 未实现 | 私有内核已完成 | 整卡及通用规则见 sage-09.json。 |

## 阶段 2 原语清单

42 项按能参与翻译的卡数排序，同一张卡可命中多行。每族先取两张可形成对照的牌。“已有”指内核里可延伸的机制或已有 IR 入口。参数是要明确的规则选择；具体接口由 Claude 定。

| 原语（主族） | 涉及 | 整卡仍缺 | 参数草案 | 已有机制／延伸位置 | 涉及的卡 ID |
| --- | --- | --- | --- | --- | --- |
| 关键词（关键词/静态/白板） | 172 | 11 | 词条、印刷数值、月形或日形条件、装备限制 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · Keyword；[rules.rs](../../rust-game/src/rules.rs) · Traits / StaticModifier | BQ002 BQ005 BQ006 BQ007 BQ008 BQ010 BQ014 BQ015 BQ018 BQ019 BQ020 BQ021 BQ031 BQ032 BQ033 BQ045 BQ047 BQ050 BQ053 BQ069 BQ070 BQ073 BQ074 BQ082 BQ084 BQ086 BQ096 BQ097 BQ099 BQ100 BQ102 BQ103 BQ105 BQ106 BQ110 BQ111 BQ112 BQ113 BQ114 BQ115 BQ116 CQ04 CQ06 CQ10 CQ20 CQ21 CQ23 CQ27 CQ29 CQ31 CQ32 CQ34 CQ35 CQ36 CQ37 CQ38 JC010 JC011 JC013 JC022 JC023 JC024 JC077 JC081 JC097 JC099 JC100 JC105 JC110 JC111 JC113 JC121 JZ03 JZ09 JZ10 JZ12 JZ15 JZ16 JZ18 JZ42 JZ47 JZ66 JZ68 JZ69 JZ72 LC02 LC04 LC07 LC14 LC15 LC16 LC17 LC18 LC27 LC28 TEST015 TEST027 TEST033 TEST034 TEST043 TK001 TK004 TK006 WM002 WM005 WM006 WM008 WM009 WM010 WM011 WM012 WM014 WM016 WM031 WM036 WM048 WM049 WM050 WM051 WM053 WM060 WM061 WM066 WM067 WM069 WM070 WM071 WM072 WM073 WM075 WM078 WM079 WM080 WM081 WM082 WM083 WM087 WM088 WM089 WM090 WM095 XG02 XG03 XG04 XG06 XG07 XG11 XG14 XG15 XG16 XG17 XG18 XG19 XG22 XG23 XG29 XG31 XG34 XG36 XG37 XG38 XG39 XG42 XG43 XG44 XG48 XQ05 XQ06 XQ11 XQ31 ZHWM026 ZHWM048 |
| 事件（批量触发） | 151 | 46 | 事件与时点、事件主体/地区、强制或可选、触发顺序、次数及后续动作 | [rules.rs](../../rust-game/src/rules.rs) · Event；[death_observers.rs](../../rust-game/src/death_observers.rs)、[batch20_observers.rs](../../rust-game/src/batch20_observers.rs)；IR 已有 enter/reveal/prepare/discardObserved、death 与按主体或宿主筛选的 observed(enter/sealed)，另有 endStep、regionWon、mysticWin、sealed | BQ003 BQ004 BQ005 BQ008 BQ009 BQ010 BQ016 BQ025 BQ027 BQ031 BQ038 BQ041 BQ043 BQ044 BQ047 BQ053 BQ056 BQ058 BQ066 BQ068 BQ072 BQ075 BQ076 BQ086 BQ098 BQ101 BQ106 BQ107 BQ111 BQ112 BQ115 BQ117 CQ02 CQ06 CQ09 CQ10 CQ13 CQ21 CQ22 CQ29 CQ31 CQ32 CQ33 CQ36 CQ37 CQ38 DQBQ01 DQBQ02 DQBQ03 DQBQ04 DQBQ05 DQBQ06 DQBQ07 DQBQ08 DQBQ09 DQBQ10 DQCQ01 DQCQ03 DQWM001 DQWM002 DQWM004 DQWM005 DQXQ01 DQXQZY03 JC022 JC024 JC053 JC072 JC080 JC082 JC100 JC109 JC110 JC119 JC120 JZ01 JZ03 JZ07 JZ10 JZ12 JZ13 JZ15 JZ18 JZ19 JZ38 JZ53 JZ65 JZ68 JZ71 LC02 LC07 LC09 LC11 LC18 MSBQ01 MSBQ02 MSBQ03 MSCQ01 MSCQ02 MSJC15 MSJC16 MSJZ02 MSJZ04 MSLC02 MSWM03 TEST027 TEST043 TK009 WM005 WM006 WM010 WM014 WM022 WM027 WM029 WM031 WM032 WM044 WM058 WM060 WM066 WM068 WM069 WM070 WM071 WM082 WM087 WM091 WM092 WM098 XG01 XG02 XG07 XG11 XG14 XG17 XG18 XG23 XG30 XG35 XG38 XG40 XG46 XQ05 XQ08 XQ09 XQ10 XQ11 XQ30 XQ32 ZHMSJZ02 |
| 费用（其他长尾） | 107 | 46 | 固定或 X、横置/牺牲对象、忠诚替代、减免或可选、支付窗口 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · PlanCost；[rules.rs](../../rust-game/src/rules.rs) · Cost、[play_sources.rs](../../rust-game/src/play_sources.rs) | BQ013 BQ014 BQ019 BQ020 BQ032 BQ033 BQ036 BQ041 BQ044 BQ045 BQ046 BQ049 BQ050 BQ052 BQ055 BQ067 BQ070 BQ084 BQ096 BQ097 BQ100 BQ102 BQ105 BQ107 BQ116 BQ117 CQ03 CQ12 CQ14 CQ20 CQ27 CQ29 DQCQ03 DQWM003 DQXQZY02 DQXQZY03 JC012 JC025 JC026 JC053 JC081 JC100 JC105 JC115 JC135 JZ01 JZ03 JZ09 JZ15 JZ20 JZ21 JZ36 JZ39 JZ42 JZ51 JZ71 JZ76 LC08 LC09 LC10 LC15 LC26 MSBQ02 MSJC10 MSJC12 MSJC16 MSJZ01 MSJZ03 MSJZ04 MSLC02 MSLC03 MSWM01 MSWM02 MSWM03 MSWM04 TEST015 TEST034 TEST043 TK008 WM004 WM009 WM011 WM013 WM019 WM058 WM063 WM070 WM077 WM081 WM084 WM085 WM093 WM094 XG05 XG06 XG14 XG15 XG31 XG39 XG41 XG45 XG46 XQ11 XQ21 XQ32 XQ35 XQ50 |
| 持续（关键词/静态/白板） | 99 | 48 | 已有针对敌方暗藏者的付费现身禁令和例外；其余按来源就绪、受益者、窗口、授予或剥夺及期限细分 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · Prohibition；[rules.rs](../../rust-game/src/rules.rs) · StaticModifier；[attributes.rs](../../rust-game/src/attributes.rs)、[unit_support.rs](../../rust-game/src/unit_support.rs) | BQ008 BQ015 BQ016 BQ017 BQ018 BQ019 BQ023 BQ024 BQ049 BQ058 BQ067 BQ099 BQ110 CQ01 CQ23 CQ29 CQ35 CQ38 CQ39 DQBQ03 DQCQ02 JC017 JC019 JC024 JC027 JC072 JC099 JC101 JC106 JC108 JC122 JC133 JZ11 JZ15 JZ16 JZ17 JZ18 JZ20 JZ21 JZ39 JZ56 JZ66 JZ68 JZ72 JZ73 JZ76 LC02 LC03 LC11 LC18 LC25 MSJC10 MSJC12 MSJC15 MSJZ03 MSLC03 MSLC04 MSWM01 TEST033 TK002 WM012 WM014 WM018 WM019 WM020 WM027 WM029 WM044 WM049 WM050 WM052 WM053 WM054 WM067 WM068 WM069 WM070 WM074 WM082 WM089 WM093 WM095 WM096 XG02 XG12 XG22 XG23 XG24 XG36 XG38 XG40 XG45 XG47 XQ01 XQ13 XQ15 XQ29 XQ31 XQ35 |
| 隐秘（点数修正/隐秘对抗） | 98 | 14 | 发起/展示/胜负后、个人或队伍、展示牌筛选、固定值或 X、展示牌去向 | [mystic_contest.rs](../../rust-game/src/mystic_contest.rs) · MysticShown / ContestOutcome；[mystic_hooks.rs](../../rust-game/src/mystic_hooks.rs) | BQ001 BQ002 BQ004 BQ007 BQ010 BQ011 BQ019 BQ020 BQ021 BQ027 BQ031 BQ032 BQ036 BQ038 BQ047 BQ055 BQ060 BQ061 BQ062 BQ068 BQ072 BQ074 BQ082 BQ098 BQ101 BQ102 BQ106 BQ113 CQ05 CQ06 CQ09 CQ13 CQ22 CQ31 CQ32 CQ34 CQ36 CQ37 DQBQ05 DQCQ01 DQCQ03 DQWM001 DQWM003 MSBQ04 MSCQ01 MSWM01 MSWM02 TEST015 TEST034 TEST042 TEST052 TK004 WM001 WM002 WM004 WM005 WM006 WM007 WM009 WM016 WM018 WM021 WM022 WM027 WM032 WM036 WM037 WM043 WM044 WM049 WM052 WM053 WM054 WM061 WM069 WM074 WM075 WM076 WM083 WM085 WM089 WM090 WM092 WM093 XG04 XG05 XG07 XG09 XG23 XG30 XG33 XG36 XG37 XG38 XG41 XG46 XG47 XG48 |
| 标志（其他长尾） | 82 | 39 | 势力/时间/创伤/秘社标志等类型、对象、数量、移动或移除 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · PlaceInfluence；[marker_placement.rs](../../rust-game/src/marker_placement.rs)、[marker_transfer.rs](../../rust-game/src/marker_transfer.rs)、[exposure.rs](../../rust-game/src/exposure.rs) | BQ012 BQ045 BQ047 BQ048 BQ049 BQ051 BQ053 BQ056 BQ060 BQ062 BQ065 BQ066 BQ088 BQ106 BQ109 BQ112 BQ117 CQ10 CQ13 CQ20 CQ21 CQ23 CQ36 DQBQ07 DQCQ03 DQWM002 JC080 JC122 JC123 JC127 JC128 JZ06 JZ12 JZ21 JZ36 JZ40 JZ76 LC05 LC16 MSCQ01 MSCQ02 MSJC13 MSJC15 MSJZ03 MSLC04 MSLC06 MSWM02 MSWM04 TK008 TK009 WM016 WM019 WM032 WM036 WM037 WM043 WM044 WM058 WM060 WM063 WM068 WM072 WM074 WM084 WM088 WM091 WM094 WM097 XG07 XG14 XG15 XG16 XG18 XG32 XG40 XG41 XG45 XG46 XQ08 XQ20 XQ21 XQ32 |
| 抓弃（抽牌/检索/预测/弃牌） | 72 | 5 | 执行席、抓或弃、数值/实际数量、选择者、随机与展示、连续动作 | [engine.rs](../../rust-game/src/engine.rs) 的抓牌；[hand_deck_tests.rs](../../rust-game/src/hand_deck_tests.rs)、[batch20_observers.rs](../../rust-game/src/batch20_observers.rs) 的弃牌事件 | BQ001 BQ004 BQ010 BQ012 BQ014 BQ016 BQ020 BQ024 BQ031 BQ033 BQ041 BQ043 BQ044 BQ062 BQ074 BQ075 BQ095 BQ097 BQ107 BQ109 BQ112 BQ115 CQ04 CQ10 CQ21 CQ22 CQ38 DQBQ04 DQBQ05 JC022 JC053 JC082 JZ07 JZ13 JZ15 LC04 LC13 MSCQ02 MSJC10 MSJC12 MSJC13 MSJC17 MSLC02 MSWM01 MSWM03 TEST015 TEST027 WM001 WM004 WM005 WM006 WM019 WM022 WM037 WM046 WM053 WM060 WM063 WM067 WM082 WM084 WM088 WM092 XG01 XG02 XG07 XG24 XG38 XG40 XG43 XQ32 XQ42 |
| 移动（其他长尾） | 70 | 19 | 起讫地区或牌区、相邻、归还/进场、控制席、暗置与横置 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · Effect::Move；[mobility.rs](../../rust-game/src/mobility.rs)、[core_zone.rs](../../rust-game/src/core_zone.rs) | BQ017 BQ020 BQ025 BQ058 BQ061 BQ063 BQ065 BQ071 BQ073 BQ076 BQ082 BQ084 BQ101 BQ109 BQ112 BQ113 BQ114 BQ115 BQ116 CQ03 CQ04 CQ09 CQ27 DQBQ03 DQBQ06 DQBQ10 DQCQ02 DQXQ01 DQXQZY02 DQXQZY03 JC021 JC117 JC119 JC120 JC124 JC133 JZ04 JZ06 JZ10 JZ14 JZ19 JZ51 JZ53 LC09 LC15 LC26 LC29 MSJC10 MSJC15 MSJC16 MSJC17 MSJZ04 WM004 WM010 WM013 WM052 WM054 WM078 WM081 WM084 WM086 WM087 XG03 XQ02 XQ10 XQ29 XQ30 XQ33 XQ35 ZHMSJZ02 |
| 图标（点数修正/隐秘对抗） | 68 | 24 | 调查/战斗/势力的黑白图标或防御、增减/替换/转移、计数来源、期限 | [attributes.rs](../../rust-game/src/attributes.rs)、[rules.rs](../../rust-game/src/rules.rs) · StaticModifier；[marker_placement.rs](../../rust-game/src/marker_placement.rs) | BQ002 BQ016 BQ018 BQ024 BQ052 BQ056 BQ058 BQ067 BQ096 BQ097 BQ102 BQ109 BQ110 BQ111 BQ114 CQ01 CQ06 CQ21 CQ23 CQ35 CQ36 CQ38 CQ39 JC019 JC027 JC028 JC082 JC100 JC105 JC106 JC109 JC123 JZ14 JZ18 JZ19 JZ39 JZ56 JZ70 JZ72 JZ73 LC10 LC25 MSBQ03 TEST034 TK009 TK010 WM006 WM014 WM015 WM016 WM019 WM020 WM050 WM069 WM070 WM075 WM078 XG08 XG12 XG15 XG16 XG17 XG36 XQ13 XQ29 XQ30 XQ31 ZHJZ65 |
| 封印（其他长尾） | 58 | 7 | 来源区、牌的选择者、宿主、正反面、封印触发与释放去向 | [sealing.rs](../../rust-game/src/sealing.rs)；SearchDestination::Sealed 已覆盖从牌库检索到宿主 | BQ001 BQ003 BQ004 BQ007 BQ008 BQ010 BQ014 BQ015 BQ018 BQ027 BQ032 BQ033 BQ070 BQ076 BQ084 BQ086 BQ088 BQ096 BQ097 BQ100 BQ102 CQ32 CQ33 DQWM004 JC009 JC013 JC099 JC100 JC105 JC108 JC110 JC119 JZ51 JZ66 JZ71 LC13 LC15 LC17 MSBQ01 MSBQ03 MSJC10 MSJC16 MSJC17 MSJZ04 TEST043 TEST052 WM051 WM055 WM066 WM067 WM069 WM070 WM080 WM098 XG29 XG30 XQ06 XQ35 |
| 秘社结附（结附） | 47 | 1 | 秘社席位、结附权限/数量限制、秘社替换、秘社附属发动者 | [attachment.rs](../../rust-game/src/attachment.rs)、[society.rs](../../rust-game/src/society.rs)；[wm063.rs](../../rust-game/src/wm063.rs) | BQ023 BQ038 BQ052 BQ065 BQ066 BQ067 BQ095 CQ04 CQ22 JC009 JC012 JC025 JC053 JC082 JC115 JC117 JZ07 JZ38 JZ56 LC15 TEST043 WM010 WM018 WM019 WM027 WM044 WM045 WM046 WM047 WM054 WM055 WM063 WM091 WM092 WM093 WM094 WM095 WM097 XG05 XG06 XG21 XG45 XG48 XQ13 XQ15 XQ30 XQ32 |
| 横置翻面（其他长尾） | 38 | 8 | 横置/重置、潜伏/现身/闪烁、费用与允许时点、原实例 | [resolution.rs](../../rust-game/src/resolution.rs)、[core_entry.rs](../../rust-game/src/core_entry.rs)；已有潜伏及进场事件 | BQ005 BQ013 BQ017 BQ048 BQ063 BQ070 BQ071 BQ109 CQ03 CQ13 CQ36 JC011 JC012 JC013 JC024 JC110 JZ01 JZ03 JZ05 JZ10 JZ63 LC02 LC26 MSLC04 MSWM03 MSWM04 TEST033 WM004 WM007 WM045 WM067 XG02 XG30 XG32 XQ05 XQ09 XQ11 ZHMSJZ02 |
| 角色结附（结附） | 37 | 16 | 目标角色、控制关系与子类、宿主持有、授予/移交、离场去向 | [attachment.rs](../../rust-game/src/attachment.rs)、[rules.rs](../../rust-game/src/rules.rs) · attachment_definition | BQ017 BQ024 BQ025 BQ027 BQ031 BQ032 BQ038 BQ101 BQ110 BQ111 CQ22 CQ23 CQ38 DQBQ10 JC019 JC028 JC082 JC101 JC121 JZ07 JZ11 JZ21 JZ39 JZ70 JZ73 JZ76 LC09 LC25 LC26 TEST027 TEST034 WM020 WM075 WM086 WM096 XG12 XG35 |
| 牌序（抽牌/检索/预测/弃牌） | 36 | 14 | BottomToHand(count) 已支持库底入手；私检/展示/遏制另定来源、数量、重排/洗牌及观察者 | [search_exec.rs](../../rust-game/src/search_exec.rs) 的有序候选；[mill_public_tests.rs](../../rust-game/src/mill_public_tests.rs)、[world.rs](../../rust-game/src/world.rs) | BQ009 BQ010 BQ025 BQ044 BQ045 BQ046 BQ056 BQ063 BQ068 BQ088 BQ108 BQ111 CQ27 CQ34 DQWM004 DQXQ01 DQXQZY03 JC009 JC083 JC111 JZ69 MSBQ04 MSJC16 MSLC01 MSLC03 WM037 WM044 WM045 WM060 WM061 WM063 WM076 WM090 WM098 XQ02 XQ33 |
| 伤害（其他长尾） | 35 | 16 | 来源、目标集、伤害/创伤/防止/转移、数量与清除 | [combat_wounds.rs](../../rust-game/src/combat_wounds.rs)、[attributes.rs](../../rust-game/src/attributes.rs)、[death_continuation.rs](../../rust-game/src/death_continuation.rs) | BQ013 BQ024 BQ031 BQ032 BQ048 BQ050 BQ096 CQ02 JC019 JC023 JC077 JC097 JC121 JZ10 JZ68 LC02 LC07 LC10 LC14 LC18 LC26 LC27 WM007 WM017 WM031 WM073 WM080 WM081 XG11 XG29 XG31 XG33 XG44 XQ06 ZHJZ65 |
| 逐席（批量触发） | 32 | 16 | 存活席范围、起始席、逐席或同时选择、每席数量及无候选处理 | [jc046.rs](../../rust-game/src/jc046.rs)、[wm036.rs](../../rust-game/src/wm036.rs)；[rules.rs](../../rust-game/src/rules.rs) · ForEachLivingPlayer / ForEachLivingPlayerFromActor | BQ044 BQ047 BQ086 BQ108 CQ33 DQBQ01 DQBQ02 DQBQ04 DQBQ05 DQBQ06 DQBQ07 DQBQ08 DQBQ09 DQBQ10 DQCQ01 DQWM002 DQWM004 DQXQ01 JC113 JC128 JC134 JZ39 JZ68 LC04 MSLC05 TEST015 WM031 WM036 WM061 WM084 XG33 ZHMSJZ02 |
| 场外发动（其他长尾） | 31 | 6 | 手牌/墓地/封印/资产区、打出或发动、次数、正常费用与忠诚 | [play_sources.rs](../../rust-game/src/play_sources.rs)、[xq35.rs](../../rust-game/src/xq35.rs)、[wm057_borrow.rs](../../rust-game/src/wm057_borrow.rs) | BQ002 BQ011 BQ019 BQ020 BQ023 BQ032 BQ074 BQ075 BQ097 BQ098 BQ100 BQ102 CQ12 CQ14 CQ27 CQ31 JC110 JC119 JZ51 JZ63 LC14 LC26 TEST015 TEST034 TEST042 WM010 WM081 WM086 XG18 XQ10 XQ35 |
| 构筑（关键词/静态/白板） | 31 | 20 | 秘社、印刷身份、白名单或例外、张数上限；同名卡的不同印次 | [deck.rs](../../rust-game/src/deck.rs)、[society.rs](../../rust-game/src/society.rs)；现有秘社和无知路人构筑规则 | BQ009 CQ36 LC18 MSBQ01 MSBQ02 MSBQ03 MSBQ04 MSCQ01 MSCQ02 MSJC10 MSJC12 MSJC13 MSJC15 MSJC16 MSJC17 MSJZ01 MSJZ02 MSJZ04 MSLC01 MSLC02 MSLC03 MSLC04 MSLC05 MSLC06 MSWM01 MSWM02 MSWM03 MSWM04 XG32 XQ52 ZHMSJZ02 |
| 修格斯（其他长尾） | 27 | 27 | 核心身份、核心区、休整/失控、核心能力或限定构筑 | [core_zone.rs](../../rust-game/src/core_zone.rs)、[msbq02.rs](../../rust-game/src/msbq02.rs)、[bq058.rs](../../rust-game/src/bq058.rs) | BQ043 BQ044 BQ045 BQ046 BQ048 BQ049 BQ050 BQ051 BQ052 BQ055 BQ056 BQ058 BQ060 BQ062 BQ063 BQ065 BQ066 BQ067 BQ107 BQ109 BQ112 BQ113 BQ114 BQ115 BQ116 MSBQ02 TK010 |
| 替代（批量触发） | 27 | 8 | 将要发生的事件、原去向/新去向、可选与否、受影响对象 | [death_continuation.rs](../../rust-game/src/death_continuation.rs)；[wm026.rs](../../rust-game/src/wm026.rs) 死亡替代、[rumor.rs](../../rust-game/src/rumor.rs) 弃置替代 | BQ007 BQ058 BQ071 BQ076 BQ095 CQ23 CQ38 JC028 JC077 JC079 JC105 JC119 JC121 JC124 JZ66 LC13 MSBQ01 MSJC17 WM014 WM026 WM055 WM094 WM098 XG05 XG07 XG30 XG44 |
| 检索扩展（抽牌/检索/预测/弃牌） | 27 | 9 | 补印刷类别/副名/关键词、可变上界、牌库持有人、洗后置顶或结附目的地，按卡取用 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · PlanFilter / SearchSpec；[search_exec.rs](../../rust-game/src/search_exec.rs) | BQ003 BQ006 BQ011 BQ025 BQ043 BQ058 BQ066 BQ072 CQ02 DQBQ08 JC109 JZ09 JZ20 JZ70 MSBQ01 MSBQ03 MSJZ01 MSJZ04 MSLC01 MSLC06 WM027 WM071 WM077 XG05 XG09 XG21 XQ28 |
| 模式（其他长尾） | 27 | 2 | 选一/多项、付费时选或结算时选、各模式目标/步骤/可选费用 | [rules.rs](../../rust-game/src/rules.rs) · Mode；[mswm02.rs](../../rust-game/src/mswm02.rs)、[bq062.rs](../../rust-game/src/bq062.rs) | BQ009 BQ048 BQ049 BQ050 BQ060 BQ062 BQ063 BQ109 CQ22 CQ35 JC021 JC082 JC083 JC110 JC128 JZ07 JZ56 LC29 MSBQ04 MSLC06 WM043 WM071 WM084 WM090 XG06 XG19 XG42 |
| 消灭（其他长尾） | 25 | 5 | 扩展消灭到单一声明目标或带动态条件的对象集，沿用响应后合法性 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · DestroyMatching / PlanTarget；[resolution.rs](../../rust-game/src/resolution.rs) | BQ045 BQ050 BQ051 CQ04 CQ13 CQ31 JC010 JC013 JC017 JC127 JC135 LC08 LC28 MSJC13 WM009 WM014 WM043 WM047 XG09 XG19 XG33 XG42 XQ08 XQ11 XQ50 |
| 地区结附（结附） | 21 | 0 | 指定地区/原地区、地区类别、随地区离场与撤回 | [attachment.rs](../../rust-game/src/attachment.rs)、[world.rs](../../rust-game/src/world.rs)；XQ43 的地区光环 | BQ041 BQ072 BQ075 BQ076 JC027 JC120 JZ04 JZ40 JZ72 JZ73 JZ75 LC10 TEST042 TK002 WM074 WM098 XG40 XG44 XG46 XG47 XQ42 |
| 预测（抽牌/检索/预测/弃牌） | 21 | 0 | 执行席、顶 N、私看、顶底两组各自顺序 | [rules.rs](../../rust-game/src/rules.rs) 的预测操作与 [resolution.rs](../../rust-game/src/resolution.rs) 的待选 | BQ009 BQ012 BQ046 BQ062 BQ068 DQBQ01 DQCQ01 JZ03 JZ07 JZ11 JZ71 LC10 LC13 LC17 MSCQ01 MSLC01 WM001 WM052 WM074 WM090 XG23 |
| 印刷特性（关键词/静态/白板） | 20 | 0 | 无能力用 vanilla；固定公开、撤回、声望、不能移动、非资产、灵体、传闻、隐秘屏障和自身展示加值用 traits | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · CardPlan / Keyword，pilot.json | BQ016 BQ041 BQ055 BQ071 JC072 JC079 JC080 JC098 JZ62 JZ73 LC03 LC05 TK003 WM001 WM013 WM029 XG47 XQ10 XQ42 XQ51 |
| 地区对抗（点数修正/隐秘对抗） | 20 | 7 | 对抗种类、参加条件、跳过/加赛、比较方向、奖励/分配 | [engine.rs](../../rust-game/src/engine.rs) 地区对抗；[renown.rs](../../rust-game/src/renown.rs)、[combat_wounds.rs](../../rust-game/src/combat_wounds.rs) | BQ099 DQWM005 DQXQZY02 DQXQZY03 JC022 JC023 JC072 JC098 JZ13 JZ66 JZ75 LC11 MSLC05 WM014 WM015 WM065 WM079 WM096 XG08 XQ51 |
| 生成（其他长尾） | 20 | 8 | 已登记 ID、原地区／当前地区／结算选区已有；尚需按卡绑定声明地区、指定数量、姿态或随机地区 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · Generate；[generated.rs](../../rust-game/src/generated.rs)、[tentacle.rs](../../rust-game/src/tentacle.rs)；CQ11/TK008 | BQ043 BQ049 BQ052 BQ060 BQ088 BQ117 CQ06 CQ11 CQ12 CQ14 CQ27 CQ37 JZ16 JZ53 MSJZ02 MSJZ03 MSLC03 MSLC05 WM066 XG19 |
| 目标筛选（其他长尾） | 20 | 20 | 声明的同地区范围、角色上的黑白能力图标及其数量 | [plan_exec.rs](../../rust-game/src/plan_exec.rs) · PlanTarget 按 Anywhere 生成；[rules.rs](../../rust-game/src/rules.rs) · Range | BQ048 BQ050 JC127 JC135 JZ09 JZ14 JZ20 MSLC06 WM017 WM019 WM051 WM088 XG08 XG11 XG14 XG19 XQ11 XQ20 XQ29 XQ33 |
| 检索（抽牌/检索/预测/弃牌） | 18 | 0 | 全库或顶 N、候选谓词、最少/最多、展示、去向、原宿主或原地区失效处置 | [effect_plan.rs](../../rust-game/src/effect_plan.rs) · SearchSpec / SearchDestination；[search_exec.rs](../../rust-game/src/search_exec.rs)；JZ62、BQ036 | BQ021 BQ023 BQ036 BQ103 DQBQ02 DQBQ09 JC025 JC026 JZ51 JZ62 LC16 MSWM03 MSWM04 WM079 WM085 XG22 XG34 XG35 |
| 计分（其他长尾） | 15 | 11 | 获胜者、赢取来源、得分或阈值、名誉与资源收支 | [world.rs](../../rust-game/src/world.rs)、[engine.rs](../../rust-game/src/engine.rs)、[step_resources.rs](../../rust-game/src/step_resources.rs) | BQ043 BQ045 BQ049 BQ112 BQ114 CQ33 DQWM001 JC079 LC29 MSBQ02 MSJZ03 MSLC03 WM014 WM049 XQ32 |
| 任务地区（其他长尾） | 12 | 11 | 进入世界行列、赢取与计分区持续、核心奖励 | [world.rs](../../rust-game/src/world.rs)、[bq058.rs](../../rust-game/src/bq058.rs) 的胜利后移动；STATUS.md 的任务搜索缺口 | BQ043 BQ049 BQ066 BQ109 BQ112 BQ113 BQ114 BQ115 BQ116 BQ117 CQ39 MSBQ02 |
| 堆叠（其他长尾） | 12 | 2 | 响应限制、待终止的牌/能力、目标条件、对手加费机会 | [resolution.rs](../../rust-game/src/resolution.rs)、[rules.rs](../../rust-game/src/rules.rs) 的终止和响应窗口 | BQ015 BQ069 BQ099 BQ116 JZ42 LC28 WM008 WM058 WM094 XG03 XG04 XQ04 |
| 转变（其他长尾） | 12 | 6 | 正反面 ID、触发阈值、留场对象及附属/标志处理 | [wm026.rs](../../rust-game/src/wm026.rs)、[batch4_shape.rs](../../rust-game/src/batch4_shape.rs)、[society.rs](../../rust-game/src/society.rs) | JC027 JC028 JZ20 JZ42 JZ65 MSJZ02 WM026 WM048 ZHJZ65 ZHMSJZ02 ZHWM026 ZHWM048 |
| 计划（其他长尾） | 10 | 6 | 秘密放置、推进阈值、推进数与阈值触发/牺牲 | [batch4_plans.rs](../../rust-game/src/batch4_plans.rs)、[bq065.rs](../../rust-game/src/bq065.rs) | BQ065 CQ04 WM010 WM045 WM046 WM047 WM077 WM092 XG17 XG21 |
| 战役（其他长尾） | 7 | 6 | 危机/支线/遭遇、威胁或支援牌库、进入顺位与利用费用 | [world.rs](../../rust-game/src/world.rs) 的地区行列、[step_resources.rs](../../rust-game/src/step_resources.rs)；战役专用区待接入 | DQXQZY02 DQXQZY03 LC13 MSLC01 MSLC02 MSLC03 MSLC04 |
| 操控（其他长尾） | 3 | 0 | 原操控席、新操控席、权限、时限及归还 | [control.rs](../../rust-game/src/control.rs)、[attachment.rs](../../rust-game/src/attachment.rs) | CQ32 JC124 WM076 |
| 复制（其他长尾） | 2 | 1 | 角色复制的保留项，或堆叠法术的复制与重选目标 | [rules.rs](../../rust-game/src/rules.rs) 的声明目标、[resolution.rs](../../rust-game/src/resolution.rs)、[attributes.rs](../../rust-game/src/attributes.rs) | CQ05 XG02 |
| 总部（其他长尾） | 1 | 1 | 创建持久区、导入墓地、所属牌的读取与写入替代 | [bq095.rs](../../rust-game/src/bq095.rs) 的集团总部 | BQ095 |
| 转生（其他长尾） | 1 | 0 | 从任何区域入墓或被封印、拥有者、洗回与事件顺序 | [sealing.rs](../../rust-game/src/sealing.rs) 与 [death_continuation.rs](../../rust-game/src/death_continuation.rs) 的交界；WM071 | WM071 |
| 遗留标志（其他长尾） | 1 | 0 | 标志携带死亡复归、跨来源离场、回归归属 | [marker_placement.rs](../../rust-game/src/marker_placement.rs)、[death_observers.rs](../../rust-game/src/death_observers.rs)；JC124 | JC124 |
| 附属结附（结附） | 1 | 1 | 附属宿主的选择/失效、屏蔽宿主的能力类别 | [attachment.rs](../../rust-game/src/attachment.rs) 的宿主关系；既有角色/地区/秘社宿主 | XG24 |

当前 IR 的操作为 ReplaceDraw、RepeatHostMarker、NextShownBonus、CopySpell、ChooseDomain、PayToReady、CollectOnSociety、SpiritUntilEnd、RevealLockPayment、Form、ShuffleSeals、MysticContest、Draw、Discard、Repress、DiscountNext、ProhibitDraw、EachPlayer、DiscardRedraw、Inspect、Shuffle、WinRegion、Forecast、ReturnOnDeath、ReturnRegionDeaths、PlaceCharacter、DestroyLowest、PlayOneSealed、Seal、ChooseHostReadiness、FreePlayByRevival、ExchangeDyingSeal、ChooseRegion、Apply、Search，apply 的效果为 RegionUntilTurnEnd、UntilTurnEnd、Transform、WoundMatching、Wound、Sacrifice、AddMarker、TransferInfluenceIcons、AddExposure、AddDivination、AddRevival、GiveControl、ClearSocietyMarks、ClearRegionMarkers、Terminate、Blink、Destroy、Exhaust、RegionCharacters、Damage、SealDying、HostDefenseUntilTurnEnd、Generate、BottomToHand、If、DestroyMatching、PlaceInfluence、Move。完整枚举快照见 JSON 的 irVocabulary。检索的顶 N／全库、声明宿主、原地区、公开展示和剩余洗牌均有实例。

阶段 2a 的 TK005、CQ30、JZ60、JZ64 已开放。逐卡 s2aCoverage 标记可复用的具体片段，missingPrimitives 保留同类中尚缺的条件或动作。后续逐卡审读覆盖 TK003／JZ47 的印刷词条，JZ62／XQ28 对比封印与洗后置顶，JC106／BQ098 对比场上图标与逐人展示值，JC101／XQ42 对比角色与地区宿主，JZ60／CQ33 对比单次死亡与全席封印，JZ65／WM071 对比翻面和跨区洗回。

### 留给 Claude 的设计选择

| 原语族 | 选项及取舍 |
| --- | --- |
| 结附 | 三类常见宿主共用关系与离场规则可复用目标合法性；分角色、地区、秘社列入口可显式约束权限。XG24 的附属宿主另列。 |
| 批量触发 | 按席依次选并执行可以复用 JC046；先选齐再执行可表达同时选择与共同结算。先遵循各卡裁定，再确定是否共用参数。 |
| 检索与替代 | 预先声明宿主可复用 JZ62 的原对象语义；检索后选宿主会改变信息和响应。失效后按整效取消或只跳过对应段，取决于卡文与裁定。 |
| 点数与隐秘 | 按展示牌加减可表达所有权、公开牌、个人胜利条件；队伍总值修正更简洁，却无法保留逐张附带效果。 |
| 跨区长尾 | 转生、转变与普通进场可沿既有事件扩展；会改变入墓观察者、原实例或专用牌区的牌保留专属入口。 |

## 阶段 3 批次

共 24 批。前四个阵营严格按既定顺序，随后排王座会、鸣钟教派、国家机构、方碑序列。补遗允许相邻阵营同一批，以满足每批 15–20 张。批次是私有翻译／联测顺序，公开仍按整组验收。每批列齐所需原语，已有 IR 也注明；跨批的异名、印次、生成物以逐卡 dependencies 为准。

| 批次 | 阵营 | 张数 | 卡 ID | 前置原语 |
| --- | --- | --- | --- | --- |
| 01 | 梦境行者 | 15 | JZ62 WM066 TK002 XQ42 JC098 JC099 JC100 JC101 JC108 JC109 JC110 CQ32 WM083 DQBQ03 WM095 | 印刷特性、关键词、持续、检索、检索扩展、抓弃、图标、隐秘、角色结附、地区结附、秘社结附、事件、横置翻面、移动、封印、费用、场外发动、模式、生成、操控、地区对抗 |
| 02 | 梦境行者 | 20 | BQ096 BQ097 BQ102 DQBQ05 DQCQ01 DQCQ03 DQWM003 WM093 XG41 BQ098 BQ099 JC119 TEST042 BQ100 BQ101 CQ29 CQ31 JC105 JC106 JZ63 | 关键词、持续、抓弃、预测、图标、隐秘、角色结附、地区结附、秘社结附、事件、逐席、横置翻面、伤害、移动、封印、费用、替代、标志、消灭、场外发动、堆叠、地区对抗 |
| 03 | 梦境行者 | 20 | DQBQ06 WM076 WM084 CQ33 DQBQ04 MSBQ04 WM090 JC111 JZ65 JZ66 LC17 MSJC17 MSWM04 TEST043 DQWM005 JZ75 XQ51 WM065 WM067 WM069 | 印刷特性、关键词、持续、构筑、检索、抓弃、预测、牌序、图标、隐秘、地区结附、秘社结附、事件、逐席、横置翻面、移动、封印、费用、替代、标志、模式、转变、操控、地区对抗、计分 |
| 04 | 梦境行者 | 20 | DQWM004 WM080 WM068 WM070 WM081 WM089 WM098 WM071 WM072 WM073 WM074 WM075 XG29 XG30 XG31 XG32 XG33 XG34 XG35 ZHJZ65 | 关键词、持续、构筑、检索、检索扩展、预测、牌序、图标、隐秘、角色结附、地区结附、事件、逐席、横置翻面、伤害、移动、封印、费用、替代、标志、消灭、场外发动、模式、转变、转生 |
| 05 | 帷幕守望 | 20 | BQ001 BQ002 BQ003 BQ004 JC122 JC123 WM078 BQ005 BQ006 BQ007 BQ008 BQ009 CQ34 XG43 BQ010 BQ011 BQ012 BQ013 BQ014 BQ015 | 关键词、持续、构筑、检索扩展、抓弃、预测、牌序、图标、隐秘、事件、横置翻面、伤害、移动、封印、费用、替代、标志、场外发动、模式、堆叠 |
| 06 | 帷幕守望 | 20 | CQ35 CQ39 CQ01 BQ103 DQBQ01 DQBQ02 DQBQ08 DQBQ09 JZ72 CQ02 CQ03 CQ04 JC009 JC010 JC011 JC012 JC013 JZ01 JZ03 JZ05 | 关键词、持续、检索、检索扩展、抓弃、预测、牌序、图标、地区结附、秘社结附、事件、逐席、横置翻面、伤害、移动、封印、费用、消灭、模式、计划、任务地区 |
| 07 | 帷幕守望 | 19 | DQCQ02 JC117 JZ04 JZ06 JZ07 MSCQ01 MSJC10 CQ36 LC18 MSLC01 WM001 WM002 WM004 WM005 WM006 WM007 LC28 WM094 WM008 | 印刷特性、关键词、持续、构筑、检索扩展、抓弃、预测、牌序、图标、隐秘、角色结附、地区结附、秘社结附、事件、横置翻面、伤害、移动、封印、费用、替代、标志、消灭、模式、战役、堆叠 |
| 08 | 帷幕守望 | 19 | WM009 WM077 WM092 XG42 WM010 BQ106 CQ37 TK004 XG01 XG02 XG03 XG04 XG05 XG06 XQ01 XQ02 XQ04 XQ05 XQ06 | 关键词、持续、检索扩展、抓弃、牌序、隐秘、秘社结附、事件、横置翻面、伤害、移动、封印、费用、替代、标志、消灭、场外发动、模式、生成、计划、堆叠、复制 |
| 09 | 圣贤 | 19 | BQ068 BQ069 BQ070 JC124 JC133 WM087 BQ071 BQ072 BQ073 BQ074 BQ075 BQ076 CQ20 CQ21 CQ22 CQ23 JC072 JC079 JC081 | 印刷特性、关键词、持续、检索扩展、抓弃、预测、牌序、图标、隐秘、角色结附、地区结附、秘社结附、事件、横置翻面、移动、封印、费用、替代、标志、场外发动、模式、操控、堆叠、地区对抗、计分、遗留标志 |
| 10 | 圣贤 | 18 | JC121 LC27 XG44 JC077 DQBQ07 DQWM002 WM088 XG45 JC080 JC115 JC120 JC082 JC083 JZ47 LC05 LC07 LC08 LC09 | 印刷特性、关键词、持续、抓弃、牌序、图标、角色结附、地区结附、秘社结附、事件、逐席、伤害、移动、费用、替代、标志、目标筛选、消灭、模式 |
| 11 | 圣贤 | 18 | LC10 LC11 LC13 JC127 LC29 LC14 JZ71 JZ73 LC15 MSJC15 MSLC04 MSLC05 WM048 WM049 WM051 WM052 WM053 WM054 | 印刷特性、关键词、持续、构筑、抓弃、预测、图标、隐秘、角色结附、地区结附、秘社结附、事件、逐席、横置翻面、伤害、移动、封印、费用、替代、标志、目标筛选、消灭、场外发动、模式、生成、战役、转变、地区对抗、计分 |
| 12 | 圣贤 | 18 | XG36 XG37 XG38 XG39 WM050 WM055 XG22 XG23 XG24 XQ28 XQ29 XQ30 XQ31 DQWM001 DQXQ01 XQ32 XQ33 ZHWM048 | 关键词、持续、检索、检索扩展、抓弃、预测、牌序、图标、隐秘、秘社结附、附属结附、事件、逐席、移动、封印、费用、替代、标志、目标筛选、转变、计分 |
| 13 | 猎魔人 | 17 | BQ016 BQ110 BQ111 LC25 LC26 TEST027 WM086 XQ52 BQ017 BQ018 BQ019 BQ020 BQ021 BQ023 BQ024 BQ025 CQ05 | 印刷特性、关键词、持续、构筑、检索、检索扩展、抓弃、牌序、图标、隐秘、角色结附、秘社结附、事件、横置翻面、伤害、移动、封印、费用、场外发动、复制 |
| 14 | 猎魔人 | 17 | CQ06 BQ108 JC113 JC135 XQ50 JC017 CQ38 WM096 XG47 JC019 JC021 DQBQ10 XG46 XG48 JC022 JC023 JC024 | 印刷特性、关键词、持续、抓弃、牌序、图标、隐秘、角色结附、地区结附、秘社结附、事件、逐席、横置翻面、伤害、移动、费用、替代、标志、目标筛选、消灭、模式、生成、地区对抗 |
| 15 | 猎魔人 | 17 | JC025 JC026 JC027 JZ09 JZ10 JZ11 JZ12 JZ13 JZ14 JZ15 JZ16 JZ17 JZ18 WM082 JZ19 JZ20 LC02 | 关键词、持续、检索、检索扩展、抓弃、预测、图标、角色结附、地区结附、秘社结附、事件、横置翻面、伤害、移动、费用、标志、目标筛选、生成、转变、地区对抗 |
| 16 | 猎魔人 | 16 | JZ70 JZ76 JZ21 LC03 MSJZ01 MSJZ02 DQXQZY02 DQXQZY03 MSLC02 TK006 WM011 WM012 JC128 JC134 JZ69 WM013 | 印刷特性、关键词、持续、构筑、检索扩展、抓弃、牌序、图标、角色结附、事件、逐席、移动、费用、标志、模式、生成、战役、转变、地区对抗 |
| 17 | 猎魔人 | 16 | WM014 WM015 JZ68 WM016 WM017 WM018 WM019 WM020 XG07 XG08 XG09 XQ08 XQ09 XQ10 XQ11 ZHMSJZ02 | 印刷特性、关键词、持续、构筑、检索扩展、抓弃、图标、隐秘、角色结附、秘社结附、事件、逐席、横置翻面、伤害、移动、费用、替代、标志、目标筛选、消灭、场外发动、转变、地区对抗、计分 |
| 18 | 王座会 | 18 | BQ027 BQ031 BQ032 BQ033 BQ036 BQ038 XG40 BQ041 CQ09 CQ10 JC028 MSBQ01 MSJC12 MSWM01 TEST015 TEST033 TEST034 WM021 | 印刷特性、关键词、持续、构筑、检索、检索扩展、抓弃、图标、隐秘、角色结附、地区结附、秘社结附、事件、逐席、横置翻面、伤害、移动、封印、费用、替代、标志、场外发动、转变 |
| 19 | 王座会、鸣钟教派 | 18 | WM022 WM026 WM027 XG11 XG12 XQ13 XQ15 ZHWM026 BQ112 BQ113 BQ114 BQ115 BQ116 BQ117 BQ043 BQ044 BQ045 BQ046 | 关键词、持续、检索扩展、抓弃、预测、牌序、图标、隐秘、角色结附、秘社结附、事件、逐席、伤害、移动、费用、替代、标志、目标筛选、消灭、生成、修格斯、任务地区、转变、堆叠、计分 |
| 20 | 鸣钟教派 | 18 | BQ047 BQ048 BQ049 BQ050 BQ051 BQ052 CQ11 CQ12 CQ13 CQ14 JC053 WM091 WM097 JZ36 JZ38 JZ39 JZ40 JZ42 | 关键词、持续、抓弃、图标、隐秘、角色结附、地区结附、秘社结附、事件、逐席、横置翻面、伤害、费用、标志、目标筛选、消灭、场外发动、模式、生成、修格斯、任务地区、转变、堆叠、计分 |
| 21 | 鸣钟教派 | 18 | LC04 MSCQ02 MSJC13 MSJZ03 MSJZ04 TK008 TK009 TK010 WM029 WM031 WM032 WM036 WM037 XG14 XG15 XG16 XQ20 XQ21 | 印刷特性、关键词、持续、构筑、检索扩展、抓弃、牌序、图标、隐秘、事件、逐席、伤害、移动、封印、费用、标志、目标筛选、消灭、生成、修格斯、计分 |
| 22 | 国家机构 | 17 | BQ053 BQ055 BQ056 BQ107 BQ109 BQ058 BQ060 BQ061 BQ062 BQ063 BQ065 BQ066 BQ067 MSBQ02 MSLC06 WM079 MSLC03 | 印刷特性、关键词、持续、构筑、检索、检索扩展、抓弃、预测、牌序、图标、隐秘、秘社结附、事件、横置翻面、移动、费用、替代、标志、目标筛选、模式、生成、计划、修格斯、任务地区、战役、地区对抗、计分 |
| 23 | 国家机构、方碑序列 | 17 | MSWM02 TEST052 TK003 WM043 WM044 WM045 WM046 WM047 XG17 XG18 XG19 XG21 BQ082 BQ084 BQ086 BQ088 JC097 | 印刷特性、关键词、持续、构筑、检索扩展、抓弃、牌序、图标、隐秘、秘社结附、事件、逐席、横置翻面、伤害、移动、封印、费用、标志、目标筛选、消灭、场外发动、模式、生成、计划 |
| 24 | 方碑序列 | 17 | BQ105 BQ095 WM085 CQ27 JZ51 JZ53 JZ56 LC16 MSBQ03 MSJC16 MSWM03 TK001 WM058 WM060 WM061 WM063 XQ35 | 关键词、持续、构筑、检索、检索扩展、抓弃、牌序、图标、隐秘、秘社结附、事件、逐席、横置翻面、移动、封印、费用、替代、标志、场外发动、模式、生成、堆叠、总部 |

### 中立与未标颜色牌的首次联测

具名依赖按 ID 登记；通用中立牌以首个具体联测场景分配。首批的 WM083 提供隐秘对抗，DQBQ03 给地区角色灵体，WM095 检查拥有者与梦魔类别。部分地区在规格按“未标颜色”统计，同样随搭配阵营入批。

| 首用阵营 | 联测牌 | 场景 | 随批卡 ID |
| --- | --- | --- | --- |
| 梦境行者 | JZ64 | 地区授予灵体后观察进场及封印 | DQBQ03 |
| 梦境行者 | CQ32 | 主动发起隐秘对抗，核对展示加值和胜后控制权 | WM083 |
| 梦境行者 | WM066 | 由拥有者的梦境、梦魔、幽灵获得传闻并进入封印链 | WM095 |
| 梦境行者 | BQ100 | 同一封印角色的打出权限与每回合限次 | TEST042 JC119 |
| 梦境行者 | WM068 | 检查封印、宿主离场与地区势力 | WM080 DQWM004 |
| 梦境行者 | CQ33 | 每席选择、控制权转移及各自的牌区 | WM084 WM076 DQBQ06 |
| 梦境行者 | BQ098 | 展示牌加减值、重复对抗与秘社标志的席位 | BQ102 DQCQ01 DQCQ03 DQWM003 DQBQ05 WM093 XG41 |
| 梦境行者 | JC111 | 目标玩家检视与私有牌序 | WM090 MSBQ04 DQBQ04 |
| 梦境行者 | WM071 | 封印或打出后的传闻、洗回与展示窗口 | WM098 WM081 WM089 |
| 梦境行者 | WM065 | 地区跳步、逆转比较及对抗奖励 | JZ75 XQ51 DQWM005 |
| 帷幕守望 | MSLC01 | 防暴构装体的候选版本、目标地区与心灵领域 | CQ36 LC18 |
| 帷幕守望 | XG01 | 打出法术或赢得对抗后产生的并列触发 | BQ106 CQ37 TK004 |
| 帷幕守望 | CQ02 | 顶牌检索与每席搜索/禁止搜索 | DQBQ01 DQBQ02 DQBQ08 DQBQ09 JZ72 BQ103 |
| 帷幕守望 | JZ04 | 同地区迁移与地区类别 | JC117 DQCQ02 |
| 帷幕守望 | CQ01 | 工程师、设施和可变能力图标 | CQ39 CQ35 |
| 帷幕守望 | WM008 | 不可响应、终止及现身时支付 | LC28 WM094 |
| 帷幕守望 | BQ005 | 暗藏者/资产/附属的横置与锁定目标 | JC122 JC123 WM078 |
| 帷幕守望 | WM010 | 推进、顶牌及秘社上计划的结附 | WM077 WM092 XG42 |
| 帷幕守望 | BQ010 | 检视秘密计划并对特定席弃牌 | CQ34 XG43 |
| 圣贤 | JC077 | 隐匿伤害、创伤、防止与改向 | JC121 LC27 XG44 |
| 圣贤 | JC080 | 按实际抓牌数量触发、势力与秘社标志 | WM088 DQBQ07 DQWM002 XG45 |
| 圣贤 | JC082 | 借阅/收藏所授予的图标及操控者的收益 | JC115 JC120 |
| 圣贤 | BQ071 | 死亡后回到原地区及延迟返场 | JC124 WM087 JC133 |
| 圣贤 | LC14 | 防护状态和先兆使用资源 | LC29 JC127 |
| 圣贤 | LC15 | 阴牌与法术、封印和神社地区 | JZ71 JZ73 |
| 圣贤 | WM050 | 印刷/获得图标与结附牌的修正 | XG36 XG37 XG38 XG39 |
| 圣贤 | XQ32 | 赢取、计分及胜利门槛改变 | DQWM001 DQXQ01 |
| 猎魔人 | BQ017 | 从墓地取装备、回收转附；LC26 用 XQ52 无知路人付费 | BQ110 BQ111 LC25 LC26 TEST027 WM086 XQ52 |
| 猎魔人 | JZ21 | 纹身的检索、结附及宿主额外类别 | JZ70 JZ76 |
| 猎魔人 | JC019 | 武器授予的伤害、攻击参与及禁用 | CQ38 WM096 XG47 |
| 猎魔人 | JC022 | 地区行动、参与者、赢得对抗后的触发 | XG46 XG48 DQBQ10 |
| 猎魔人 | JC017 | 每席牺牲附属及目标角色上的附属移除 | JC113 BQ108 JC135 XQ50 |
| 猎魔人 | JZ19 | 移动进场观察与地区授予屏障的抑制 | WM082 |
| 猎魔人 | WM016 | 暗藏者被检视时的反应 | JZ68 |
| 猎魔人 | WM013 | 费用与地区行动、弃置和资产支付 | JC134 JC128 JZ69 |
| 猎魔人 | MSLC02 | 战役中的遭遇、利用及地区进入顺位 | DQXQZY02 DQXQZY03 |
| 王座会 | BQ041 | 弃牌、防护与地区毁灭事件 | XG40 |
| 鸣钟教派 | BQ043 | 首个具名核心的任务检索、赢取及生成触手，联测任务牌各印次 | BQ112 BQ113 BQ114 BQ115 BQ116 BQ117 |
| 鸣钟教派 | JZ36 | 时间标志的转移及移除 | WM091 WM097 |
| 国家机构 | BQ058 | 从任务牌库候选连到实际任务地区和核心 | BQ107 BQ109 |
| 国家机构 | MSLC03 | 支援牌库、城市地区和无知路人 | MSLC06 WM079 |
| 方碑序列 | BQ095 | 研究设施结附、设施减费与总部 | BQ105 |
| 方碑序列 | CQ27 | 牺牲多个角色后的从库进场 | WM085 |

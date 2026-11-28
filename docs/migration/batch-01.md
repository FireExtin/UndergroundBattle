# 第 01 批 · 梦境行者（15 张）

顺序沿阶段 3 批次表，包含同批中立牌。整卡须能表达全部印刷能力，公开验收与构筑资格沿 STATUS。逐项缺口对应 inventory.json 的 requiredCapabilities。

纯 JSON 15、补参数 0、需新原语 0、需定制钩子 0

| 卡／原图 | 现在可复用 | 整卡尚缺 | 参数、作用对象与规则选择 |
| --- | --- | --- | --- |
| [JZ62 幻境之茧](../../resource/ymsj-fun.github.io/cards/JZ62%20%E5%B9%BB%E5%A2%83%E4%B9%8B%E8%8C%A7.jpg) | immobile、enter 与 search（expansion.json） | 私有内核已完成 | 本人全库，印刷费用≤3、紫色、非人类角色，最多一张，封印在来源原实例上并洗牌。宿主响应后失效沿已有处置。 |
| [WM066 原初牧者贝拉斯克斯](../../resource/ymsj-fun.github.io/cards/WM066%20%E5%8E%9F%E5%88%9D%E7%89%A7%E8%80%85%E8%B4%9D%E6%8B%89%E6%96%AF%E5%85%8B%E6%96%AF.jpg) | observed(sealed, subject/host)、assetColor、generate.region.target、两项 selfWithSecrecy 授予 | 私有内核已完成 | 同一封印只触发一次。自己被封印时要带出场前身份；另一张牌须封印在自己操控的角色或附属上。触发及结算均查本席紫色资产图标，结算仍有紫图标才在原目标地区生成一个梦魔。月形灵体和月形传闻分别随本人秘社隐秘标志开关。 |
| [TK002 黄昏界域](../../resource/ymsj-fun.github.io/cards/TK002%20%E9%BB%84%E6%98%8F%E7%95%8C%E5%9F%9F.jpg) | attachTo(region)、hostSubtypes(黄昏、异界) | 私有内核已完成 | 黄昏界域是独有附属指示物，宿主为目标地区，离场时解除结附；存在期间在原类别上叠加黄昏、异界两类，移除时仅收回本来源的贡献。生成方的费用和时点归生成方。 |
| [XQ42 幻华](../../resource/ymsj-fun.github.io/cards/XQ42%20%E5%B9%BB%E5%8D%8E.jpg) | attachTo(region)、retreat、enter → draw | 私有内核已完成 | 结附目标地区，进场由操控席正常抓一张并发出抓牌事件。该地区被赢取时撤回到拥有者手上；由地区结附的离场处理接入撤回。 |
| [JC098 陷入疯狂的人群](../../resource/ymsj-fun.github.io/cards/JC098%20%E9%99%B7%E5%85%A5%E7%96%AF%E7%8B%82%E7%9A%84%E4%BA%BA%E7%BE%A4.jpg) | public、forbid(investigation) | 私有内核已完成 | 来源正面在场期间，只略过其当前地区的调查对抗及该次奖励。战斗、势力及别的地区照常；来源移动或离场后按当时局面判定。 |
| [JC099 徘徊的鬼魂](../../resource/ymsj-fun.github.io/cards/JC099%20%E5%BE%98%E5%BE%8A%E7%9A%84%E9%AC%BC%E9%AD%82.jpg) | spirit、reveal、range(SourceRegion)、seal(deckTop)、domains(sealedEnemy, sourceReady) | 私有内核已完成 | 从本人牌库顶取一张，封在同地区的目标敌方角色上，不展示剩余牌或洗牌。持续项覆盖全场有封印牌的敌方角色，来源须正面就绪；只屏蔽魔法领域，不改能力图标。 |
| [JC100 尖牙幻象](../../resource/ymsj-fun.github.io/cards/JC100%20%E5%B0%96%E7%89%99%E5%B9%BB%E8%B1%A1.jpg) | spirit、reveal、同地区 seal(source)、sealed/characterHost、apply.optionalAssets、hostDefenseUntilTurnEnd | 私有内核已完成 | 可把自己从场上封印到同地区目标角色。无论是谁造成自身被封印，由原操控席在触发结算中选择支付1；成功则原宿主防御−1至回合末。官方 FAQ 明定防御1时消灭宿主，尖牙幻象回拥有者手上。 |
| [JC101 直视深渊](../../resource/ymsj-fun.github.io/cards/JC101%20%E7%9B%B4%E8%A7%86%E6%B7%B1%E6%B8%8A.jpg) | attachTo(character)、hostPrintedText、domains(host) | 私有内核已完成 | 结附目标角色，持续期间空白其印刷文本框并移除全部领域，外部授予的能力照常可用，保留能力栏黑白图标。解绑恢复；已进入堆叠的效果按原结算。 |
| [JC108 乔治·帕佐，织梦人](../../resource/ymsj-fun.github.io/cards/JC108%20%E4%B9%94%E6%B2%BB%C2%B7%E5%B8%95%E4%BD%90%EF%BC%8C%E7%BB%87%E6%A2%A6%E4%BA%BA.jpg) | assets(1)、exhaustSource、seal(deckTop)、sealedEnemyStepReady | 私有内核已完成 | 本人牌库顶一张封在任一目标角色上，不洗牌。来源在场期间，所有有封印牌的敌方角色只在重置步骤不能重置；来源已横置仍生效，其他效果重置照常。 |
| [JC109 沉沦的巴德勒](../../resource/ymsj-fun.github.io/cards/JC109%20%E6%B2%89%E6%B2%A6%E7%9A%84%E5%B7%B4%E5%BE%B7%E5%8B%92.jpg) | endStep、search(spirit + character)、combatPerSeal | 私有内核已完成 | 结束步骤由本席检索。封在本人这张来源上每张牌持续提供一枚永久战斗黑刀，按当前张数重算；印刷图标和先手白刀分开。 |
| [JC110 闲人的绿地](../../resource/ymsj-fun.github.io/cards/JC110%20%E9%97%B2%E4%BA%BA%E7%9A%84%E7%BB%BF%E5%9C%B0.jpg) | spirit、hand、assets(4)、seal(source)、sealed/characterHost、chooseHostReadiness | 私有内核已完成 | 手牌标准行动中支付4并指定角色；结算合法则把自身封在目标上，响应后不合法则依官方 FAQ 入墓。被封印时，可跳过，或对同一原宿主横置／重置。 |
| [CQ32 巡游的里戈莱托](../../resource/ymsj-fun.github.io/cards/CQ32%20%E5%B7%A1%E6%B8%B8%E7%9A%84%E9%87%8C%E6%88%88%E8%8E%B1%E6%89%98.jpg) | rumor、mysticContest(shownBonus)、mysticWin、seal(graveyard, controlUntilTurnEndIfSubtype) | 私有内核已完成 | 进场发起一次对抗，仅本次、本人展示的梦魔+2。每当本人参赛并胜出，从本人墓地选择一张牌，封至声明的敌方角色；所封为梦魔才取得宿主控制至回合末。不能把队友参赛或展示算给自己。 |
| [WM083 隐秘对抗](../../resource/ymsj-fun.github.io/cards/WM083%20%E9%9A%90%E7%A7%98%E5%AF%B9%E6%8A%97.jpg) | nonAsset、mysticBonus(4)、play → mysticContest | 私有内核已完成 | 行动开启一次普通隐秘对抗，沿用现有席位、选择、展示、计值及清场。+4 属于本卡作为展示牌时的印刷值，发动该行动不会另加4。 |
| [DQBQ03 集体潜意识之海](../../docs/factions/recovered-originals/DQBQ03%20%E9%9B%86%E4%BD%93%E6%BD%9C%E6%84%8F%E8%AF%86%E4%B9%8B%E6%B5%B7.png) | grants.keyword(spirit, regionCharacters)、regionWon、move(otherRegionCharacters → ownerHand) | 私有内核已完成 | 在场期间给本地区角色双方均授予灵体；赢取后从所有其他地区收集角色，按各自拥有者回手，沿用生成物离场。排除被赢取的原地区；角色与暗藏者依类别区分。 |
| [WM095 午夜电台](../../resource/ymsj-fun.github.io/cards/WM095%20%E5%8D%88%E5%A4%9C%E7%94%B5%E5%8F%B0.jpg) | attachTo(ownSociety)、rumor、grants.keyword(rumor, ownedSubtypes) | 私有内核已完成 | 本卡自身具有传闻，只结附本方秘社。对本人拥有的梦境、梦魔、幽灵牌按类别或集授予传闻，包括手牌；被他人操控不改拥有者，队友持有的牌不受益。 |

## 补哪些能力能完成最多张

以一项可验收能力为一个预算单位，枚举本批整卡缺口的并集。表中列每次能多完成整卡的最小预算，同预算、同收益按能力名称取一组代表。预算从 acd2da7e 的剩余缺口起算。结附仅计各卡仍需的宿主限制或选择。

| 能力预算 | 最多整卡数 | 一组最优组合 | 该组合完成的卡 |
| --- | --- | --- | --- |
| 0 | 15 | 无需增补 | JZ62 WM066 TK002 XQ42 JC098 JC099 JC100 JC101 JC108 JC109 JC110 CQ32 WM083 DQBQ03 WM095 |

### 单项复用顺序

| 能力 | 涉及张数 | 只补本项即可新增的整卡 | 涉及的卡 | 参数与规则选择 |
| --- | --- | --- | --- | --- |

## 裁定依据与已定边界

原图和官方 FAQ 优先，其次为 Underworld 本卡 FAQ，最后参考 UnderWorldPro。两项已有官方答复：JC100 支付在效果中，防御为1时消灭宿主并还回尖牙幻象；JC110 手牌行动的原目标失效，来源入墓。JC098 的黑刀、JC109 每张封印牌所给的黑刀及 CQ32 的星辰领域依原图。 [官方勘误及释疑，印刷第4–5页](../../resource/ymsj-fun.github.io/public/docs/隐秘世界勘误及释疑.pdf#page=4) · [已裁定逐图差异](rulings-梦境行者.md)

| 卡 | 原图／官方 FAQ | 下级来源 | 用户已定（2026-11-28） |
| --- | --- | --- | --- |
| WM066 | “当……被封印……时，若你的资产区具有紫色图标”。未找到明确规定响应期间失去紫图标的本卡官方释疑。 | [Underworld 计划](https://github.com/SuezKrish/Underworld/blob/ff0d92026b9f4523fea9e9a15596aa9d6f90890f/data/automation-manifest.json) 对自身和观察各放一次 purple-assets 条件，本卡 FAQ 为空。 [Pro 卡文](https://github.com/RETORETO/UnderWorldPro/blob/0d60c78b68697867697f20f0c171e41445735cc4/Cards/Data/PlayerCards/WM/WM066_yuanchumuzhebeilasikesi.tres) 无专属脚本。 | 触发时和结算时都检查本席资产区的紫色图标。结算时已没有紫色图标则不生成梦魔。 |
| JC101 | 仅写宿主的印刷文本框空白，明确保留能力栏图标；本卡官方 FAQ 未见外部授予能力的例子。 | [Underworld 计划](https://github.com/SuezKrish/Underworld/blob/ff0d92026b9f4523fea9e9a15596aa9d6f90890f/data/automation-manifest.json) 为 blank-host-text，本卡 FAQ 为空。 [Pro 效果](https://github.com/RETORETO/UnderWorldPro/blob/0d60c78b68697867697f20f0c171e41445735cc4/Cards/Effects/PlayerCards/JC/JC101_zhishishenyuan.cs) 关闭印刷能力，已入栈者照常结算。 | 只空白宿主的印刷文本框。外部授予的能力照常可用，能力栏图标保留。 |

DQBQ03 的其他地区以赢取的原地区为排除项。 [Underworld 地区结算](https://github.com/SuezKrish/Underworld/blob/ff0d92026b9f4523fea9e9a15596aa9d6f90890f/engine/environment.mjs#L425)

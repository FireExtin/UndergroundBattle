# 四人局的卡面用词

清单 432 张中有 **367 张**的卡文或牌型命中下表。词条交叠，一张牌可以同时列在多行。席位 0、1 同队，2、3 同队。隐私按席，队友可以讨论，私有手牌和检视结果各归其席。 [engine.rs 第 123 行](../../rust-game/src/engine.rs#L123) · [《霸权说明书》团队规则](../../organized_content/rules/霸权说明书.md#其他注意事项)

## 词义与逐卡索引

| 词面 | 四席含义 | 代码证据 | 命中的清单卡 |
| --- | --- | --- | --- |
| 你／本方 | 效果的发动者或来源操控席；本方角色看操控者，本方牌库、秘社和手牌取该席。 | [resolution.rs 第 115 行](../../rust-game/src/resolution.rs#L115) | BQ001 BQ002 BQ003 BQ004 BQ005 BQ006 BQ007 BQ008 BQ009 BQ010 BQ011 BQ012 BQ013 BQ014 BQ015 BQ016 BQ017 BQ018 BQ019 BQ020 BQ021 BQ023 BQ024 BQ025 BQ027 BQ031 BQ032 BQ033 BQ036 BQ038 BQ041 BQ043 BQ044 BQ045 BQ046 BQ047 BQ048 BQ049 BQ050 BQ051 BQ052 BQ053 BQ055 BQ056 BQ058 BQ060 BQ061 BQ062 BQ063 BQ065 BQ066 BQ067 BQ068 BQ069 BQ070 BQ071 BQ072 BQ074 BQ075 BQ076 BQ082 BQ084 BQ086 BQ088 BQ095 BQ096 BQ097 BQ098 BQ100 BQ101 BQ102 BQ103 BQ105 BQ106 BQ107 BQ109 BQ110 BQ111 BQ112 BQ113 BQ114 BQ115 BQ116 BQ117 CQ01 CQ02 CQ03 CQ04 CQ06 CQ09 CQ10 CQ12 CQ13 CQ14 CQ20 CQ21 CQ22 CQ23 CQ27 CQ29 CQ31 CQ32 CQ33 CQ34 CQ36 CQ37 CQ38 CQ39 DQBQ05 DQCQ01 DQWM001 DQWM004 DQXQZY02 JC009 JC012 JC021 JC022 JC024 JC025 JC026 JC053 JC072 JC077 JC079 JC080 JC081 JC082 JC083 JC097 JC099 JC100 JC105 JC108 JC109 JC110 JC115 JC117 JC119 JC120 JC121 JC133 JZ01 JZ03 JZ04 JZ05 JZ07 JZ09 JZ10 JZ11 JZ13 JZ14 JZ15 JZ16 JZ18 JZ19 JZ20 JZ21 JZ38 JZ42 JZ51 JZ53 JZ56 JZ62 JZ63 JZ66 JZ70 JZ71 JZ72 JZ73 JZ76 LC02 LC05 LC08 LC09 LC10 LC11 LC13 LC15 LC16 LC17 LC18 LC26 LC29 MSBQ01 MSBQ02 MSBQ03 MSBQ04 MSCQ01 MSCQ02 MSJC10 MSJC12 MSJC13 MSJC15 MSJC16 MSJC17 MSJZ01 MSJZ02 MSJZ03 MSJZ04 MSLC01 MSLC02 MSLC03 MSLC04 MSLC05 MSLC06 MSWM01 MSWM02 MSWM03 MSWM04 TEST015 TEST027 TEST034 TEST042 TEST043 TEST052 TK004 TK010 WM001 WM004 WM005 WM006 WM007 WM009 WM010 WM011 WM012 WM013 WM014 WM015 WM017 WM018 WM019 WM021 WM022 WM027 WM032 WM036 WM037 WM043 WM044 WM045 WM046 WM047 WM049 WM051 WM052 WM053 WM054 WM055 WM058 WM060 WM061 WM066 WM067 WM068 WM069 WM070 WM071 WM072 WM074 WM076 WM077 WM079 WM081 WM084 WM085 WM086 WM087 WM088 WM091 WM092 WM093 WM094 WM095 WM097 XG01 XG02 XG04 XG05 XG06 XG07 XG08 XG09 XG11 XG14 XG16 XG17 XG18 XG21 XG22 XG23 XG24 XG30 XG32 XG33 XG34 XG35 XG38 XG39 XG40 XG41 XG45 XG46 XG48 XQ05 XQ06 XQ08 XQ09 XQ10 XQ11 XQ13 XQ15 XQ28 XQ29 XQ30 XQ31 XQ32 XQ35 XQ50 ZHMSJZ02 |
| 操控者／控制者 | 按当前或事件指定的操控席判断。借走敌方角色会改变它的操控关系。 | [control.rs 第 126 行](../../rust-game/src/control.rs#L126) | BQ024 BQ050 CQ01 CQ14 CQ20 CQ32 CQ33 CQ39 DQBQ01 DQBQ06 JC124 JZ16 JZ18 JZ68 MSJC10 MSJZ02 WM006 WM027 WM031 WM045 WM058 WM076 WM086 WM094 XG33 XQ13 XQ20 |
| 拥有者 | 卡的原拥有席。移回其拥有者的手、牌库或墓地时按 owner，交给他人操控后依旧如此。 | [mystic_contest.rs 第 329 行](../../rust-game/src/mystic_contest.rs#L329) | BQ033 BQ063 BQ070 BQ073 BQ084 BQ095 BQ100 CQ04 CQ38 DQBQ01 DQBQ03 DQBQ06 DQWM004 JC079 JC119 JC124 JC128 JZ06 LC29 MSWM01 TEST042 WM004 WM008 WM010 WM027 WM051 WM054 WM071 WM095 WM098 XG03 XG04 XQ02 XQ04 XQ15 XQ29 XQ30 XQ33 XQ42 ZHMSJZ02 |
| 友方／队友／本队 | 友方含自己和同队另一席；队友仅为同队另一席。隐秘选择各自提交。 | [resolution.rs 第 690 行](../../rust-game/src/resolution.rs#L690) | 本次卡面无直接用词 |
| 对手／对方／敌方 | 敌方范围按异队判断。“目标敌方玩家”在其中指定一席；“所有敌方角色”取两个敌席操控的所有合格角色。 | [wm027.rs 第 12 行](../../rust-game/src/wm027.rs#L12) | BQ031 BQ041 BQ044 BQ050 BQ056 BQ075 BQ086 BQ098 CQ02 CQ03 CQ32 CQ33 CQ34 CQ36 DQXQZY02 DQXQZY03 JC011 JC017 JC021 JC023 JC053 JC099 JC108 JC119 JC128 JZ01 JZ03 JZ13 JZ39 JZ68 LC02 MSJC12 MSLC01 MSLC05 WM006 WM014 WM019 WM027 WM054 WM058 WM063 WM072 WM076 WM078 WM087 WM092 WM098 XG04 XG05 XG16 XG19 XG23 XG30 XG31 XG33 XG38 XG40 XG45 XQ10 XQ31 ZHWM026 |
| 双方 | “双方秘社”覆盖两队各仍在局的秘社；逐个读取秘社标志。“双方可发动”开放给两队，卡面另印的次数或费用单独处理。 | [batch4_omega.rs 第 140 行](../../rust-game/src/batch4_omega.rs#L140) | DQCQ03 DQWM002 DQWM003 JZ72 WM050 WM067 WM093 XG18 XG46 |
| 每位／所有玩家 | 每个存活席各执行一次，通常从座位 0 顺序处理；有从发动者起的独立操作。无合法候选的席按该效果跳过。 | [resolution.rs 第 1158 行](../../rust-game/src/resolution.rs#L1158) | BQ047 BQ108 CQ33 DQBQ01 DQBQ02 DQBQ04 DQBQ05 DQBQ06 DQBQ07 DQBQ08 DQBQ09 DQBQ10 DQCQ01 DQWM004 DQXQ01 JC113 JC134 JZ66 LC04 TEST015 WM031 WM036 WM061 WM084 ZHMSJZ02 |
| 目标／任一玩家 | 指定玩家是单席目标，无关系限制时可以选择自己、队友或敌人。“有玩家／该玩家”取实际事件席。 | [resolution.rs 第 687 行](../../rust-game/src/resolution.rs#L687) | BQ010 BQ031 BQ033 BQ041 BQ086 CQ10 CQ34 DQBQ01 JC111 JC128 JZ39 JZ66 JZ68 MSBQ04 MSJC12 WM022 WM045 WM054 WM076 WM090 WM093 XG33 XG43 XG46 XQ02 XQ29 |
| 其他玩家 | 包括队友。CQ10 比手牌按其余各席逐一比较。 | [cq10.rs 第 79 行](../../rust-game/src/cq10.rs#L79) | CQ10 |
| 你赢得／你所展示 | 存活席参加，逐人展示，再将点数按队求和。本人参加且所在队获胜可满足个人胜利触发；并列没有胜方。展示牌与获胜者都保留席位身份。 | [wm027.rs 第 11 行](../../rust-game/src/wm027.rs#L11) | BQ001 BQ010 BQ027 BQ031 BQ036 BQ038 BQ043 BQ055 BQ058 BQ062 BQ068 BQ072 BQ082 BQ098 BQ113 CQ09 CQ13 CQ22 CQ31 CQ32 CQ33 CQ34 CQ37 JC022 JC072 JC082 LC11 MSBQ02 MSBQ04 MSCQ01 MSCQ02 MSJZ03 MSWM01 TEST027 TEST052 TK004 WM001 WM004 WM005 WM007 WM009 WM010 WM014 WM016 WM021 WM027 WM032 WM036 WM037 WM043 WM044 WM061 WM069 WM076 XG09 XG41 XG48 XQ32 |
| 高于敌方玩家 | 本人隐秘等级严格高于每一名存活敌人。CQ33 和 XG33 沿 CQ24；XG33 第一段另选一名承担创伤。 | [import20_carmen.rs 第 62 行](../../rust-game/src/import20_carmen.rs#L62) | CQ02 CQ33 XG04 XG23 XG33 XG38 XG40 |
| 敌方秘社／隐秘奖励 | 通常先辨认量词。XG19 检查任一敌席拥有两枚暴露；隐秘胜利的普通暴露奖励另有固定对位（0↔2、1↔3），对位淘汰即无该选项。 | [mystic_contest.rs 第 343 行](../../rust-game/src/mystic_contest.rs#L343) | BQ050 WM063 XG19 XG45 |
| 先手 | 两人共享先手队身份，检查本队是否为先手队；抓牌或支付仍归发动该效果的一席。 | [resolution.rs 第 2368 行](../../rust-game/src/resolution.rs#L2368) | JZ21 MSBQ04 MSJC17 MSJZ02 MSLC01 MSLC05 ZHMSJZ02 |
| 赢得地区／计分 | 地区胜方与对局胜负按队；仍应保留执行者、牌的拥有者及卡文点名的计分范围。四人局常规胜利阈值为 10。 | [engine.rs 第 1304 行](../../rust-game/src/engine.rs#L1304) | BQ031 BQ043 BQ058 BQ082 BQ113 BQ114 BQ115 BQ116 CQ13 CQ31 CQ32 CQ33 CQ37 CQ39 JC022 JC072 JC079 JC082 LC11 MSBQ02 MSCQ02 MSJZ03 TEST027 WM005 WM010 WM014 WM027 WM032 WM044 WM049 WM069 XQ32 |
| 势力标志 | 地区上的势力标志按队共享。由卡文指定的玩家选择、放置或付出，地区内读写相应队伍的数量。 | [engine.rs 第 2864 行](../../rust-game/src/engine.rs#L2864) | BQ049 BQ066 BQ109 BQ117 CQ10 CQ13 DQXQZY02 DQXQZY03 JC053 JC080 JC127 JC128 JZ06 JZ73 JZ76 LC16 MSLC04 WM032 WM058 WM060 WM068 WM072 WM084 XG14 XG46 XQ08 |
| 行动步骤 | 同队共享行动步骤。CQ30 的敌方行动步骤指敌队的行动窗口；各卡自身的发动者仍独立。 | [engine.rs 第 252 行](../../rust-game/src/engine.rs#L252) | BQ073 JC021 JC117 XQ08 |
| 危机方／支援／支线 | 战役专用主体或牌区在普通四席内没有通用映射。按文区分危机方、持有支援牌库者、完成支线者。 | 已裁定，见下表 | DQXQZY02 DQXQZY03 LC13 MSLC01 MSLC02 MSLC03 MSLC04 |

两名敌人各持一张手牌时，指定其中一名玩家只访问被指定者。CQ24 的隐秘等级比较读取每个敌人的个人数值。XG19 检查的是任一敌方秘社是否达到暴露门槛；普通隐秘对抗奖励另查对位。 [import20_carmen.rs 第 62 行](../../rust-game/src/import20_carmen.rs#L62) · [xg19.rs 第 11 行](../../rust-game/src/xg19.rs#L11) · [mystic_contest.rs 第 343 行](../../rust-game/src/mystic_contest.rs#L343)

“你赢得”需要该席实际参加且其队获胜；若首次胜利与展示牌类别都有限制，还要看这一席展示的卡。结算通常将展示牌按各自拥有者洗回。地区或秘社效果若要改去向，须保留个人归属。 [mystic_contest.rs 第 166 行](../../rust-game/src/mystic_contest.rs#L166) · [mystic_contest.rs 第 314 行](../../rust-game/src/mystic_contest.rs#L314) · [wm027.rs 第 11 行](../../rust-game/src/wm027.rs#L11)

“各发动一次”的 DQCQ03、DQWM003 已由文面限定为各席一次；WM093 的开启权限属于双方，行动本身另须横置。XG46 原图有“各”，规格漏字；已定每名存活玩家每回合各一次。WM050 的“双方秘社”可沿 XG18 的全场存活秘社口径累计。 [batch4_omega.rs 第 140 行](../../rust-game/src/batch4_omega.rs#L140) · [XG18 已有项目裁定](../rules/XG18_ASSET_PLAY_AND_RENOWN_2026-10-22.md)

## 已裁定

用户已定（2026-11-27）：按建议

| 问题 | 涉及的卡 | 定法 |
| --- | --- | --- |
| 敌方展示减值 | BQ098 | 每名敌人展示的每张牌各减一，再按队合计。 |
| 血肉之屋的选择顺序 | CQ33 | 从座位 0 起，存活玩家依次选择并封印，再由下一席处理。 |
| 对手手牌比较 | MSLC05 | 本人的手牌数须严格大于每名存活敌人的手牌数。 |
| 共用附属的限次 | XG46 | 每名存活玩家各有每回合一次的发动次数。 |
| 战役角色归属 | MSLC01、MSLC02、MSLC03、MSLC04、LC13、DQXQZY02、DQXQZY03 | 危机方、支援牌库与支线沿用战役专用身份和独立牌区，普通四人局不指定危机方。 |

逐席牺牲有独立项目先例。CQ33 的动作是封印，参考库让双方同时秘密选择；可见信息和后续可选对象都会因顺序而改变。 [resolution.rs 第 1158 行](../../rust-game/src/resolution.rs#L1158) · [WM036 项目裁定](../rules/project-rulings.md)

## 第 02–08 批新增用词

| 原图用词 | 有明文或既有裁定的四席读法 | 卡 ID |
| --- | --- | --- |
| 你在隐秘对抗时获得 +X | 每个效果给实际参与的发动席一次个人加值，再和队友合计。印有「你所展示的牌」时加给该席展示牌。 | WM006、WM092；对照 BQ001、CQ37 |
| 每位玩家自他的牌库／双方玩家不能从自己的牌库寻找牌 | 所有在局席分别使用各自的库、展示要求和私密选择。只禁止搜自己库时仍可按明文搜敌库。 | DQBQ02、DQBQ08、DQBQ09、JZ72 |
| 遏制 X，选择目标玩家 | 基本手册印刷第3页允许选择一名玩家，由该席决定从地区移除其队共有势力。 | BQ009、JC009、XQ02 |

[《霸权》印刷第21页（团队加值、计分及用词）](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22) · [基本手册印刷第3页（遏制）](../../resource/ymsj-fun.github.io/public/docs/隐秘世界规则手册.pdf#page=5)

### 已裁定的四席用词

用户已定（2026-11-28）：按建议

| 原图用词 | 卡 ID | 裁定事项 | 定法 |
| --- | --- | --- | --- |
| 横置本地区的一个角色／双方玩家各发动一次 | DQCQ03 DQWM003 | 地区行动的横置费用 | 允许发动席横置地区内任一席的就绪角色；各席各限一次。原图没有限定本方。 |
| 每位玩家选择一项或多项，并各自进行 | WM084 | 多选模式、墓地目标与共用势力 | 从席0逐席选择并按印刷顺序执行。选第三项先锁该席墓地原目标，再移两枚共用势力。 |
| 本地区所有角色的声望额外触发一次 | DQWM005 | 额外声望的次数 | 最后一次势力对抗与赢区处理后，按队比较一次声望，胜方有两次独立可选机会。 |
| 本方计分区内／视作你操控一个附属 | CQ39 | 计分区视同附属的用途 | 仅在该计分席的操控和类别计数中视作一个附属。它不能被指定、牺牲或结附。 |
| 敌方角色数量大于本方／敌方角色最多 | MSLC01 | 敌方角色数量与敌人最多的地区 | 敌队合计与发动席本人比较；逐地区也合计敌人，并列由发动席选。沿用已定的战役身份。 |
| 对手在非抓牌步骤抓牌／你可以抓等量 | WM006 | 多个对手各抓若干时的触发 | 两敌各自产生可选跟抓，按各自实际抓数。队友抓牌及单纯入手均不触发。 |

[第 02–04 批逐源依据](dreamwalker-02-04.md#已裁定) · [第 05–08 批逐源依据](rulings-帷幕守望.md#已裁定)

## 第 09–12 批新增用词

| 原图用词 | 卡 ID | 有手册或既有裁定的四席读法 |
| --- | --- | --- |
| 你赢取本地区／你的计分区或资产区 | JC079、JC120 | 本方势力按队共用，达到地区门槛的放置者是赢取席。只在其本人操控本牌时触发，去向也是该席。 |
| 在敌方秘社上／放置于地区一 | XG45、BQ075 | 沿 WM027 单数敌方选择一名在局敌人。全场共用五个编号地区，地区一按桌面编号；效果放置距离依《霸权》第21页。 |
| 移回场上／所有本回合死亡的圣贤角色 | BQ071、LC09、WM087、XQ30 | 返场按拥有者操控，明确另有指定时按卡文；全体死亡清单可含四席，回手去各牌拥有者。 |

[renown.rs 第 62 行](../../rust-game/src/renown.rs#L62) · [WM027 项目裁定](../rules/project-rulings.md) · [基本手册「拥有者」](../../organized_content/rules/隐秘世界规则手册.md) · [《霸权》第21页](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22)

### 圣贤已裁定的四席用词

用户已定（2026-11-28）：按建议

| 原图用词 | 卡 ID | 裁定事项 | 定法 |
| --- | --- | --- | --- |
| 具有标志的角色死亡／勒梅离场后仍生效 | JC124 | [多枚哲人石与多个勒梅产生几次强制触发](rulings-圣贤.md#sage-1) | A。由死前操控席处理一个强制触发，原墓地对象仅复活一次，由拥有者在原地区操控。 |
| 你的手牌比对手更多，则所有黄昏界地区…… | MSLC05 | [「黄昏界地区」是否包括天然黄昏地区](rulings-圣贤.md#sage-7) | A。天然与被赋予黄昏的地区均适用。手牌比较直接沿用逐敌严格大于裁定。 |
| 本局游戏中，你获胜所需的分数减少2 | DQWM001 | [「你获胜所需的分数」在团队中归谁、何时生效](rulings-圣贤.md#sage-10) | A。赢取席可发动，结算时本队10变8并检查胜利，本局保留，即使该席随后淘汰；不在其计分区加2分。 |
| 每位玩家各展示……他可以……否则需…… | DQXQ01 | [偶数牌拒绝作资产后是留顶还是洗库](rulings-圣贤.md#sage-11) | A。各席公开自己的顶牌后独立决定；偶数拒绝留顶，奇数洗回，0和无费用按偶数。 |

## 第 13–17 批新增用词

| 原图用词 | 卡 ID | 有依据的四席读法 |
| --- | --- | --- |
| 由赢取地区的玩家开始，每位玩家可以各…… | DQBQ10 | 从达到势力门槛的席起逐席处理各自手牌及合法宿主。 |
| 回收至你的手／移回其拥有者手，宿主获得死亡触发 | BQ110、BQ111、TEST027、CQ38 | 回手分别读附属操控席或拥有者。授给宿主的死亡能力由宿主操控席处理。 |
| 被敌方玩家检视或消灭，该玩家选择其操控的角色 | JZ68；对照 LC02 | 选实际执行检视或消灭的敌席，只能选它本人在该地区的角色。LC02 的「将被」是执行前窗口，详见 H04。 |
| 双方玩家都能发动，且每回合各只能发动一次 | XG46 | 原图有「各」，已定每个存活席各一次。胜利触发的枚数另见 H02。 |
| 你具有先手标志／你操控四个仙灵 | JZ21、MSJZ02 | 先手由整队共有；四个仙灵仅数该席本人操控的角色。 |

[《霸权》团队规则](../../resource/ymsj-fun.github.io/public/docs/霸权说明书.pdf#page=22) · [既有通用裁定](rulings-梦境行者.md#通用裁定)

### 猎魔人已裁定的四席用词

用户已定（2026-11-28）：按建议

| 原图用词 | 卡 ID | 裁定事项 | 定法 |
| --- | --- | --- | --- |
| 每当有玩家赢得隐秘对抗／该玩家的势力 | XG46 | [两位赢家均展示时俱乐部放几枚势力](rulings-猎魔人.md#hunter-2) | A。每名实际展示并获胜的存活席各触发一次，在俱乐部放本队势力。已定的各席每回合一次只限行动。 |
| 支付势力以利用／由谁取得操控权 | DQXQZY02 DQXQZY03 | [利用所付星形费用从哪里扣](rulings-猎魔人.md#hunter-5) | A。由发动席从地区选择并移足共用势力，再由本人取得操控权；鬼影另付2费。该裁定仅适用于启用遭遇的牌局。 |
| 你可以不造成战斗伤害／本方分数少于敌方 | WM014 | [谁可以用特遣组替代整队战斗伤害](rulings-猎魔人.md#hunter-6) | A。在分配前向满足触发条件的操控席询问；只可放弃一次整队伤害。一旦已替代，另一席没有剩余份额可再替代。 |
| 选择一个本方角色／本地区的另一个目标角色 | WM017 | [非目标射手何时选，如何确定本地区](rulings-猎魔人.md#hunter-7) | A。射手作为公开的非目标选择，只能是本席的另一角色；响应后需两者仍在同一地区，按射手当时的黑白刀致伤。 |
| 本方角色的黑白刀之和大于敌方／目标本方角色 | WM019 | [刀数在响应中跨过门槛时如何处理条件目标](rulings-猎魔人.md#hunter-8) | A。本人对两敌席合计。宣告时不领先才声明可选目标；结算时按现值分支，未预指目标不能临时付2加标，已声明目标失效沿 JC062。 |

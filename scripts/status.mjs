// Regenerate the human-readable roster from the live catalog and printed specifications.
import { readFileSync, writeFileSync } from 'node:fs';
import { catalog } from '../rust-game-wasm/tests/current-kernel.mjs';

const root = new URL('../', import.meta.url);
const { cards } = JSON.parse(readFileSync(new URL('docs/factions/card-specifications.json', root)));
const runtime = new Map([...catalog.cards, ...catalog.societies].map(card => [card.id, card]));
const factions = new Map(Object.entries({
  黄: '帷幕守望', 绿: '猎魔人', 蓝: '王座会', 红: '鸣钟教派', 灰: '国家机构',
  白: '圣贤', 黑: '方碑序列', 紫: '梦境行者', 中立: '中立', 无: '未标颜色',
}));
const rows = [...new Set([...Object.keys(cards), ...runtime.keys()])].sort().map(id => {
  const card = runtime.get(id), fields = cards[id]?.fields;
  const color = fields?.colorKey || card?.color || '无';
  if (!factions.has(color)) throw Error('未知阵营 ' + color + ' (' + id + ')');
  return { id, name: fields?.name || card.name, color, status: card ? (card.supported ? 0 : 1) : 2 };
});
const labels = ['已实现', '部分实现', '未实现'];
const lines = [
  '# 内核与卡牌状态', '',
  '本表由当前 WASM 的 `catalog()` 和卡牌规格生成。重新构建后运行 `node scripts/status.mjs` 可更新此页。',
  '', '## 当前内核', '',
  '| 字段 | 值 |', '| --- | --- |',
  ...['rulesVersion', 'cardPoolVersion', 'engineVersion'].map(k => `| ${k} | \`${catalog[k]}\` |`),
  '', `普通卡目录共 ${catalog.cards.length} 张，其中 ${catalog.cards.filter(c => c.supported).length} 张公开支持。秘社单列，共 ${catalog.societies.length} 张，其中 ${catalog.societies.filter(c => c.supported).length} 张公开支持。`,
  '', '运行中的宿主通过 `GET /api/catalog` 提供身份。比对已发布服务时读取该服务自己的目录。',
  '', '## 已知问题与部署', '',
  '- BQ058「控制小组」的机动与胜利后移动核心已实现。部署时的任务搜索尚待实现，公开组牌关闭。',
  '- `rust-game/data/cards.json` 顶层的 `sourceSha256` 对应早期导入的规格快照。核对当前卡面时，使用每张牌的 `sourceVerification.imagePath`、`imageSha256` 和实际原图字节。',
  '- TK011「修格斯的核心区」仅有定位记录，缺少原图，未纳入下方有卡面规格的清单。TK007 是先手标志。',
  '- 公开卡的展示图沿用缩小后的发布文件。原图以 imageSha256 核对，发布文件以 card-scans.json 中的 sha256 核对。',
  '- 工作区记录的海外 Sites 最后发布版本为 ABI112（WM057）。国内 Aliyun 冻结于 `76b1b189`（ABI95）。本地门禁覆盖 Native、组件、WASM 和本地 workerd/D1。线上发布与浏览器实战均单独验收。',
  '', '## 按阵营查卡', '',
  '本表以可交付范围分类。已实现表示当前目录公开支持；部分实现表示已登记但公开支持关闭，可能只有部分效果或尚待验收；未实现表示规格有记录而当前目录没有该 ID。地区、衍生卡和秘社均按 ID 计一次。所属阵营采用原图的颜色。',
  '', '| 阵营 | 已实现 | 部分实现 | 未实现 |', '| --- | ---: | ---: | ---: |',
];
const forColor = color => labels.map((_, status) => rows.filter(r => r.color === color && r.status === status));
for (const [color, name] of factions) lines.push(`| ${name} | ${forColor(color).map(g => g.length).join(' | ')} |`);
lines.push(`| 合计 | ${labels.map((_, i) => rows.filter(r => r.status === i).length).join(' | ')} |`);
for (const [color, name] of factions) {
  lines.push('', '### ' + name, '');
  forColor(color).forEach((group, index) => {
    lines.push(`- **${labels[index]}（${group.length}）**　${group.map(r => r.id + ' ' + r.name).join('、') || '无'}`);
  });
}
writeFileSync(new URL('docs/STATUS.md', root), lines.join('\n') + '\n');

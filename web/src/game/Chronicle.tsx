import { useState } from 'react';
import type { View } from './types';

type Entry = { turn: number; version: number; text: string };

// The whole public log of a finished game as Markdown, one section per turn: raw material for a short story.
export function chronicleText(view: View, entries: Entry[]) {
  const players = view.players.map(player => `${player.name}（团队 ${player.team + 1}${player.deckName ? ` · ${player.deckName}` : ''}）`).join('，');
  const winner = view.winnerTeam === undefined ? '无胜方' : `团队 ${view.winnerTeam + 1}：${view.players.filter(player => player.team === view.winnerTeam).map(player => player.name).join('、')}`;
  const turns = new Map<number, string[]>();
  for (const entry of entries) turns.set(entry.turn, [...(turns.get(entry.turn) || []), entry.text]);
  return [
    '# 隐秘世界 · 对局编年史', '',
    `- 对局者：${players}`,
    `- 胜者：${winner}`,
    `- 共 ${view.turn} 回合`, '',
    ...[...turns].flatMap(([turn, lines]) => [`## 第 ${turn} 回合`, '', ...lines.map(line => `- ${line}`), '']),
  ].join('\n');
}

export function download(text: string, name: string, type: string) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const link = document.createElement('a');
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

export function ChronicleExport({ view, entries }: { view: View; entries: Entry[] }) {
  const [copied, setCopied] = useState(false);
  const text = () => chronicleText(view, entries);
  const copy = async () => { await navigator.clipboard.writeText(text()); setCopied(true); };
  return <div className="hg-chronicle-export">
    <button type="button" className="hg-button" onClick={() => download(text(), `隐秘世界编年史-${new Date().toISOString().slice(0, 10)}.md`, 'text/markdown;charset=utf-8')}>导出对局编年史</button>
    <button type="button" className="hg-link-button" onClick={copy}>{copied ? '已复制' : '复制全文'}</button>
    <small>{entries.length} 条记录，按回合整理，可交给自己或 AI 改写成短篇。</small>
  </div>;
}

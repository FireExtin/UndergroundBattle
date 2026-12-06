import { useEffect, useRef, useState } from 'react';
import type { View } from './types';

// Step markers ("…对抗开始", "无人参与，跳过") stay in the full record but would drown out results here.
const noise = (text: string) => /对抗开始$|无人参与，跳过$/.test(text);

// Public log lines that arrived since the table mounted float in under the turn ladder for a few seconds.
export function ActionTicker({ log }: { log: View['log'] }) {
  const seen = useRef<number | null>(null);
  const [items, setItems] = useState<{ key: string; text: string }[]>([]);
  useEffect(() => {
    const last = log.at(-1)?.version ?? 0;
    if (seen.current === null || last < seen.current) { seen.current = last; return; }
    const fresh = log.filter(entry => entry.version > seen.current! && !noise(entry.text)).slice(-3).map((entry, index) => ({ key: `${entry.version}:${index}:${entry.text}`, text: entry.text }));
    seen.current = last;
    if (!fresh.length) return;
    setItems(list => [...list, ...fresh].slice(-3));
    setTimeout(() => setItems(list => list.filter(item => !fresh.includes(item))), 5200);
  }, [log]);
  return items.length ? <ol className="hg-ticker" aria-hidden="true">{items.map(item => <li key={item.key}>{item.text}</li>)}</ol> : null;
}

// The last few public log lines stay beside the hand, newest first; lines from the latest version glow.
export function RecentLog({ log }: { log: View['log'] }) {
  const latest = log.at(-1)?.version;
  return <ol className="hg-recent-log" aria-label="最近战报">{log.filter(entry => !noise(entry.text)).slice(-8).reverse().map((entry, index) => <li key={`${entry.version}:${index}`} title={entry.text} data-fresh={entry.version === latest || undefined}>{entry.text}</li>)}</ol>;
}

// When your action phase opens, sum up what everyone else did since your last one; dismiss by click or after a while.
export function TurnDigest({ log, turnKey, selfName }: { log: View['log']; turnKey: string; selfName?: string }) {
  const mark = useRef<number | null>(null);
  const [lines, setLines] = useState<string[]>([]);
  useEffect(() => {
    if (!turnKey) return;
    const since = mark.current;
    mark.current = log.at(-1)?.version ?? 0;
    if (since === null) return;
    const recap = log.filter(entry => entry.version > since && !noise(entry.text) && !(selfName && entry.text.startsWith(selfName))).map(entry => entry.text).slice(-7);
    setLines(recap);
    if (!recap.length) return;
    const timer = setTimeout(() => setLines([]), 12000);
    return () => clearTimeout(timer);
  }, [turnKey]);
  return lines.length ? <aside className="hg-digest" aria-label="上次行动以来"><header><b>你上次行动以来</b><button type="button" className="hg-link-button" onClick={() => setLines([])}>知道了</button></header><ol>{lines.map((line, index) => <li key={index}>{line}</li>)}</ol></aside> : null;
}

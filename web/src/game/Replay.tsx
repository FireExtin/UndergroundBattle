import { useEffect, useRef, useState, type ReactNode } from 'react';
import { ApiError, isRoomView, request } from './api';
import { download } from './Chronicle';
import type { Card, View } from './types';

type Frame = View & { faces: Card[] };
type FileData = { frames: Partial<Frame>[]; chronicle: NonNullable<View['chronicle']> };
export type Replay = { data: FileData; steps: Frame[] };

function expand(data: FileData): Replay {
  let view = {} as Frame;
  const steps = data.frames.map(change => {
    view = { ...view, ...change };
    return view;
  });
  return { data, steps };
}

export function ReplayActions({ view, token, open }: { view?: View; token?: string; open: (replay: Replay) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);
  async function load(file?: File) {
    setLoading(true);
    setError('');
    try {
      if (file) {
        const replay = expand(JSON.parse(await file.text()));
        const { steps, data } = replay;
        if (steps.at(-1)?.status !== 'finished' || !Array.isArray(data.chronicle)
          || !data.chronicle.every(e => typeof e.text === 'string' && Number.isSafeInteger(e.version))
          || !steps.every(v => isRoomView(v, { roomId: v.roomId, inviteCode: '' }) && Array.isArray(v.faces)
            && v.revealedHands?.every(h => Array.isArray(h.cards)))) throw new Error();
        open(replay);
      } else if (view) {
        const query = token ? '' : '?invite=' + encodeURIComponent(view.inviteCode);
        const data = await request<FileData>(`/api/rooms/${encodeURIComponent(view.roomId)}/replay${query}`,
          { headers: token ? { Authorization: 'Bearer ' + token } : undefined, cache: 'no-store' });
        open(expand(data));
      }
    } catch (e) {
      setError(e instanceof ApiError ? e.message : '无法读取回放，请选择本游戏导出的回放文件。');
    } finally { setLoading(false); }
  }
  return <div className="hg-chronicle-export">
    {view && <button className="hg-button" disabled={loading} onClick={() => load()}>回放本局</button>}
    <button className="hg-link-button" disabled={loading} onClick={() => input.current?.click()}>导入回放文件</button>
    <input hidden type="file" ref={input} accept=".json,application/json" aria-label="选择回放文件" onChange={e => {
      const file = e.target.files?.[0];
      if (file) void load(file);
      e.target.value = '';
    }} />
    {view && <small>回放和导出文件包含所有席位的手牌与暗牌。请谨慎分享。</small>}
    {loading && <small>正在读取回放…</small>}
    {error && <small role="alert">{error}</small>}
  </div>;
}

function perspective(frame: Frame, you: string, chronicle: FileData['chronicle']): View {
  const all = you === 'spectator';
  const faces = new Map(frame.faces.map(c => [c.instanceId, c]));
  function show<T extends Card>(card: T): T {
    const face = faces.get(card.instanceId);
    if (!face || !all && (card.controller !== you || card.kind === 'asset')) return card;
    return { ...card, ...face, name: all ? (card.kind === 'asset' ? '资产 · ' : '暗置 · ') + face.name : face.name,
      faceDown: !all && card.faceDown };
  }
  return { ...frame, you, hand: [], legalActions: [], pendingChoice: null, canPause: false, practice: undefined,
    log: chronicle.filter(e => e.version <= frame.version).slice(-150),
    revealedHands: frame.revealedHands?.filter(h => all || h.playerId === you),
    regions: frame.regions.map(r => ({ ...r, characters: r.characters.map(show) })),
    assets: frame.assets.map(show), attachments: frame.attachments?.map(show), sealedCards: frame.sealedCards?.map(show),
    headquarters: frame.headquarters?.map(h => ({ ...h, cards: h.cards.map(show) })),
    coreZones: frame.coreZones?.map(z => ({ ...z, card: z.card && show(z.card) })),
  };
}

export function ReplayPlayer({ replay: { data, steps }, close, children }: {
  replay: Replay; close: () => void; children: (view: View) => ReactNode;
}) {
  const [index, setIndex] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [you, setYou] = useState('spectator');
  const last = index === steps.length - 1;
  useEffect(() => {
    if (!playing) return;
    if (last) { setPlaying(false); return; }
    const timer = setTimeout(() => setIndex(index + 1), 1200);
    return () => clearTimeout(timer);
  }, [index, last, playing]);
  const seek = (i: number) => { setPlaying(false); setIndex(i); };
  const view = perspective(steps[index], you, data.chronicle);
  return <>
    <nav className="hg-replay-bar" aria-label="战报回放">
      <button disabled={!index} onClick={() => seek(index - 1)}>上一手</button>
      <button onClick={() => { if (last) setIndex(0); setPlaying(!playing); }}>{playing ? '暂停' : '播放'}</button>
      <button disabled={last} onClick={() => seek(index + 1)}>下一手</button>
      <span>{index + 1} / {steps.length}</span>
      <input type="range" aria-label="回放进度" min={0} max={steps.length - 1} value={index} onChange={e => seek(e.target.valueAsNumber)} />
      <select aria-label="跳转回合" value={view.turn} onChange={e => seek(steps.findIndex(s => s.turn === Number(e.target.value)))}>
        {[...new Set(steps.map(s => s.turn))].map(t => <option key={t} value={t}>第 {t} 回合</option>)}
      </select>
      <select aria-label="回放视角" value={you} onChange={e => setYou(e.target.value)}>
        <option value="spectator">全视野</option>
        {view.players.map(p => <option key={p.id} value={p.id}>{p.seat + 1} 席 · {p.name}</option>)}
      </select>
      <button title="文件包含所有席位的手牌与暗牌" onClick={() => download(JSON.stringify(data), '隐秘世界回放.json', 'application/json')}>导出回放文件</button>
      <button onClick={close}>退出回放</button>
    </nav>
    {children(view)}
  </>;
}

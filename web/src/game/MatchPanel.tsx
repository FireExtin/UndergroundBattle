import { useEffect, useRef, useState } from 'react';
import { ApiError, newCommandId, request, isEntrySession } from './api';
import { createDeckDraft, publicDeckDraft, readDeckLibrary, type DeckDraft } from './deckLibrary';
import { readLobbySelection, saveLobbySelection } from './deckWorkspace';
import { readPlayerName, rememberPlayerName } from './playerNameStorage';
import { playerStorage } from './playerStorage';
import type { Catalog, Session, View } from './types';
import { useDialogFocus } from './useDialogFocus';
import { DeckEmblems, deckEmblems } from './SeatResources';
import './match.css';

type Settings = { mode: 'duel' | 'teams'; deck: string | DeckDraft; name: string; botDeck?: string; botDifficulty?: 'standard' | 'master'; allowBots: boolean; botAfterSeconds: number };
type Pending = { ticket: string; settings: Settings };
type Waiting = { status: 'queued'; count: number; capacity: number; waitedSeconds: number };
export type MatchLaunch = { practice: boolean; replay?: Settings };
const lesson = 'practice-emblems';

// Each colour has three emblems and seven cheap characters. Use the normal deck, draw and mulligan rules.
function emblemLesson(catalog: Catalog): DeckDraft {
  const cards = [
    ['JC012', 'JC001', 'JC002', 'WM001'],
    ['JC025', 'JZ08', 'WM011', 'JC014'],
    ['JC053', 'JC042', 'JC043', 'CQ11'],
    ['JC039', 'WM021', 'JC028', 'JZ22'],
    ['XQ39', 'XQ36', 'JC084', 'JZ48'],
  ].flatMap(row => row.map((cardId, index) => ({ cardId, count: index < 2 ? 3 : 2 })));
  return { ...createDeckDraft(catalog), id: lesson, name: '徽记练习', cards };
}

const queueKey = 'hegemony.matchQueue.v1';
const roomKey = (id: string) => 'hegemony.matchSettings.' + id;

function read<T>(key: string): T | null {
  try {
    const storage = playerStorage();
    const raw = key === queueKey ? sessionStorage.getItem(queueKey + '.' + storage.scope) : storage.getItem(key);
    return JSON.parse(raw || 'null');
  } catch { return null; }
}
function persist(key: string, value: unknown) {
  try {
    const player = playerStorage();
    const storage = key === queueKey ? sessionStorage : player;
    const target = key === queueKey ? key + '.' + player.scope : key;
    if (value === null) storage.removeItem(target); else storage.setItem(target, JSON.stringify(value));
  } catch { /* The current tab can finish matching with its in-memory ticket. */ }
}
export function queuedLaunch(): MatchLaunch | null {
  const queue = read<Pending>(queueKey);
  return queue ? { practice: queue.settings.allowBots && queue.settings.botAfterSeconds === 0 } : null;
}
export function rematch(view: View): MatchLaunch {
  const me = view.players.find(p => p.id === view.you)!;
  const practice = view.players.every(p => p.id === me.id || p.isBot);
  const replay = read<Settings>(roomKey(view.roomId)) || {
    mode: view.mode, deck: me.deckId === 'custom' && view.yourDeck ? view.yourDeck : me.deckId,
    name: me.name, allowBots: true, botAfterSeconds: practice ? 0 : 60,
  };
  return { practice: replay.allowBots && replay.botAfterSeconds === 0, replay };
}
function issue(settings: Settings): Pending {
  return { ticket: (newCommandId() + newCommandId()).replaceAll('-', ''), settings };
}

export function MatchPanel({ launch, catalog, onClose, onEnter }: {
  launch: MatchLaunch; catalog: Catalog | null; onClose: () => void; onEnter: (session: Session) => Promise<boolean>;
}) {
  const [last] = useState(readLobbySelection);
  const [mode, setMode] = useState<Settings['mode']>('duel');
  const [name, setName] = useState(readPlayerName);
  const [deck, setDeck] = useState<Settings['deck']>(last?.kind === 'draft' ? last.draft : last?.deckId || catalog?.decks[0]?.id || '');
  const [botDeck, setBotDeck] = useState('random');
  const [botDifficulty, setBotDifficulty] = useState<'standard' | 'master'>(() => launch.replay?.botDifficulty || 'standard');
  const [bots, setBots] = useState(true);
  const [seconds, setSeconds] = useState(60);
  const [pending, setPending] = useState<Pending | null>(() => read<Pending>(queueKey) || (launch.replay ? issue(launch.replay) : null));
  const [waiting, setWaiting] = useState<Waiting | null>(null);
  const [operation, setOperation] = useState<'poll' | 'cancel' | 'fill'>('poll');
  const [error, setError] = useState('');
  const panel = useRef<HTMLElement>(null);
  const callback = useRef({ onClose, onEnter });
  callback.current = { onClose, onEnter };
  useDialogFocus(panel, true, () => { if (!pending) onClose(); });
  useEffect(() => {
    if (!pending) return;
    const controller = new AbortController();
    const { signal } = controller;
    let timer: ReturnType<typeof setTimeout>;
    const path = '/api/match/' + pending.ticket;
    window.addEventListener('pagehide', () => {
      void fetch(path, { method: 'DELETE', keepalive: true }).catch(() => {});
    }, { signal });
    let posted = false;
    persist(queueKey, pending);
    const sync = async () => {
      try {
        if (operation === 'cancel') {
          try { await request(path, { method: 'DELETE', signal }); }
          catch (e) {
            if (e instanceof ApiError && e.status === 409) { if (!signal.aborted) setOperation('poll'); return; }
            if (!(e instanceof ApiError && e.status === 404)) throw e;
          }
          if (signal.aborted) return;
          persist(queueKey, null); callback.current.onClose(); return;
        }
        if (!posted) {
          await request('/api/match', { method: 'POST', signal, headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ ...pending.settings, ticket: pending.ticket }) });
          posted = true;
        }
        const result = await request<Waiting | (Session & { status: 'matched' })>(
          operation === 'fill' ? path + '/fill' : path, { method: operation === 'fill' ? 'POST' : 'GET', signal, cache: 'no-store' });
        if (signal.aborted) return;
        if (result.status === 'matched') {
          if (!isEntrySession(result)) throw new Error('入席回执暂不可读，请重试。');
          persist(roomKey(result.roomId), pending.settings);
          if (await callback.current.onEnter(result)) {
            persist(queueKey, null);
            const selection = pending.settings.deck;
            if (typeof selection !== 'string') {
              if (selection.id !== lesson) saveLobbySelection({ kind: 'draft', draft: selection });
            }
            else if (selection === 'random' && result.view.yourDeck) saveLobbySelection({ kind: 'draft', draft: result.view.yourDeck });
            else saveLobbySelection({ kind: 'preset', deckId: selection });
          }
          callback.current.onClose();
          return;
        }
        setError(''); setWaiting(result);
        timer = setTimeout(sync, 1000);
      } catch (e) {
        if (signal.aborted) return;
        setError(e instanceof Error ? e.message : '暂时无法连接匹配服务。');
        if (e instanceof ApiError && (e.status === 404 || (e.status === 400 && !posted))) {
          persist(queueKey, null); setPending(null); setWaiting(null);
        } else if (operation !== 'poll') setOperation('poll');
        else timer = setTimeout(sync, 2000);
      }
    };
    void sync();
    return () => { controller.abort(); clearTimeout(timer); };
  }, [pending, operation]);

  const drafts = readDeckLibrary().drafts;
  const selected = deck || catalog?.decks[0]?.id || '';
  const currentDeck = typeof selected === 'string' ? catalog?.decks.find(d => d.id === selected) : selected;
  const elapsed = waiting?.waitedSeconds || 0;
  return <div className="hg-match-shade"><section ref={panel} className="hg-match-panel" role="dialog" aria-modal="true" aria-labelledby="match-title" tabIndex={-1}>
    <header><h2 id="match-title">{pending ? (launch.practice ? '正在安排陪练' : '正在寻找对手') : launch.practice ? '人机陪练' : '开局'}</h2>{launch.practice && !pending && <small>可从行动记录悔棋</small>}{!pending && <button type="button" className="hg-match-close" onClick={onClose} aria-label="关闭开局面板">×</button>}</header>
    {pending ? <div className="hg-match-queue">
      <div className="hg-match-timing"><span>已等待</span><strong>{String(Math.floor(elapsed / 60)).padStart(2,'0')}:{String(elapsed % 60).padStart(2,'0')}</strong></div>
      <div className="hg-match-count"><b>{waiting?.count ?? 1} / {pending.settings.mode === 'teams' ? 4 : 2}</b> 人已入队</div>
      <div className="hg-match-seats" aria-hidden="true">{Array.from({length: pending.settings.mode === 'teams' ? 4 : 2}, (_,i) => <i key={i} className={i < (waiting?.count ?? 1) ? 'filled' : ''} />)}</div>
      <p>{pending.settings.allowBots ? pending.settings.botAfterSeconds ? `满 ${pending.settings.botAfterSeconds} 秒后由人机补位。` : '正在安排人机入席。' : '等真人到齐后开局。'}</p>
      <footer><button className="hg-button hg-button-quiet" disabled={(!waiting && !error) || operation !== 'poll'} onClick={() => setOperation('cancel')}>取消</button>
        {elapsed >= 15 && <button className="hg-button hg-button-primary" disabled={operation !== 'poll'} onClick={() => setOperation('fill')}>不等了，用人机补上</button>}</footer>
    </div> : <form onSubmit={e => {
      e.preventDefault(); if (!selected) return;
      setError(''); setOperation('poll'); setPending(issue({mode, deck:selected, botDeck:launch.practice ? botDeck : undefined, botDifficulty:launch.practice || bots ? botDifficulty : undefined, name:rememberPlayerName(name), allowBots:launch.practice || bots, botAfterSeconds:launch.practice ? 0 : seconds}));
    }}>
      <fieldset><legend>人数</legend><div className="hg-mode-select">{(['duel','teams'] as const).map(value =>
        <button key={value} type="button" aria-pressed={mode === value} className={mode === value ? 'hg-selected' : ''} onClick={() => setMode(value)}><strong>{value === 'duel' ? '双人' : '四人'} <span>{value === 'duel' ? '1v1' : '2v2'}</span></strong></button>)}</div></fieldset>
      <label className="hg-field">套牌<select aria-label="套牌" value={typeof selected === 'string' ? selected : 'snapshot'} onChange={e => {
        const value = e.target.value;
        if (value.startsWith('draft:')) setDeck(publicDeckDraft(drafts.find(d => 'draft:' + d.id === value)!)); else setDeck(value);
      }}>
        {typeof selected !== 'string' && <option value="snapshot">当前套牌 · {selected.name}</option>}
        <optgroup label="预组">{catalog?.decks.map(d => <option key={d.id} value={d.id}>{d.name}{deckEmblems(d, catalog.cards).length ? ' · 含徽记' : ''}</option>)}</optgroup>
        {!!drafts.length && <optgroup label="已保存的套牌">{drafts.map(d => <option key={d.id} value={'draft:' + d.id}>{d.name}</option>)}</optgroup>}
        <option value="random">随机双色</option>
      </select></label>
      {catalog && <div className="match-emblems">
        <DeckEmblems deck={currentDeck} cards={catalog.cards}/>
        {launch.practice && currentDeck?.id !== lesson &&
          <button className="hg-text-link" type="button" onClick={() => setDeck(emblemLesson(catalog))}>换用徽记练习套牌</button>}
      </div>}
      {currentDeck?.id === lesson && <p className="match-lesson">起手尽量保留一枚徽记和一张同色角色。先用同色牌建立资产，攒到 2 费后打出徽记。</p>}
      {launch.practice && <label className="hg-field">人机套牌<select value={botDeck} onChange={e => setBotDeck(e.target.value)}>
        <option value="random">随机（与你不同）</option>
        {catalog?.decks.map(d => <option key={d.id} value={d.id}>{d.name}</option>)}
      </select></label>}
      {(launch.practice || bots) && <label className="hg-field">人机难度<select aria-label="人机难度" value={botDifficulty} onChange={e => setBotDifficulty(e.target.value as 'standard' | 'master')}>
        <option value="standard">标准 · 规则人机</option>
        <option value="master">大师 · 深度推演 AI</option>
      </select></label>}
      <label className="hg-field">你的称呼<input value={name} onChange={e => setName(e.target.value)} maxLength={24} placeholder="留空自动生成称呼" autoComplete="nickname" /></label>
      {!launch.practice && <div className="hg-match-fill"><label><input type="checkbox" checked={bots} onChange={e => setBots(e.target.checked)} /> 人机补位</label>
        <label className="hg-field">等待时间<select disabled={!bots} value={seconds} onChange={e => setSeconds(Number(e.target.value))}>{[30,60,120].map(n => <option key={n} value={n}>{n} 秒</option>)}</select></label></div>}
      <footer><button type="submit" disabled={!catalog || !selected} className="hg-button hg-button-primary">{launch.practice ? '开始陪练' : '开始匹配'}</button></footer>
    </form>}
    {error && <p className="hg-library-warning" role="alert">{error}</p>}
  </section></div>;
}

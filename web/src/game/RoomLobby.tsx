import { useState } from 'react';
import { DeckPicker } from './Lobby';
import { DeckLibrary } from './DeckLibraryPanel';
import { publicDeckDraft, validateDeckDraft } from './deckLibrary';
import { saveLobbySelection, type LobbySelection } from './deckWorkspace';
import { ActionButtons } from './ActionButtons';
import type { Action, Catalog, View } from './types';

function deckContents(deck: { name: string; cards: { cardId: string; count: number }[]; societyId?: string | null }) {
  return JSON.stringify([deck.name.trim(), deck.societyId || null, [...deck.cards].sort((a, b) => a.cardId.localeCompare(b.cardId)).map(card => [card.cardId, card.count])]);
}

export function SpectatorLink({ view }: { view: View }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    const link = `${location.origin}/?${new URLSearchParams({ spectate: view.roomId, invite: view.inviteCode })}`;
    try { await navigator.clipboard.writeText(link); setCopied(true); }
    catch { window.prompt('请手动复制观战链接', link); }
  };
  return <button type="button" className="hg-button hg-button-quiet" onClick={copy}>{copied ? '观战链接已复制' : '复制观战链接'}</button>;
}

export function RoomLobby({ view, catalog, busy, onAction, selection }: { view: View; catalog: Catalog | null; busy: boolean; onAction: (action: Action) => void; selection?: LobbySelection | null }) {
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState(false);
  const [roomSelection, setRoomSelection] = useState<LobbySelection | null>(null);
  const [selectionWarning, setSelectionWarning] = useState(false);
  const selectedDeck = roomSelection || selection;
  const chooseDeck = (next: LobbySelection, action: Action) => {
    setRoomSelection(next); setSelectionWarning(!saveLobbySelection(next)); onAction(action);
  };
  const you = view.players.find(player => player.id === view.you);
  const capacity = view.mode === 'teams' ? 4 : 2;
  const yourDeck = catalog?.decks.find(deck => deck.id === you?.deckId);
  const actualDeck = view.yourDeck || yourDeck;
  const actualCount = actualDeck?.cards.reduce((total, card) => total + card.count, 0);
  const canChangeDeck = view.status === 'lobby' && view.legalActions.some(action => action.kind === 'deck');
  const canChooseSavedDeck = !!catalog?.deckBuildRules && !!view.yourDeck && canChangeDeck;
  const chosenDeck = selectedDeck?.kind === 'draft' ? selectedDeck.draft : catalog?.decks.find(deck => deck.id === selectedDeck?.deckId);
  const differs = !!chosenDeck && (!actualDeck || deckContents(chosenDeck) !== deckContents(actualDeck));
  const chosenAction: Action | undefined = selectedDeck?.kind === 'draft'
    ? canChooseSavedDeck && !!catalog && validateDeckDraft(selectedDeck.draft, catalog).valid ? { kind: 'deck', deckDraft: publicDeckDraft(selectedDeck.draft) } : undefined
    : view.legalActions.find(action => action.kind === 'deck' && action.option === selectedDeck?.deckId);
  const starts = view.legalActions.filter(action => action.kind === 'start' || action.kind === 'ready');
  return <main className="hg-room-lobby">
    <div className="hg-room-welcome"><span className="hg-eyebrow">牌桌已经就绪</span><h1>等待秘社集结</h1><p>{view.mode === 'duel' ? '两人对决 · 3 个地区 · 8 分胜利' : '四人协作 · 5 个地区 · 团队 10 分胜利'}</p></div>
    {you && <>
    <section className="hg-room-controls" aria-label="准备与开始"><div aria-label="实际上桌牌组"><span className="hg-eyebrow">席位 {(you?.seat ?? 0) + 1} · 实际上桌牌组</span><h2>{you?.deckName || actualDeck?.name || '秘社牌组'}</h2>{actualCount !== undefined && <p>牌组原始组成 {actualCount} 张</p>}</div>
      <div className="hg-room-ready"><span>{view.players.filter(player => player.ready).length} / {capacity} 位玩家已准备</span><ActionButtons actions={starts} busy={busy} onAction={onAction} />{!starts.some(action => action.kind === 'start') && <p>{you?.seat === 0 ? '等所有座位入席并准备后，即可开始。' : '准备后等待房主开始对局。'}</p>}</div>
    </section>
    {selectionWarning && <p className="hg-library-warning" role="status">浏览器未能记住所选牌组；实际上桌牌组仍以上方同步结果为准。</p>}
    {differs && <section className="hg-room-selected-deck" aria-label="待应用的牌组"><p>已选择：<strong>{chosenDeck.name}</strong> · {chosenDeck.cards.reduce((total, card) => total + card.count, 0)} 张 · 尚未应用到此席位</p><p className="hg-muted">恢复原席保留原牌组。在准备阶段应用后会取消准备，请重新准备。</p><button type="button" className="hg-button hg-button-primary" disabled={busy || !canChangeDeck || !chosenAction} onClick={() => { if (!busy && canChangeDeck && chosenAction && selectedDeck) chooseDeck(selectedDeck, chosenAction); }}>应用所选牌组到此席位</button></section>}
    <section className="hg-invite"><div><span className="hg-eyebrow">邀请伙伴入席</span><strong>{view.inviteCode}</strong><p>分享邀请码或邀请链接。伙伴使用自己的浏览器入席；本机再次加入会恢复原座位。</p></div><button className="hg-button hg-button-primary" onClick={async () => {
      try { await navigator.clipboard.writeText(`${location.origin}/?invite=${encodeURIComponent(view.inviteCode)}`); setCopied(true); setCopyError(false); }
      catch { setCopyError(true); }
    }}>{copied ? '✓ 邀请链接已复制' : '复制邀请链接 ↗'}</button><SpectatorLink view={view} />{copyError && <p role="status">浏览器无法复制，请手动分享上方邀请码。</p>}</section>
    </>}
    <div className="hg-seats">{Array.from({ length: capacity }, (_, seat) => {
      const player = view.players.find(item => item.seat === seat);
      const team = player?.team ?? (view.mode === 'teams' ? (seat < 2 ? 0 : 1) : seat);
      return <article key={seat} className={`hg-seat hg-team-${team} ${player ? '' : 'hg-seat-empty'}`}><span className="hg-eyebrow">席位 {seat + 1} · {!you ? `团队 ${team + 1}` : team === you.team ? '我方' : '对方'}</span>
        <span className="hg-player-avatar">{player ? player.name.slice(0, 1) : '+'}</span><strong>{player?.name || '等待伙伴'}{player?.id === view.you && <small> 你</small>}{seat === 0 && player && <small> 房主</small>} {player?.isBot && <small className="hg-bot-mark">人机</small>}</strong>
        <span>{player ? player.deckName || catalog?.decks.find(deck => deck.id === player.deckId)?.name || '秘社牌组' : '用邀请码加入'}</span><span className={`hg-ready ${player?.ready ? 'hg-is-ready' : ''}`}>{player ? player.ready ? '✓ 已准备' : '尚未准备' : '空座'}</span>
        {you?.seat === 0 && (!player || player.isBot) && <button type="button" className="hg-button hg-button-quiet" disabled={busy} onClick={() => onAction({kind:'setBot', seat, occupied:!player})}>{player ? '请人机离席' : '请人机入座'}</button>}
        {player && <section className="hg-lobby-society" aria-label={`${player.name}的秘社区`} data-society-zone={view.societyZones?.find(zone => zone.playerId === player.id)?.id}><strong>秘社区</strong><small>{view.societyZones?.some(zone => zone.playerId === player.id) ? '开局时同时公开' : '未开放'}</small></section>}
      </article>;
    })}</div>
    {you && catalog && <details className="hg-room-prepare"><summary>更换牌组 <span>当前：{you?.deckName || yourDeck?.name || '秘社牌组'}</span></summary><p className="hg-muted">选择其他牌组后将取消准备，须重新准备。编辑或保存草稿不会改变当前入席牌组。</p>
      <DeckPicker decks={catalog.decks} cards={catalog.cards} value={you?.deckId || ''} allowedIds={view.legalActions.filter(action => action.kind === 'deck').map(action => action.option || '')} disabled={busy || !canChangeDeck} onChange={id => {
        const action = view.legalActions.find(item => item.kind === 'deck' && item.option === id); if (!busy && action) chooseDeck({ kind: 'preset', deckId: id }, action);
      }} />
      {canChooseSavedDeck && <DeckLibrary catalog={catalog} disabled={busy} selectedDraft={view.yourDeck} selectedDraftLabel="实际上桌" onSelectDraft={deckDraft => {
        if (!busy && canChooseSavedDeck) chooseDeck({ kind: 'draft', draft: publicDeckDraft(deckDraft) }, { kind: 'deck', deckDraft });
      }} />}
    </details>}
  </main>;
}

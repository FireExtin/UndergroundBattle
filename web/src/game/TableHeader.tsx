import { useState, type ReactNode } from 'react';
import { ActionTicker, TurnDigest } from './ActionTicker';
import { TableRecords } from './PassHistory';
import { phaseLabel, CONTEST_NAMES } from './phaseLabel';
import { SealedCards } from './SealedCards';
import { setSoundOn, soundOn, setVolume, volume } from './sound';
import type { Card, View } from './types';

export function teamName(team: number, view: View) {
  const names = view.players.filter(player => player.team === team).map(player => player.name);
  return names.length ? names.join(' / ') : `团队 ${team + 1}`;
}
/** MTG-Arena-style phase ladder: where the turn is, in plain words. */
function TurnLadder({ view, yourTeam }: { view: View; yourTeam: number }) {
  const phase = view.phase === 'beginning' ? 'start' : view.phase === 'conflict' ? 'confrontation' : view.phase;
  const region = /^region:(\d+):([^:]+)/.exec(view.step || '');
  const contest = region ? `${view.regions[Number(region[1])].name} · ${CONTEST_NAMES[region[2]] || '对抗'}` : '各地区';
  const steps: [string, string][] = [['start', '开始'], ['action', view.you === 'spectator' ? `团队 ${view.activeTeam + 1} 行动` : view.activeTeam === yourTeam ? '你的行动' : '对手行动'], ['confrontation', `对抗：${contest}`], ['end', '结束']];
  if (!steps.some(([key]) => key === phase)) return null;
  return <ol className="hg-turn-ladder" aria-label="回合流程">{steps.map(([key, label]) => <li key={key} data-current={key === phase} data-mine={key === 'action' && view.activeTeam === yourTeam}>{label}</li>)}</ol>;
}

export function TableHeader({view, yourTeam, selfName, actionTurn, status, waited, trialMidnight, compact, onReview, onReading, readCard, children}: {
  view: View; yourTeam: number; selfName?: string; actionTurn: number; status: string; waited?: number; trialMidnight: boolean; compact: boolean;
  onReview?: (step?: number) => void; onReading: (open: boolean) => void; readCard: (card: Card) => void; children: ReactNode;
}) {
  const [level, setLevel] = useState(volume);
  const [sound, setSound] = useState(soundOn);
  const branch = view.practice?.branch;
  const sideName = (team: number) => `${team === yourTeam ? '我方' : '对方'} · ${teamName(team, view)}`;
  const settings = <>{children}
    <button type="button" className="hg-sound-toggle" aria-pressed={sound} onClick={() => { setSoundOn(!sound); setSound(!sound); }}>{sound ? '♪ 声音开' : '♪ 声音关'}</button>
    <label className="hg-volume">音量 <input type="range" aria-label="音效音量" min={0} max={100} value={level}
      onChange={e => { setVolume(e.target.valueAsNumber); setLevel(e.target.valueAsNumber); }} /> {level}%</label>
  </>;
  return <div className="hg-table-status">
    {trialMidnight && <span className="midnight-instruction">{view.stack.length?<b>点击层数查看顺序</b>:<>拖牌至地区 <b>左侧明置</b> <b>右侧暗置</b></>}</span>}
    <div className="hg-round"><b>第 {view.turn} 回合</b><span className="hg-sr-only">{phaseLabel(view.phase)} · {phaseLabel(view.step)}</span><TurnLadder view={view} yourTeam={yourTeam} /></div>
    <ActionTicker key={`ticker-${branch}`} log={view.log} />
    <TurnDigest key={`digest-${branch}`} log={view.log} selfName={selfName} turnKey={actionTurn ? String(actionTurn) : ''} />
    <div className="hg-table-tallies">{[yourTeam, 1 - yourTeam].map(team => <span key={team} className={`hg-team-tally hg-team-${team}`}>{team === yourTeam ? '我方' : '对方'} <b>{view.players.filter(player => player.team === team).reduce((total, player) => total + player.score, 0)}</b> / {view.teamWinScores?.[team] ?? view.winScore}</span>)}</div>
    <div className="hg-phase-line"><span>先手 <b>{sideName(view.firstTeam)}</b></span><span>行动方 <b>{sideName(view.activeTeam)}</b></span>{view.priorityTeam !== view.activeTeam && <span>优先权 <b>{sideName(view.priorityTeam)}</b></span>}<strong data-active={!!view.legalActions.length}>{status}{waited !== undefined && <small className="hg-wait-clock"> · 已等 {Math.floor(waited / 60)}:{String(waited % 60).padStart(2, '0')}</small>}</strong></div>
    {!!view.sealedCards?.length && <details className="hg-sealed-cards-menu"><summary>封印牌 · {view.sealedCards.length}</summary><SealedCards view={view} onRead={readCard} /></details>}
    <span className="hg-world-deck-count" aria-label="世界牌库" hidden={view.worldDeckCount === undefined}>世界牌库 {view.worldDeckCount !== undefined && <b>{view.worldDeckCount}</b>}</span>
    {compact ? <details className="table-settings">
      <summary>设置</summary><div>{settings}</div>
    </details> : settings}
    {view.practice && <button type="button" className="practice-open"
      disabled={!onReview} aria-haspopup="dialog" onClick={() => onReview?.()}>
      <span aria-hidden="true">↶ </span>悔棋
    </button>}
    <TableRecords key={branch} view={view} onReview={onReview} onReading={view.practice ? onReading : undefined} />
  </div>;
}

import type { Action, View } from './types';

/** watch = 盯着点: skip everything until your own action step or an effect aimed at your side.
 *  turn = 这回合不打了: also pass your own action steps until the turn ends. */
export const passModes = [
  { value: 'watch', label: '盯着点', hint: '跳过对方的行动和响应窗口，轮到你行动或对方指定你的牌时停下' },
  { value: 'turn', label: '这回合不打了', hint: '本回合连你的行动步骤也让过；对方指定你的牌或需要你选择时停下' },
] as const;
export type PassMode = typeof passModes[number]['value'];
export type PassRun = { roomId: string; you: string; turn: number; mode: PassMode; manualEpoch: number };
type Context = { uncertain: boolean; connection: 'connecting' | 'online' | 'offline'; interacting: boolean; manualEpoch: number };

const myTeam = (view: View) => view.players.find(player => player.id === view.you)?.team;

/** The stack top names something on your side (your team's cards, players or their zones). */
export function topTargetsMe(view: View): boolean {
  const team = myTeam(view);
  const ours = (id?: string) => !!id && view.players.some(player => player.id === id && player.team === team);
  const top = view.stack.at(-1);
  if (!top) return false;
  if (top.targetSummaries?.some(target => ours(target.controller) || ours(target.owner) || ours(target.instanceId))) return true;
  const targets = new Set([top.targetId, ...(top.targets ?? [])]);
  if ([...targets].some(ours)) return true;
  return [...view.assets, ...view.hand, ...view.regions.flatMap(r => r.characters), ...(view.attachments ?? [])]
    .some(card => targets.has(card.instanceId) && (ours(card.owner) || ours(card.controller)));
}

export function passRunStop(view: View, run: PassRun, context: Context): string {
  if (view.roomId !== run.roomId || view.you !== run.you) return '牌桌或席位已改变，连续让过已停止';
  if (view.turn !== run.turn) return '本回合已结束，连续让过已停止';
  if (view.status !== 'playing') return '对局已结束，连续让过已停止';
  if (view.pause) return '牌桌已暂停，连续让过已停止';
  if (view.pendingChoice) return '轮到你选择，连续让过已停止，请先完成选择';
  if (view.responseWindow?.members.some(member => member.playerId === view.you && member.status === 'composing')) return '正在编写响应，连续让过已停止';
  if (context.interacting || context.manualEpoch !== run.manualEpoch) return '已开始手动操作，连续让过已停止';
  if (context.connection !== 'online') return '连接中断，连续让过已停止';
  if (context.uncertain) return '上一行动尚未确认，连续让过已停止';
  if (view.players.find(player => player.id === view.you)?.eliminated) return '你已出局，连续让过已停止';
  if (run.mode === 'watch' && !view.responseWindow && view.phase === 'action' && view.activeTeam === myTeam(view)
    && view.legalActions.some(action => action.kind !== 'pass' && action.kind !== 'inspect-hidden')) return '轮到你的行动步骤，连续让过已停止';
  return '';
}

/** Never begin/cancel a response, select cards, or pay a cost on the player's behalf.
 *  An effect aimed at your side is left for you to decide (its window still times out normally). */
export function continuousPassAction(view: View, responseRemainingMs: number | null): Action | null {
  if (topTargetsMe(view)) return null;
  const window = view.responseWindow;
  if (window) {
    const member = window.members.find(item => item.playerId === view.you);
    return window.stackTopId === view.stack.at(-1)?.id && member?.status === 'undecided'
      && responseRemainingMs !== null && responseRemainingMs > 0
      ? { kind: 'passResponse', windowId: window.id } : null;
  }
  const passes = view.legalActions.filter(action => action.kind === 'pass');
  return passes.length === 1 ? passes[0] : null;
}

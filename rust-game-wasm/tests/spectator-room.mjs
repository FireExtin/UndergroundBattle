import { kernel, catalog } from './current-kernel.mjs';

// One print for both decks makes any hand, top or concealed print leak observable.
export function concealedRoom() {
  const deck = JSON.stringify({ id: 'local', name: '测试', description: '', societyId: null,
    cards: [{ cardId: 'JC125', count: 50 }], rulesVersion: catalog.rulesVersion,
    cardPoolVersion: catalog.cardPoolVersion, engineVersion: catalog.engineVersion, updatedAt: '' });
  let room = JSON.parse(kernel.newGameWithDeck('1'.repeat(24), 'LOCAL', 'duel', '甲', deck, '3'));
  room = JSON.parse(kernel.joinGameWithDeck(room.state, '乙', deck));
  function play(seat, action) {
    room = JSON.parse(kernel.applyRoom(room.state, seat, JSON.stringify({ commandId: 'local-' + room.version,
      expectedVersion: room.version, action: { kind: 'game', action } }), '1'));
  }
  play(0, { kind: 'ready' });
  play(1, { kind: 'ready' });
  play(0, { kind: 'start' });
  for (let i = 0; i < 20; i++) {
    const seat = Number(room.view.waitingChoice?.playerId.slice(1) ?? room.view.priorityTeam);
    const view = JSON.parse(kernel.view(room.state, seat));
    const action = view.pendingChoice ? { kind: 'choose', choiceId: view.pendingChoice.id, selected: [] }
      : JSON.parse(['conceal', 'asset', 'pass'].map(kind => view.legalActions.find(a => a.kind === kind)).find(Boolean).id);
    play(seat, action);
    if (action.kind === 'conceal') return room;
  }
  throw new Error('Expected a concealed character');
}

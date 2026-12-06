import test from 'node:test';
import assert from 'node:assert/strict';
import { checkPrivacy } from './selfplay-privacy.mjs';

const players = Array.from({ length: 4 }, (_, seat) => ({ seat, hand: [], deck: [] }));
const game = { mode: 'teams', status: 'playing', players, regions: [], attachments: [], world: [], turn_attribute_modifiers: [] };
const view = (seat, fields) => ({ you: `p${seat}`, players: [], hand: [], assets: [], ...fields });
const card = (id, definition, controller, face_down = true) => ({ id, definition, controller, face_down });
const front = c => ({ instanceId: c.id, cardId: c.definition, faceDown: false });

test('a mobility prompt identifies its public mover for the choosing seat', () => {
  const source = card('i101', 'JC061', 0, false);
  const pending = { seat: 0, choice: { options: [] }, resolution: { Declare: {} } };
  const g = { ...game, pending, regions: [{ cards: [source] }] };
  checkPrivacy(g, 0, view(0, { pendingChoice: { playerId: 'p0' }, choiceContext: { kind: 'move', instanceId: source.id } }));
  checkPrivacy(g, 1, view(1, { waitingChoice: { playerId: 'p0', kind: 'trigger' } }));
});

test('a continuous inspection grants enemy seats the local hidden cards and the controller’s secret plans', () => {
  const source = card('i425', 'WM076', 0, false);
  const local = card('i422', 'LC17', 1), remote = card('i430', 'JC105', 1);
  const plan = card('i431', 'WM045', 0), otherPlan = card('i432', 'WM046', 1);
  const g = { ...game, regions: [{ cards: [source, local] }, { cards: [remote] }],
    attachments: [plan, otherPlan].map(c => ({ card: c, hostId: `society:p${c.controller}` })) };
  const inspect = (seat, c) => checkPrivacy(g, seat, view(seat, { privateInspections: [
    { region: 0, sourceInstanceId: source.id, cards: [front(c)] },
  ] }));
  inspect(2, local);
  inspect(3, plan);
  assert.throws(() => inspect(1, local), /privateInspections/);
  assert.throws(() => inspect(2, remote), /privateInspections/);
  assert.throws(() => inspect(3, otherPlan), /privateInspections/);
});

test('a private inspection authorizes exactly the recorded preview in the chooser’s prompt', () => {
  const top = card('i150', 'WM065', 1), second = card('i151', 'JC055', 1);
  const previewCards = [front(top)];
  const pending = { seat: 0, choice: { options: [], previewCards }, resolution: { Frame: { frame: { actor: 0 }, choice: 'Inspection' } } };
  const g = { ...game, players: players.map(p => p.seat === 1 ? { ...p, deck: [top, second] } : p), pending };
  const prompt = (seat, cards) => view(seat, { pendingChoice: { playerId: `p${seat}`, previewCards: cards } });
  checkPrivacy(g, 0, prompt(0, previewCards));
  assert.throws(() => checkPrivacy(g, 0, prompt(0, [front(second)])), /pendingChoice/);
  assert.throws(() => checkPrivacy(g, 1, prompt(1, previewCards)), /pendingChoice/);
  assert.throws(() => checkPrivacy(g, 0, { ...prompt(0, previewCards), log: [top.id] }), /log/);
});

test('forecast exposes only the deck options recorded for the choosing seat', () => {
  const top = card('i152', 'LC17', 0), second = card('i153', 'WM090', 0);
  const pending = { seat: 0, choice: { options: [{ id: top.id }] }, resolution: { Frame: { choice: { Forecast: { seat: 0 } } } } };
  const g = { ...game, players: [{ ...players[0], deck: [top, second] }, ...players.slice(1)], pending };
  const forecast = (seat, c) => view(seat, { pendingChoice: { playerId: `p${seat}`, options: [{ id: c.id, card: front(c) }] } });
  checkPrivacy(g, 0, forecast(0, top));
  assert.throws(() => checkPrivacy(g, 0, forecast(0, second)), /pendingChoice/);
  assert.throws(() => checkPrivacy(g, 1, forecast(1, top)), /pendingChoice/);
});

test('shown cards remain public during seal host selection', () => {
  const shown = players.map(p => ({ seat: p.seat, card: card('i'+(150+p.seat), 'JC125', p.seat, false) }));
  const pending = { seat: 0, choice: { options: [] }, resolution: { ShownSeal: { outcome: { shown } } } };
  const g = { ...game, pending };
  const reveal = cards => ({ revealedHands: [{ playerId: 'p0', cards: cards.map(front) }] });
  for (const p of players) checkPrivacy(g, p.seat, view(p.seat, reveal(shown.map(s => s.card))));
  assert.throws(() => checkPrivacy(g, 1, view(1, reveal([card('i200', 'JC125', 0)]))), /revealedHands/);
});

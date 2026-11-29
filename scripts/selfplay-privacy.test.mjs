import test from 'node:test';
import assert from 'node:assert/strict';
import { checkPrivacy } from './selfplay-privacy.mjs';

const players = Array.from({ length: 4 }, (_, seat) => ({ seat, hand: [], deck: [] }));
const game = { mode: 'teams', status: 'playing', players, regions: [], attachments: [], world: [], turn_attribute_modifiers: [] };
const view = (seat, fields) => ({ you: `p${seat}`, players: [], hand: [], assets: [], ...fields });
const card = (id, definition, controller, face_down = true) => ({ id, definition, controller, face_down });
const front = c => ({ instanceId: c.id, cardId: c.definition, faceDown: false });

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

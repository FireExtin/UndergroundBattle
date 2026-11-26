import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { catalog } from '../../rust-game-wasm/tests/current-kernel.mjs';

const read = file => JSON.parse(readFileSync(new URL('../../' + file, import.meta.url)));
const prints = read('docs/factions/card-specifications.json').cards;
const pool = read('rust-game/data/cards.json');

test('current card identities, admission and printed numeric fields agree across sources', () => {
  for (const field of ['engineVersion', 'cardPoolVersion', 'rulesVersion']) assert.equal(catalog[field], pool[field]);
  const runtime = new Map(catalog.cards.map(card => [card.id, card]));
  assert.deepEqual([...runtime.keys()].sort(), pool.cards.map(card => card.id).sort());
  for (const card of pool.cards) {
    const fields = prints[card.id].fields, actual = runtime.get(card.id);
    assert.equal(actual.supported, card.supported !== false, card.id);
    assert.equal(actual.name, fields.name, card.id);
    for (const [key, printed] of Object.entries({ color: fields.colorKey, cost: fields.printedCost, defense: fields.defense })) {
      if (printed != null && card[key] != null) assert.deepEqual(card[key], printed, card.id + ' ' + key);
    }
    if (card.icons) assert.deepEqual(card.icons, {permanent: fields.permanentIcons, temporary: fields.temporaryIcons}, card.id);
  }
});

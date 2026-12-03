import {originalScanHash, publishedScanHash} from './scan-hash.mjs';
// XQ24 admission is pinned independently of the historical source-only catalog.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { validateAdmittedScans } from './validate-admitted-scans.mjs';

const root = new URL('../../', import.meta.url);
const read = name => readFileSync(new URL(name, root));
const json = name => JSON.parse(read(name));
const canonical = v => Array.isArray(v) ? v.map(canonical) : v && typeof v === 'object'
  ? Object.fromEntries(Object.keys(v).sort().map(k => [k, canonical(v[k])])) : v;
const digest = v => createHash('sha256').update(JSON.stringify(canonical(v))).digest('hex');

test('XQ24 complete runtime fields match its reviewed original', () => {
  const spec = json('docs/factions/card-specifications.json').cards.XQ24;
  const pool = json('rust-game/data/cards.json');
  const cards = pool.cards;
  const f = spec.fields, source = spec.sourceVerification;
  assert.deepEqual(cards.find(c => c.id === 'XQ24'), {
    id: 'XQ24', name: f.name, kind: 'character', subtypes: f.subtypes,
    cost: f.printedCost, loyalty: ['灰色', '灰色'], loyaltyText: '灰色 / 灰色',
    color: f.colorKey, magic: '', icons: { permanent: f.permanentIcons, temporary: f.temporaryIcons },
    defense: f.defense, text: f.printedRuleTextLines.join('\n'), keywords: f.printedKeywords,
    unique: false, source: { file: 'docs/factions/card-specifications.json', record: 'XQ24',
      image: source.imagePath, sha256: source.imageSha256 }
  });
  assert.deepEqual(spec.openQuestionIds, []);
  assert.equal(spec.sourceVerification.status, 'completeGameplayFieldsForPinnedImage');
  assert.deepEqual(spec.sourceVerification.blockingFields, []);
  assert.equal(spec.selectionEnabled, false);
  assert.equal(spec.gameAcceptance, 'notAccepted');
  assert.equal(spec.strategyUiPlaytest, 'notRun');
  assert.equal(spec.edition.printedCollectorCode, '24/50');
  assert.equal(spec.edition.releaseYearClaimed, false);
});

test('the rule pages and analogous FAQ retain the exact locally reviewed source bytes', () => {
  // A pinned analogy is evidence for a question, never a direct XQ24 ruling.
  const records = Object.values(json('rust-game/data/faction-coverage.json').evidence);
  for (const file of ['隐秘世界规则手册.pdf', '霸权说明书.pdf', '隐秘世界勘误及释疑.pdf']) {
    const path = 'resource/ymsj-fun.github.io/public/docs/' + file;
    const reference = records.find(record => record.path === path);
    assert.equal(createHash('sha256').update(read(path)).digest('hex'), reference.sha256);
  }
});

test('XQ24 original, published card face and both client mappings agree byte for byte', () => {
  const original = read('resource/ymsj-fun.github.io/cards/XQ24 防暴警察.jpg');
  assert.equal(createHash('sha256').update(original).digest('hex'),
    originalScanHash('XQ24'));
  assert.equal(createHash('sha256').update(read('web/public/cards/XQ24.jpg')).digest('hex'),publishedScanHash('XQ24'));
  const result = validateAdmittedScans();

  assert.ok(result.checkedIds.includes('XQ24'));
});

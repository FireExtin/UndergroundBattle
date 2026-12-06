import {originalScanHash} from './scan-hash.mjs';
// Read-only admission checks against the approved printed-source specification.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { validateAdmittedScans } from './validate-admitted-scans.mjs';

const repository = fileURLToPath(new URL('../../', import.meta.url));
const originalImageSha256 = originalScanHash('BQ030');
const specificationPath = 'docs/factions/card-specifications.json';
const read = relative => readFileSync(path.join(repository, relative));
const readJson = relative => JSON.parse(read(relative).toString('utf8'));

test('BQ030 registry exactly normalizes every approved printed gameplay field and original source', () => {
  const specification = readJson(specificationPath).cards.BQ030;
  // The approved document calls the gameplay projection "fields".
  const sourceGameplay = specification.fields;
  assert.equal(specification.sourceVerification.status, 'completeGameplayFieldsForPinnedImage');
  assert.deepEqual(specification.sourceVerification.blockingFields, []);
  assert.equal(specification.sourceVerification.imageSha256, originalImageSha256);
  assert.equal(specification.cardId, 'BQ030');

  const {
    name, subtitle, nameInk, colorKey, basicType, subtypes, printedCollectorCode, seriesSymbol,
    printedCost, loyalty, domains, permanentIcons, temporaryIcons, defense, startingHand,
    influenceThreshold, points, printedKeywords, printedRuleTextLines, additionalPrintedSymbols,
    ...unhandledFields
  } = sourceGameplay;
  assert.deepEqual(unhandledFields, {}, 'Every printed field needs an explicit admission mapping');
  assert.equal(basicType, '角色');
  assert.equal(nameInk, 'white');
  assert.equal(subtitle, null);
  assert.equal(startingHand, null);
  assert.equal(influenceThreshold, null);
  assert.equal(points, null);
  assert.deepEqual(additionalPrintedSymbols, []);
  assert.equal(printedCollectorCode, specification.edition.printedCollectorCode);
  assert.equal(seriesSymbol, specification.edition.seriesSymbolObserved);
  assert.deepEqual(loyalty, [{ kind: 'color', value: '蓝', count: 1 }]);
  assert.deepEqual(domains, [{ id: 'blood', count: 1 }]);

  const cards = readJson('rust-game/data/cards.json').cards.filter(bq035 => !["BQ035", "JZ46", "WM062", "JC054"].includes(bq035.id)).filter(card => card.id === 'BQ030');
  assert.equal(cards.length, 1, 'BQ030 must have exactly one playable registry record');
  assert.deepEqual(cards[0], {
    id: specification.cardId,
    name,
    kind: 'character',
    subtypes,
    cost: printedCost,
    loyalty: ['蓝色'],
    loyaltyText: '蓝色',
    color: colorKey,
    society: '王座会',
    magic: '鲜血',
    icons: { permanent: permanentIcons, temporary: temporaryIcons },
    defense,
    text: printedRuleTextLines.join('\n'),
    keywords: printedKeywords,
    unique: false,
    source: {
      file: specificationPath,
      record: specification.cardId,
      image: specification.sourceVerification.imagePath,
      sha256: originalImageSha256,
    },
  }, 'The complete runtime record must match the approved source normalization');
});


test('actual admitted scans retain pinned original bytes, published bytes and both BQ030 URL mappings', () => {
  // Reuse the existing byte/provenance/TS/public mapping checker instead of duplicating it.
  const result = validateAdmittedScans(repository);

  assert.ok(result.checkedIds.includes('BQ030'));
});

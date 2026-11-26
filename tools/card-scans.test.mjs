import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import test from 'node:test';
import { validateAdmittedScans } from './cards/validate-admitted-scans.mjs';

test('every cataloged print points to verified original bytes, including unimplemented cards', () => {
  const root = new URL('../', import.meta.url);
  const { cards } = JSON.parse(readFileSync(new URL('docs/factions/card-specifications.json', root)));
  for (const [id, { sourceVerification }] of Object.entries(cards)) {
    const { imagePath, imageSha256 } = sourceVerification;
    assert.ok(imagePath.startsWith('resource/') || imagePath.startsWith('docs/factions/recovered-originals/'), id);
    const original = readFileSync(new URL(imagePath, root));
    assert.equal(createHash('sha256').update(original).digest('hex'), imageSha256, id);
  }
});

test('published scans, client URLs and pool provenance agree with the originals', () => {
  const result = validateAdmittedScans();
  assert.ok(result.checkedCards > 0);
  assert.equal(new Set(result.checkedIds).size, result.checkedCards);
});

test('a pool source pointing to a different original is rejected', () => {
  const readWithWrongSource = filename => {
    const bytes = readFileSync(filename);
    if (!filename.endsWith('/rust-game/data/cards.json')) return bytes;
    const pool = JSON.parse(bytes);
    pool.cards.find(card => card.id === 'JC125').source.image = 'resource/ymsj-fun.github.io/cards/LC19 外科医生.jpg';
    return Buffer.from(JSON.stringify(pool));
  };
  assert.throws(() => validateAdmittedScans(undefined, readWithWrongSource), /JC125: pool original path differs/);
});

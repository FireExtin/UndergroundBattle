import {originalScanHash} from './scan-hash.mjs';
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {catalog} from '../../rust-game-wasm/tests/current-kernel.mjs';
import {validateAdmittedScans} from './validate-admitted-scans.mjs';
const moduleUrl=import.meta.url;
const root=fileURLToPath(new URL('../../',moduleUrl));
const read=p=>readFileSync(root+p),json=p=>JSON.parse(read(p));
const hash=b=>createHash('sha256').update(b).digest('hex');
const specs=json('docs/factions/card-specifications.json').cards;
test('current MSJC04/MSJC05 use their complete pinned originals and immutable scans',()=>{
  const pool=json('rust-game/data/cards.json');
  for(const key of ['rulesVersion','cardPoolVersion','engineVersion'])assert.equal(catalog[key],pool[key]);
  const scans=json('web/public/card-scans.json');
  for(const [id,name,color,subtype,sha256]of [
    ['MSJC04','鸣钟教派','红','秘密教派',originalScanHash('MSJC04')],
    ['MSJC05','国家机构','灰','机构',originalScanHash('MSJC05')],
  ]) {
    const spec=specs[id],source=spec.sourceVerification,society=catalog.societies.find(c=>c.id===id);
    assert.equal(source.status,'completeGameplayFieldsForPinnedImage');assert.deepEqual(source.blockingFields,[]);
    // Keep the archival rules question intact. This candidate proposes the
    // same finite project interpretation as admitted color societies, explicitly
    // authorized for these two identical bodies; whole-batch review is separate.
    assert.deepEqual(spec.openQuestionIds,['conditionalActivation']);
    assert.equal(hash(read(source.imagePath)),sha256);assert.deepEqual(read(source.imagePath),read(`web/public/cards/${id}.jpg`));
    assert.deepEqual(scans[id],{url:`/cards/${id}.jpg`,source:source.imagePath,sha256});
    assert.equal(society.name,name);assert.equal(society.color,color);assert.deepEqual(society.subtypes,[subtype]);
    assert.equal(society.supported,true);assert.equal(society.unique,true);assert.equal(society.printedCost,null);assert.equal(society.startingHand,6);
    assert.deepEqual(society.deckConstraints,[{kind:'minimumColor',color,count:25}]);assert.deepEqual(society.unresolvedAbilities,{});
    assert.equal(society.abilities.length,2);
  }
  const result=validateAdmittedScans();
  assert.equal(result.checkedCards,pool.cards.length);
  for(const c of catalog.cards)assert(result.checkedIds.includes(c.id));
  assert.equal(result.manifestEntries,Object.keys(scans).length);
});

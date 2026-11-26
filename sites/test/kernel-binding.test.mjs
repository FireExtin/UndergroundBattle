import sourcePool from '../../rust-game/data/cards.json' with {type:'json'};
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import * as abi from '../../rust-game-wasm/pkg/hegemony_wasm.js';
const bytes=readFileSync(new URL('../../rust-game-wasm/pkg/hegemony_wasm_bg.wasm',import.meta.url));
abi.initSync({module:bytes});

test('candidate package contains exactly the current WASM bytes and catalog identity',()=>{
  const catalog=JSON.parse(abi.catalog());
  for (const key of ['rulesVersion','cardPoolVersion','engineVersion']) assert.equal(catalog[key], sourcePool[key]);
  assert.equal(catalog.cards.length,sourcePool.cards.length);
  for(const id of ['BQ033','BQ009','BQ001'])assert.equal(catalog.cards.find(card=>card.id===id).supported,false);
  assert.equal(catalog.cards.filter(c=>c.supported).length,sourcePool.cards.filter(c => c.supported !== false).length);
  assert.equal(catalog.cards.filter(c=>!c.supported).length,sourcePool.cards.filter(c => c.supported === false).length);
  assert.equal(catalog.cards.find(c=>c.id==='JZ56').supported,false);
  assert(catalog.cards.some(c=>c.id==='CQ07'&&c.supported));
  for(const id of ['CQ11','TK008']) assert.equal(catalog.cards.find(c=>c.id===id)?.supported,false);
  assert.deepEqual(readdirSync('generated').sort(),['hegemony_wasm.js','hegemony_wasm_bg.wasm']);
  assert.deepEqual(readFileSync('generated/hegemony_wasm_bg.wasm'),bytes);
  const modules=readdirSync('dist/server').filter(name=>name.endsWith('.wasm'));
  assert.equal(modules.length,1);
  assert.deepEqual(readFileSync('dist/server/'+modules[0]),bytes);
});

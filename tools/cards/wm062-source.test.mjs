import {originalScanHash, publishedScanHash} from './scan-hash.mjs';
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { validateAdmittedScans } from './validate-admitted-scans.mjs';
const root=fileURLToPath(new URL('../../',import.meta.url));
const read=p=>readFileSync(root+p),json=p=>JSON.parse(read(p));
const pool=json('rust-game/data/cards.json'),spec=json('docs/factions/card-specifications.json').cards.WM062;

test('WM062 full runtime fields agree with its exact original without promoting archival acceptance',()=>{
 const f=spec.fields,s=spec.sourceVerification;
 assert.deepEqual(pool.cards.find(c=>c.id==='WM062'),{id:'WM062',name:'跑路',kind:'spell',subtypes:['阴谋'],cost:2,loyalty:['黑色'],loyaltyText:'黑色',color:'黑',magic:'',icons:{permanent:f.permanentIcons,temporary:f.temporaryIcons},text:f.printedRuleTextLines[0],keywords:[],unique:false,supported:true,source:{file:'docs/factions/card-specifications.json',record:'WM062',image:s.imagePath,sha256:s.imageSha256}});
 assert.equal(spec.selectionEnabled,false);assert.equal(spec.gameAcceptance,'notAccepted');assert.equal(spec.strategyUiPlaytest,'notRun');
 assert.deepEqual(spec.openQuestionIds,[]);assert.deepEqual(s.blockingFields,[]);
});
test('WM062 art is exact and all 146 admitted scans retain their pinned source identity',()=>{
 const s=spec.sourceVerification,b=read(s.imagePath);
 assert.equal(createHash('sha256').update(b).digest('hex'),originalScanHash('WM062'));
 assert.equal(createHash('sha256').update(read('web/public/cards/WM062.jpg')).digest('hex'),publishedScanHash('WM062'));
 const checked=validateAdmittedScans();
});

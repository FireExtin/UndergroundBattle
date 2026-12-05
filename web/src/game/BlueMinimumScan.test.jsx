import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import { expect, it } from 'vitest';
import { kernel as k } from './testKernel';
import {cardScanUrl} from './cardScans';
import {validateDeckDraft} from './deckLibrary';
const catalog=JSON.parse(k.catalog());
const definitions=new Map([...catalog.cards,...catalog.societies].map(c=>[c.id,c]));

it('checks the three blue printed definitions and their pinned original scans',()=>{

 expect(definitions.get('JC032')).toMatchObject({cost:5,loyalty:['蓝色','蓝色'],magic:'死亡',subtypes:['吸血鬼'],defense:3,permanentIcons:{investigation:1,combat:1,influence:2},unique:false});
 expect(definitions.get('JZ24')).toMatchObject({cost:4,loyalty:['蓝色'],magic:'死亡',subtypes:['吸血鬼','罪犯'],defense:1,permanentIcons:{investigation:1,combat:2,influence:0},unique:false});
 expect(definitions.get('MSJC03')).toMatchObject({startingHand:6,deckConstraints:[{kind:'minimumColor',color:'蓝',count:25}],subtypes:['法师结社','吸血鬼']});
 const scans=JSON.parse(readFileSync(resolve('public/card-scans.json'),'utf8'));
 for(const [id,hash]of Object.entries({JC032:publishedScanHash('JC032'),JZ24:publishedScanHash('JZ24'),MSJC03:publishedScanHash('MSJC03')})){
  expect(scans[id].sha256).toBe(hash);expect(cardScanUrl(id)).toBe('/cards/'+id+'.jpg');
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/'+id+'.jpg'))).digest('hex')).toBe(hash);
 }
 expect(cardScanUrl('XQ11')).toBe('/cards/XQ11.jpg');
});

it('blue minimum draft enforces the 24/25/27 boundary and ordinary copy limit',()=>{
 const blues=['XQ12','XQ16','JC036','JZ27','XQ14','JC029','JC030','JC032','JZ24'];
 const draft=n=>{let left=n;const cards=blues.flatMap(cardId=>{const count=Math.min(3,left);left-=count;return count?[{cardId,count}]:[];});cards.push({cardId:'JC125',count:50-n});return{id:'blue-reader',name:'蓝色最小50',description:'',societyId:'MSJC03',cards,rulesVersion:catalog.rulesVersion,cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:''};};
 for(const n of [24,25,27])expect(validateDeckDraft(draft(n),catalog).valid).toBe(n>=25);
 const four=draft(27);four.cards[0].count=4;four.cards.at(-1).count--;expect(validateDeckDraft(four,catalog).valid).toBe(false);
});

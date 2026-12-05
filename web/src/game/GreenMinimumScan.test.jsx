import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import { expect, it } from 'vitest';
import { kernel } from './testKernel';
import {validateDeckDraft} from './deckLibrary';
const catalog=JSON.parse(kernel.catalog());
const green=['JC014','JC016','JZ08','BQ022','JC020','XQ07','LC30','JC018','JC015'];
function draft(n=27,total=50){let left=n;const cards=green.flatMap(cardId=>{const count=Math.min(3,left);left-=count;return count?[{cardId,count}]:[];});cards.push({cardId:'JC125',count:total-n});return{id:'green-reader',name:'绿色最小50',description:'',societyId:'MSJC02',cards,rulesVersion:catalog.rulesVersion,cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:''};}

it('admits only the three reviewed green roles and exact MSJC02 fields and whole original scans',()=>{

 const lc=catalog.cards.find(c=>c.id==='LC30'),mind=catalog.cards.find(c=>c.id==='JC018'),exorcist=catalog.cards.find(c=>c.id==='JC015'),society=catalog.societies.find(c=>c.id==='MSJC02');
 expect(lc).toMatchObject({name:'J·罗伯茨，“海雕”',subtitle:'“猛禽”战术小组',kind:'character',color:'绿',unique:true,cost:4,loyalty:['绿色'],magic:'',subtypes:['人类','猎手'],defense:2,keywords:['护卫2'],permanentIcons:{investigation:0,combat:1,influence:1},temporaryIcons:{investigation:0,combat:0,influence:0}});
 expect(mind).toMatchObject({name:'魔刃传人',kind:'character',color:'绿',unique:false,cost:4,loyalty:['绿色','绿色'],magic:'心灵',subtypes:['人类','猎手','超能力者'],defense:2,keywords:['威名'],permanentIcons:{investigation:0,combat:1,influence:0},temporaryIcons:{investigation:0,combat:1,influence:1}});
 expect(exorcist).toMatchObject({name:'驱魔人',kind:'character',color:'绿',unique:false,cost:3,loyalty:['绿色'],magic:'神圣',subtypes:['人类','僧侣'],defense:1,permanentIcons:{investigation:0,combat:0,influence:1},temporaryIcons:{investigation:1,combat:1,influence:0}});
 expect(exorcist.abilities.map(a=>a.key)).toEqual(['exorcise']);expect(lc.abilities).toEqual([]);expect(mind.abilities).toEqual([]);
 expect(society).toMatchObject({name:'猎魔人',subtitle:'猎杀异种战团',kind:'society',color:'绿',subtypes:['群体'],unique:true,startingHand:6,printedCost:null,deckConstraints:[{kind:'minimumColor',color:'绿',count:25}]});expect(society.abilities.map(a=>a.key)).toEqual(['drawWithInitiative','search-green-unique']);
 expect(catalog.societies.some(c=>c.id==='MSJC03')).toBe(true);expect(catalog.cards.find(c=>c.id==='XQ11').supported).toBe(true);
 const scans=JSON.parse(readFileSync(resolve('public/card-scans.json'),'utf8'));

 for(const [id,hash]of Object.entries({LC30:publishedScanHash('LC30'),JC018:publishedScanHash('JC018'),JC015:publishedScanHash('JC015'),MSJC02:publishedScanHash('MSJC02')})){
  expect(scans[id].sha256).toBe(hash);expect(createHash('sha256').update(readFileSync(resolve(`public/cards/${id}.jpg`))).digest('hex')).toBe(hash);
 }
});

it('matches the 24/25/27 printed-green boundary with ordinary copy and total limits',()=>{
 for(const n of [24,25,27])expect(validateDeckDraft(draft(n),catalog).valid).toBe(n>=25);
 expect(validateDeckDraft(draft(25,49),catalog).valid).toBe(false);
 const four=draft();four.cards[0].count=4;four.cards.at(-1).count--;expect(validateDeckDraft(four,catalog).valid).toBe(false);
});

import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import { expect, it } from 'vitest';
import { kernel as k } from './testKernel';
const catalog=JSON.parse(k.catalog());

it('checks JC030 printed blue bat fields and pinned original',()=>{


 const card=catalog.cards.find(c=>c.id==='JC030');
 expect(card).toMatchObject({name:'巨型蝙蝠',kind:'character',color:'蓝',unique:false,cost:3,loyalty:['蓝色','蓝色'],magic:'',subtypes:['蝙蝠'],defense:1,permanentIcons:{investigation:0,combat:2,influence:0},temporaryIcons:{investigation:0,combat:0,influence:0},ruleTraits:{cannot_be_equipped:true}});
 expect(card.abilities).toEqual(catalog.cards.find(c=>c.id==='JC029').abilities);
 const hash=publishedScanHash('JC030');
 const scans=JSON.parse(readFileSync(resolve('public/card-scans.json'),'utf8'));expect(scans.JC030).toEqual({url:'/cards/JC030.jpg',source:'resource/ymsj-fun.github.io/cards/JC030 巨型蝙蝠.jpg',sha256:hash});
 expect(createHash('sha256').update(readFileSync(resolve('public/cards/JC030.jpg'))).digest('hex')).toBe(hash);
 for(const id of ['XQ11'])expect(catalog.cards.some(c=>c.id===id)).toBe(false);expect(catalog.societies.some(c=>c.id==='MSJC03')).toBe(true);
});

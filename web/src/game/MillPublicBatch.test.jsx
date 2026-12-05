import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import { expect, it } from 'vitest';
import { kernel as k } from './testKernel';
import {cardScanUrl} from './cardScans';
import {validateDeckDraft} from './deckLibrary';
const catalog=JSON.parse(k.catalog());
const definitions=new Map(catalog.cards.map(c=>[c.id,c]));

it('checks the two mill/public printed definitions and pinned originals',()=>{

 expect(definitions.get('XQ36')).toMatchObject({name:'圣甲虫的清理员',kind:'character',cost:1,color:'黑',loyalty:['黑色'],subtypes:['人类','雇员'],defense:1,magic:'',unique:false,deckCopyLimit:3,permanentIcons:{investigation:0,combat:0,influence:1},temporaryIcons:{investigation:0,combat:0,influence:0},abilities:[{key:'entry-mill-each-four',timing:'fast',costs:[],triggered:true}]});
 expect(definitions.get('XQ46')).toMatchObject({name:'无名尸体',kind:'character',cost:0,color:'中立',loyalty:[],subtypes:['人类'],defense:0,magic:'',unique:false,deckCopyLimit:3,keywords:['公开'],ruleTraits:{public:true},abilities:[]});
 const scans=JSON.parse(readFileSync(resolve('public/card-scans.json'),'utf8'));
 for(const [id,hash]of Object.entries({XQ36:publishedScanHash('XQ36'),XQ46:publishedScanHash('XQ46')})){
  expect(scans[id].sha256).toBe(hash);expect(cardScanUrl(id)).toBe('/cards/'+id+'.jpg');
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/'+id+'.jpg'))).digest('hex')).toBe(hash);
 }
});

it('accepts a real 50-card mixed gray-black-red draft and rejects four copies of either new card',()=>{
 const cards=['XQ36','XQ46','JC059','JC049','JC093'].map(cardId=>({cardId,count:3}));cards.push({cardId:'JC125',count:35});
 const draft={id:'mill-mixed',name:'灰黑红50',description:'',societyId:null,cards,rulesVersion:catalog.rulesVersion,cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:''};
 expect(validateDeckDraft(draft,catalog).valid).toBe(true);
 const room=JSON.parse(k.newGameWithDeck('mixed34','LOCAL','teams','P0',JSON.stringify(draft),'1'));expect(room.view.status).toBe('lobby');
 for(const cardId of ['XQ36','XQ46']){
  const invalid={...draft,cards:draft.cards.map(c=>({...c,count:c.cardId===cardId?4:c.cardId==='JC125'?34:c.count}))};
  expect(validateDeckDraft(invalid,catalog).valid).toBe(false);expect(()=>k.newGameWithDeck('invalid','LOCAL','teams','P0',JSON.stringify(invalid),'1')).toThrow();
 }
});

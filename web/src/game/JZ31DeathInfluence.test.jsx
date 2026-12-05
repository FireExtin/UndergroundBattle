import { expect, it } from 'vitest';
import { kernel as k } from './testKernel';
import {validateDeckDraft} from './deckLibrary';

const catalog=JSON.parse(k.catalog());
const definitions=new Map(catalog.cards.map(c=>[c.id,c]));

it('checks the complete JZ31 printed definition without a magic requirement',()=>{

 expect(definitions.get('JZ31')).toMatchObject({name:'破茧者秘教线人',kind:'character',cost:3,color:'红',loyalty:['红色'],subtypes:['人类','宿主'],defense:1,magic:'',magicIcon:'None',unique:false,deckCopyLimit:3,permanentIcons:{investigation:1,combat:0,influence:1},temporaryIcons:{investigation:0,combat:0,influence:0},abilities:[{key:'death-source-influence',timing:'fast',costs:[],triggered:true}]});
});

it('accepts a real fifty-card red deck with three copies and rejects four',()=>{
 const draft={id:'jz31-red',name:'红色死亡影响力',description:'',societyId:null,cards:[{cardId:'JZ31',count:3},{cardId:'JC049',count:3},{cardId:'JC047',count:3},{cardId:'JC125',count:41}],rulesVersion:catalog.rulesVersion,cardPoolVersion:catalog.cardPoolVersion,engineVersion:catalog.engineVersion,updatedAt:''};
 expect(validateDeckDraft(draft,catalog).valid).toBe(true);
 expect(JSON.parse(k.newGameWithDeck('jz31-deck','LOCAL','teams','P0',JSON.stringify(draft),'1')).view.status).toBe('lobby');
 const invalid={...draft,cards:draft.cards.map(c=>({...c,count:c.cardId==='JZ31'?4:c.cardId==='JC125'?40:c.count}))};
 expect(validateDeckDraft(invalid,catalog).valid).toBe(false);
 expect(()=>k.newGameWithDeck('invalid-jz31','LOCAL','teams','P0',JSON.stringify(invalid),'1')).toThrow();
});

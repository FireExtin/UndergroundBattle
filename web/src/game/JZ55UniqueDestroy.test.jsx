import { cleanup } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { kernel as k } from './testKernel';
import {createDeckDraft,validateDeckDraft,saveDeckDraft,readDeckLibrary} from './deckLibrary';

const catalog=JSON.parse(k.catalog());
const definitions=new Map(catalog.cards.map(c=>[c.id,c]));
afterEach(()=>{cleanup();localStorage.clear();});

it('checks the complete JZ55 printed definition',()=>{

 expect(definitions.get('JZ55')).toMatchObject({name:'传奇落幕',kind:'spell',cost:2,color:'黑',loyalty:['黑色'],subtypes:['命运'],magic:'',magicIcon:'None',unique:false,deckCopyLimit:3,abilities:[{key:'destroy-unique',timing:'fast',costs:[],triggered:false}]});
});

it('saves and restores a fifty-card JZ55 draft and rejects four copies with the actual ABI',()=>{
 const draft={...createDeckDraft(catalog),name:'黑色传奇落幕',cards:[{cardId:'JZ55',count:3},{cardId:'JC125',count:47}]};
 expect(validateDeckDraft(draft,catalog).valid).toBe(true);saveDeckDraft(draft);expect(readDeckLibrary().drafts[0]).toEqual(draft);
 expect(JSON.parse(k.newGameWithDeck('jz55-ui-deck','LOCAL','teams','P0',JSON.stringify(draft),'1')).view.status).toBe('lobby');
 const invalid={...draft,cards:[{cardId:'JZ55',count:4},{cardId:'JC125',count:46}]};
 expect(validateDeckDraft(invalid,catalog).valid).toBe(false);expect(()=>k.newGameWithDeck('jz55-ui-invalid','LOCAL','teams','P0',JSON.stringify(invalid),'1')).toThrow();
});

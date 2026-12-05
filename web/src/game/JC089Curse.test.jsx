// Persisted native fixture layouts; these do not claim natural browser play.
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { kernel } from './testKernel';
import { DeckLibrary } from './DeckLibraryPanel';
import { createDeckDraft, validateDeckDraft } from './deckLibrary';

const catalog=JSON.parse(kernel.catalog());
const definitions=new Map(catalog.cards.map(c=>[c.id,c]));
afterEach(cleanup);

it('checks the complete JC089 printed definition',()=>{
 expect(definitions.get('JC089')).toMatchObject({name:'毒血诅咒',kind:'attachment',cost:2,loyalty:['黑色'],magicIcon:'Blood',subtypes:['诅咒'],unique:false,deckCopyLimit:3});
 expect(definitions.get('JC089').text).toContain('永久战斗1和临时战斗1');
});

it('offers JC089 through the actual deck library controls',()=>{
 render(<DeckLibrary catalog={catalog}/>);fireEvent.click(screen.getByRole('button',{name:'新建空白牌组'}));
 fireEvent.change(screen.getByRole('searchbox',{name:'检索卡牌'}),{target:{value:'JC089'}});
 expect(screen.getByRole('button',{name:'添加 毒血诅咒（JC089）'})).toBeEnabled();
});

it('admits JZ51 and three curse copies and rejects a fourth curse',()=>{
 const draft={...createDeckDraft(catalog),name:'毒血诅咒有限测试',cards:[{cardId:'JC089',count:3},{cardId:'JC125',count:47}]};
 expect(validateDeckDraft(draft,catalog).valid).toBe(true);
 expect(JSON.parse(kernel.newGameWithDeck('jc089-ui','LOCAL','teams','P0',JSON.stringify(draft),'9')).view.status).toBe('lobby');
 const invalid={...draft,cards:[{cardId:'JC089',count:4},{cardId:'JC125',count:46}]};expect(validateDeckDraft(invalid,catalog).valid).toBe(false);
 expect(()=>kernel.newGameWithDeck('jc089-invalid','LOCAL','teams','P0',JSON.stringify(invalid),'9')).toThrow();
 expect(definitions.get('JZ51').supported).toBe(true);
 const admitted={...draft,cards:[{cardId:'JZ51',count:1},{cardId:'JC125',count:49}]};
 expect(validateDeckDraft(admitted,catalog).valid).toBe(true);
 expect(JSON.parse(kernel.newGameWithDeck('jc089-jz51','LOCAL','teams','P0',JSON.stringify(admitted),'9')).view.status).toBe('lobby');
});

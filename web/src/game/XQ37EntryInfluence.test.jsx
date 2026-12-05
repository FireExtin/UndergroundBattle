import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import { kernel as wasm } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import {ReadModal} from './ReadModal';
import {cardScanUrl} from './cardScans';
import {createDeckDraft,validateDeckDraft} from './deckLibrary';
const catalog=JSON.parse(wasm.catalog()),definition=catalog.cards.find(c=>c.id==='XQ37');
afterEach(cleanup);
it('pins complete black original and opens its actual face',()=>{
 expect(createHash('sha256').update(readFileSync(resolve('public/cards/XQ37.jpg'))).digest('hex')).toBe(publishedScanHash('XQ37'));
 expect(cardScanUrl('XQ37')).toBe('/cards/XQ37.jpg');expect(definition).toMatchObject({name:'夜总会看门人',cost:2,color:'黑',loyalty:['黑色'],magic:'',subtypes:['人类','罪犯'],defense:1,permanentIcons:{combat:1},temporaryIcons:{combat:0}});
 render(<ReadModal card={{instanceId:'face-xq37',cardId:'XQ37',name:definition.name,kind:'character',owner:'p0',controller:'p0',faceDown:false,exhausted:false}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:definition.name+'原始牌面'})).toHaveAttribute('src','/cards/XQ37.jpg');
});
it('admits three copies in an existing fifty-card deck and rejects four',()=>{
 const draft={...createDeckDraft(catalog),cards:[{cardId:'XQ37',count:3},{cardId:'JC125',count:47}]};expect(validateDeckDraft(draft,catalog).valid).toBe(true);expect(()=>wasm.newGameWithDeck('xq37-ui','LOCAL','teams','P0',JSON.stringify(draft),'9')).not.toThrow();
 const bad={...draft,cards:[{cardId:'XQ37',count:4},{cardId:'JC125',count:46}]};expect(validateDeckDraft(bad,catalog).valid).toBe(false);expect(()=>wasm.newGameWithDeck('xq37-bad','LOCAL','teams','P0',JSON.stringify(bad),'9')).toThrow();
});

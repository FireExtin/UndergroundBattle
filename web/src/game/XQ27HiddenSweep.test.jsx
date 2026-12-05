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
const catalog=JSON.parse(wasm.catalog()),definition=catalog.cards.find(c=>c.id==='XQ27');
afterEach(cleanup);
it('pins complete gray original and opens the actual scan',()=>{
 expect(cardScanUrl('XQ27')).toBe('/cards/XQ27.jpg');
 expect(createHash('sha256').update(readFileSync(resolve('public/cards/XQ27.jpg'))).digest('hex')).toBe(publishedScanHash('XQ27'));
 expect(definition).toMatchObject({name:'定点清除行动',kind:'spell',cost:4,loyalty:['灰色','灰色'],magic:'',subtypes:['阴谋'],unique:false});
 expect(definition.abilities).toMatchObject([{key:'hidden-sweep',timing:'standard',triggered:false}]);
 render(<ReadModal card={{instanceId:'face-xq27',cardId:'XQ27',name:definition.name,kind:'spell',owner:'p0',controller:'p0',faceDown:false,exhausted:false}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:definition.name+'原始牌面'})).toHaveAttribute('src','/cards/XQ27.jpg');
});
it('admits three copies and enforces the existing fifty-card deck limit',()=>{
 const draft={...createDeckDraft(catalog),cards:[{cardId:'XQ27',count:3},{cardId:'JC125',count:47}]};expect(validateDeckDraft(draft,catalog).valid).toBe(true);
 expect(()=>wasm.newGameWithDeck('xq27-ui','LOCAL','teams','P0',JSON.stringify(draft),'9')).not.toThrow();
 const bad={...draft,cards:[{cardId:'XQ27',count:4},{cardId:'JC125',count:46}]};expect(validateDeckDraft(bad,catalog).valid).toBe(false);expect(()=>wasm.newGameWithDeck('xq27-bad','LOCAL','teams','P0',JSON.stringify(bad),'9')).toThrow();
});

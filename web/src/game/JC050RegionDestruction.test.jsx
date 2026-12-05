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
const catalog=JSON.parse(wasm.catalog()),definition=catalog.cards.find(c=>c.id==='JC050');
afterEach(cleanup);
it('pins the complete original red disaster and opens its real scan',()=>{
 expect(cardScanUrl('JC050')).toBe('/cards/JC050.jpg');
 expect(createHash('sha256').update(readFileSync(resolve('public/cards/JC050.jpg'))).digest('hex')).toBe(publishedScanHash('JC050'));
 expect(definition).toMatchObject({name:'丧钟回响',kind:'spell',cost:5,loyalty:['红色','红色'],magic:'鲜血',subtypes:['灾难'],unique:false});
 expect(definition.abilities).toMatchObject([{key:'region-destruction',timing:'standard',triggered:false}]);
 render(<ReadModal card={{instanceId:'face-jc050',cardId:'JC050',name:definition.name,kind:'spell',owner:'p0',controller:'p0',faceDown:false,exhausted:false}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:definition.name+'原始牌面'})).toHaveAttribute('src','/cards/JC050.jpg');
});
it('keeps deck copy limits and admits the new card in a fifty-card deck',()=>{
 const draft={...createDeckDraft(catalog),cards:[{cardId:'JC050',count:3},{cardId:'JC125',count:47}]};
 expect(validateDeckDraft(draft,catalog).valid).toBe(true);
 expect(()=>wasm.newGameWithDeck('jc050-ui','LOCAL','teams','P0',JSON.stringify(draft),'9')).not.toThrow();
 const bad={...draft,cards:[{cardId:'JC050',count:4},{cardId:'JC125',count:46}]};expect(validateDeckDraft(bad,catalog).valid).toBe(false);
 expect(()=>wasm.newGameWithDeck('jc050-ui-bad','LOCAL','teams','P0',JSON.stringify(bad),'9')).toThrow();
});

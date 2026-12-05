import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import { kernel as wasm } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import {ReadModal} from './ReadModal';
import {cardScanUrl} from './cardScans';
const catalog=JSON.parse(wasm.catalog()),defs=new Map(catalog.cards.map(c=>[c.id,c]));
afterEach(cleanup);
it.each([
 ['JC045',publishedScanHash('JC045')],
 ['JC031',publishedScanHash('JC031')],
 ['JC090',publishedScanHash('JC090')],
])('%s has the pinned public image and readable face', (id,hash)=>{
 expect(cardScanUrl(id)).toBe(`/cards/${id}.jpg`);
 expect(createHash('sha256').update(readFileSync(resolve(`public/cards/${id}.jpg`))).digest('hex')).toBe(hash);
 const definition=defs.get(id);const card={instanceId:'face-'+id,cardId:id,name:definition.name,kind:definition.kind,owner:'p0',controller:'p0',faceDown:false,exhausted:false};
 render(<ReadModal card={card} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:definition.name+'原始牌面'})).toHaveAttribute('src',`/cards/${id}.jpg`);
});

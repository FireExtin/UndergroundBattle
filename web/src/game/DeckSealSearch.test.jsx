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
it.each([['XQ44',publishedScanHash('XQ44')],['JZ02',publishedScanHash('JZ02')]])('%s original scan and printed reader match the checked source', (id,sha)=>{
 expect(createHash('sha256').update(readFileSync(resolve(`public/cards/${id}.jpg`))).digest('hex')).toBe(sha);expect(cardScanUrl(id)).toBe(`/cards/${id}.jpg`);
 const d=defs.get(id),card={...d,instanceId:'reader-'+id,cardId:id,owner:'p0',controller:'p0',faceDown:false,exhausted:false};
 render(<ReadModal card={card} definition={d} viewerId="p0" onClose={vi.fn()}/>);fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:d.name+'原始牌面'})).toHaveAttribute('src',`/cards/${id}.jpg`);
});

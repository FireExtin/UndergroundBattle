import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import {cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import { kernel as wasm } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import {ReadModal} from './ReadModal';
import {cardScanUrl} from './cardScans';
const catalog=JSON.parse(wasm.catalog()),definition=catalog.cards.find(c=>c.id==='JZ22');
afterEach(cleanup);
it('pins the whole original JZ22 face, blue loyalty, Blood and both combat icons',()=>{
 expect(cardScanUrl('JZ22')).toBe('/cards/JZ22.jpg');
 expect(createHash('sha256').update(readFileSync(resolve('public/cards/JZ22.jpg'))).digest('hex')).toBe(publishedScanHash('JZ22'));
 expect(definition.cost).toBe(2);expect(definition.loyalty).toEqual(['蓝色']);expect(definition.magic).toBe('鲜血');expect(definition.permanentIcons.combat).toBe(1);expect(definition.temporaryIcons.combat).toBe(1);
 render(<ReadModal card={{instanceId:'face-jz22',cardId:'JZ22',name:definition.name,kind:'character',owner:'p0',controller:'p0',faceDown:false,exhausted:false}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:definition.name+'原始牌面'})).toHaveAttribute('src','/cards/JZ22.jpg');
});

import {originalScanHash, publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
// Source face check, independent of runtime ABI inputs.
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {render,screen,fireEvent} from '@testing-library/react';
import {it,expect,vi} from 'vitest';
import {ReadModal} from './ReadModal';
import {cardScanUrl} from './cardScans';
const record=JSON.parse(readFileSync(resolve('../rust-game/data/cards.json'),'utf8')).cards.find(c=>c.id==='JC052');
const definition={...record,permanentIcons:record.icons.permanent,temporaryIcons:record.icons.temporary,abilities:[]};
it('shows the entire Leader/entry face, four Red loyalty and the indexed face',()=>{
  expect(record).toMatchObject({name:'终焉的诗寇蒂',subtitle:'剪断命运者',color:'红',kind:'character',cost:7,loyalty:['红色','红色','红色','红色'],magic:'星辰',keywords:['领袖'],unique:true,defense:1});
  const original=readFileSync(resolve('../resource/ymsj-fun.github.io/cards/JC052 终焉的诗寇蒂.jpg'));
  expect(createHash('sha256').update(original).digest('hex')).toBe(originalScanHash('JC052'));
  expect(createHash('sha256').update(readFileSync(resolve('public/cards/JC052.jpg'))).digest('hex')).toBe(publishedScanHash('JC052'));expect(cardScanUrl('JC052')).toBe('/cards/JC052.jpg');
  render(<ReadModal card={{...definition,cardId:'JC052',instanceId:'source-jc052',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button', { name: '当前状态与文字' }));
  expect(screen.getByRole('dialog')).toHaveTextContent(record.text.replace(/\s+/g,' '));
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:'终焉的诗寇蒂原始牌面'})).toHaveAttribute('src','/cards/JC052.jpg');
});

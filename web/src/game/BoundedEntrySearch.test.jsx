import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { kernel as wasm } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { ReadModal } from './ReadModal';
import { cardScanUrl } from './cardScans';
afterEach(cleanup);
const catalog=JSON.parse(wasm.catalog());
describe('printed entry search cards',()=>{
 it('original card scans match full source bytes and collector identity is independent of file ID',()=>{
  for(const [id,sha] of Object.entries({BQ104:publishedScanHash('BQ104'),XQ48:publishedScanHash('XQ48')})) {
   const bytes=readFileSync(resolve(`public/cards/${id}.jpg`));expect(createHash('sha256').update(bytes).digest('hex')).toBe(sha);
   expect(cardScanUrl(id)).toBe(`/cards/${id}.jpg`);
   const c=catalog.cards.find(c=>c.id===id);expect(c).toMatchObject({color:'中立',loyalty:[],magic:'',defense:1,permanentIcons:{influence:1},temporaryIcons:{investigation:0,combat:0,influence:0}});
  }
 });
 it.each(['BQ104','XQ48'])('reader opens %s original face and printed abilities',id=>{
  const c=catalog.cards.find(c=>c.id===id);const projected={...c,instanceId:`reader-${id}`,cardId:id,owner:'p0',controller:'p0',faceDown:false,exhausted:false,damage:0};
  render(<ReadModal card={projected} definition={c} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:`${c.name}原始牌面`})).toHaveAttribute('src',`/cards/${id}.jpg`);
  fireEvent.click(screen.getByRole('button',{name:'当前状态与文字'})); expect(screen.getByRole('dialog').textContent.replace(/\s+/g,'')).toContain(c.text.replace(/\s+/g,''));
 });
});

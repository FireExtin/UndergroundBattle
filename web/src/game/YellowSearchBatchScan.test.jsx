import {publishedScanHash} from '../../../tools/cards/scan-hash.mjs';
// Current catalog, with the preserved engine32 scan registry and unchanged original artworks.
import {createHash} from 'node:crypto';
import {readFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {render,screen,fireEvent} from '@testing-library/react';
import {expect,it,vi} from 'vitest';
import { kernel } from './testKernel';
import {ReadModal} from './ReadModal';
const catalog=JSON.parse(kernel.catalog());
const scans=JSON.parse(readFileSync(resolve('public/card-scans.json'),'utf8'));
it('lists the yellow unique cards and preserves the original printed numbers and loyalty',()=>{

 expect(catalog.cards.filter(c=>c.color==='黄'&&c.unique).map(c=>c.id)).toEqual(['WM003','LC01','JZ02','BQ007','BQ008','JC011','JC012','JZ01','JC010','CQ01','CQ02','WM006','XQ05','XQ06','XG02']);
 expect(catalog.cards.find(c=>c.id==='WM003')).toMatchObject({name:'千机庙离',color:'黄',unique:true,cost:1,defense:1,magic:'心灵',loyalty:['黄色','星辰','星辰'],subtypes:['人类','法师','学生'],permanentIcons:{investigation:0,combat:0,influence:0},temporaryIcons:{investigation:1,combat:0,influence:1},abilities:[{key:'search-any-private',timing:'fast'}]});
 expect(catalog.cards.find(c=>c.id==='LC01')).toMatchObject({name:'西比尔',color:'黄',unique:true,cost:5,defense:4,magic:'神圣',loyalty:['黄色','黄色'],subtypes:['人类','法师'],permanentIcons:{investigation:2,combat:0,influence:0},temporaryIcons:{investigation:1,combat:0,influence:0},abilities:[]});
 expect(catalog.privateDeckTop).toBeUndefined();
});
for(const[id,hash]of[['WM003',publishedScanHash('WM003')],['LC01',publishedScanHash('LC01')]])it(`reads the actual unmodified ${id} artwork through the existing reader`,()=>{
 const definition=catalog.cards.find(c=>c.id===id);expect(scans[id].sha256).toBe(hash);expect(createHash('sha256').update(readFileSync(resolve(`public/cards/${id}.jpg`))).digest('hex')).toBe(hash);
 const rendered=render(<ReadModal card={{...definition,cardId:id,instanceId:`private-${id}`,owner:'p0',controller:'p0',exhausted:false,faceDown:false}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
 fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));expect(screen.getByRole('img',{name:`${definition.name}原始牌面`})).toHaveAttribute('src',`/cards/${id}.jpg`);rendered.unmount();
});

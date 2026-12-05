import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { kernel as abi } from '../../../rust-game-wasm/tests/current-kernel.mjs';
import { ReadModal } from './ReadModal';

const catalog=JSON.parse(abi.catalog()), definitions=new Map(catalog.cards.map(c=>[c.id,c]));

it('reads the complete original XQ24 face from the admitted public asset',()=>{
  const definition=definitions.get('XQ24');
  expect(definition).toMatchObject({name:'防暴警察',cost:4,loyalty:['灰色','灰色'],defense:2});
  render(<ReadModal card={{...definition,cardId:'XQ24',instanceId:'read-xq24',owner:'p0',controller:'p0'}} definition={definition} viewerId="p0" onClose={vi.fn()}/>);
  fireEvent.click(screen.getByRole('button',{name:'原始牌面'}));
  expect(screen.getByRole('img',{name:'防暴警察原始牌面'})).toHaveAttribute('src','/cards/XQ24.jpg');
});

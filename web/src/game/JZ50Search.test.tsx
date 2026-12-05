import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { ChoicePanel } from './ChoicePanel';
import { testCard, testChoice } from './testFixtures';

const action = {id:'choose-search',kind:'choose',label:'完成检索',choiceId:'search-choice'};
const base = {...testChoice,id:'search-choice',kind:'jz50_death_search',min:0,max:1,allowDecline:false,title:'检索零或一张死亡领域角色置墓并洗牌'};

it.each([{options:[]},{options:[{id:'death-one',label:'墓穴食尸鬼',card:{...testCard,instanceId:'death-one',cardId:'JZ50',name:'墓穴食尸鬼'}}]}])('completes an accepted JZ50 search with zero cards and still requests the shuffle for %j', ({options}) => {
  const submit=vi.fn();
  render(<ChoicePanel choice={{...base,options}} action={action} definitions={new Map()} busy={false} onSubmit={submit} viewerId="p0" />);
  expect(screen.queryByRole('button',{name:'跳过此选择'})).not.toBeInTheDocument();
  const confirm=screen.getByRole('button',{name:'不取牌并洗牌'});
  expect(confirm).toBeEnabled();fireEvent.click(confirm);
  expect(submit).toHaveBeenCalledExactlyOnceWith({...action,choiceId:base.id,selected:[]});
});

it('reads privately without selecting and switches directly between real instances', () => {
  const submit=vi.fn(),read=vi.fn();
  const options=['first','second'].map(id=>({id,label:id,card:{...testCard,instanceId:id,cardId:'JZ50',name:'墓穴食尸鬼'}}));
  const {container}=render(<ChoicePanel choice={{...base,options}} action={action} definitions={new Map()} busy={false} onSubmit={submit} onReadCard={read} viewerId="p0" />);
  fireEvent.click(screen.getAllByRole('button',{name:'放大阅读墓穴食尸鬼'})[0]);
  expect(read).toHaveBeenCalledExactlyOnceWith(options[0].card);expect(submit).not.toHaveBeenCalled();
  const first=container.querySelector('[data-choice-option="first"]')!;
  const second=container.querySelector('[data-choice-option="second"]')!;
  expect(first).toHaveAttribute('aria-pressed','false');fireEvent.click(first);
  expect(second).toBeEnabled();
  fireEvent.click(second);
  expect(first).toHaveAttribute('aria-pressed','false');
  expect(second).toHaveAttribute('aria-pressed','true');
  fireEvent.click(screen.getByRole('button',{name:'确认选择'}));
  expect(submit).toHaveBeenCalledExactlyOnceWith({...action,choiceId:base.id,selected:['second']});
});

it('keeps unrelated mandatory private choices from inheriting JZ50 zero confirmation', () => {
  render(<ChoicePanel choice={{...base,kind:'search',options:[]}} action={action} definitions={new Map()} busy={false} onSubmit={vi.fn()} viewerId="p0" />);
  expect(screen.getByRole('button',{name:'确认选择'})).toBeDisabled();
  expect(screen.queryByRole('button',{name:'不取牌并洗牌'})).not.toBeInTheDocument();
});

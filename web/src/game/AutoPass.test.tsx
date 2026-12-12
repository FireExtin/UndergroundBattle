import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AutoPass } from './AutoPass';
import { testChoice, testView } from './testFixtures';
import type { View } from './types';

const pass = { id: 'pass-1', kind: 'pass', label: '让过' };
const emptyWindow: View = { ...testView, status: 'playing', legalActions: [pass] };
beforeEach(() => { localStorage.clear(); vi.useFakeTimers(); });
afterEach(() => { cleanup(); vi.useRealTimers(); localStorage.clear(); });
const advance = (ms = 550) => act(() => vi.advanceTimersByTime(ms));

describe('opt-in automatic pass', () => {
  it('cancels an armed pass while the saved table is paused and waits a full delay after resume', () => {
    const submit = vi.fn();
    const props = { enabled: true, onEnabledChange: vi.fn(), busy: false, uncertain: false, connection: 'online' as const, onAction: submit };
    const { rerender } = render(<AutoPass {...props} view={emptyWindow} />);
    advance(300);
    rerender(<AutoPass {...props} view={{ ...emptyWindow, pause: { pausedAtMs: 2000, pausedBy: 1 } }} />);
    expect(screen.getByText('牌桌已暂停，自动让过已暂停')).toBeInTheDocument();
    advance(86_400_000); expect(submit).not.toHaveBeenCalled();
    rerender(<AutoPass {...props} view={{ ...emptyWindow, version: 2 }} />);
    advance(549); expect(submit).not.toHaveBeenCalled();
    advance(1); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
  });
  it('cancels the product timer for every projected intent status and resumes only after the server removes the window', () => {
    const submit = vi.fn();
    const { rerender } = render(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
    for (const status of ['composing', 'passed'] as const) {
      advance(300);
      rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...emptyWindow, responseWindow: { id: 'intent-window', stackTopId: 'effect', holderTeam: 0, canBegin: false, members: [{ playerId: 'p0', status }] } }} busy={false} uncertain={false} connection="online" onAction={submit} />);
      expect(screen.getByText('连锁决定期间，自动让过已暂停')).toBeInTheDocument();
      advance(10_000); expect(submit).not.toHaveBeenCalled();
      rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
    }
    advance(549); expect(submit).not.toHaveBeenCalled();
    advance(1); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
  });
  it('reflects its controlled preference, submits once per version and cancels when stopped', () => {
    const submit = vi.fn(); const change = vi.fn();
    const props = { view: emptyWindow, busy: false, uncertain: false, connection: 'online' as const, onAction: submit, onEnabledChange: change };
    const { rerender } = render(<AutoPass {...props} enabled={false} />);
    expect(screen.getByRole('switch', { name: '跳过无关' })).not.toBeChecked();
    advance(1000); expect(submit).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('switch'));
    expect(change).toHaveBeenCalledExactlyOnceWith(true);
    rerender(<AutoPass {...props} enabled={true} />);
    advance(549); expect(submit).not.toHaveBeenCalled();
    advance(1); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
    rerender(<AutoPass {...props} view={{ ...emptyWindow }} enabled={true} />);
    advance(1100); expect(submit).toHaveBeenCalledTimes(1);
    rerender(<AutoPass {...props} view={{ ...emptyWindow, version: 2 }} enabled={true} />);
    advance(300); fireEvent.click(screen.getByRole('switch'));
    expect(change).toHaveBeenLastCalledWith(false);
    rerender(<AutoPass {...props} view={{ ...emptyWindow, version: 2 }} enabled={false} />);
    advance(1000); expect(submit).toHaveBeenCalledTimes(1);
  });
  it('cancels pending automation for real actions, any chooser, unsafe connection or unconfirmed command', () => {
    const submit = vi.fn();
    const { rerender } = render(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
    const blockers = [
      { view: { ...emptyWindow, legalActions: [pass, { id: 'asset', kind: 'asset', label: '建立资产', cardId: 'card-a' }] } },
      { view: { ...emptyWindow, pendingChoice: testChoice } },
      { view: { ...emptyWindow, waitingChoice: { playerId: 'p1', kind: 'investigation', title: '排序调查牌' } } },
      { busy: true }, { uncertain: true }, { connection: 'offline' as const },
      { view: { ...emptyWindow, status: 'finished' as const } },
    ];
    for (const blocker of blockers) {
      rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
      advance(300);
      rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} {...blocker} />);
      advance(1000);
      expect(submit).not.toHaveBeenCalled();
    }
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
  });
  it('preserves an authoritative fast sacrifice response on a nonempty stack and still passes a sole-pass stack window', () => {
    const submit = vi.fn();
    const stack = [{ id: 'opponent-effect', label: '对方指定角色', controller: 'p1', targetId: 'victim-instance', targets: ['victim-instance'] }];
    const fast = { id: 'fast-sacrifice', kind: 'activate', label: '牺牲并响应', cardId: 'source-instance', abilityId: 'fast-sacrifice', costSelected: ['victim-instance'] };
    const window: View = { ...emptyWindow, stack, legalActions: [pass, fast] };
    const { rerender } = render(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={window} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(1200); expect(submit).not.toHaveBeenCalled();
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 2, legalActions: [pass] }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(300);
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 3 }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(1200); expect(submit).not.toHaveBeenCalled();
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 4, legalActions: [pass] }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(); expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
  });
  it('cancels the old version timer and waits a full delay for the new authoritative pass', () => {
    const submit = vi.fn();
    const { rerender } = render(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={emptyWindow} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(300);
    const nextPass = { ...pass, id: 'pass-version-2' };
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...emptyWindow, version: 2, legalActions: [nextPass] }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(250); expect(submit).not.toHaveBeenCalled();
    advance(299); expect(submit).not.toHaveBeenCalled();
    advance(1); expect(submit).toHaveBeenCalledExactlyOnceWith(nextPass);
  });
  it('cancels a pending stack pass when either private or public chooser arrives midway', () => {
    const submit = vi.fn();
    const window = { ...emptyWindow, stack: [{ id: 'effect', label: '待结算', controller: 'p1' }] };
    const { rerender } = render(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={window} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(300);
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 2, pendingChoice: testChoice }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(1000); expect(submit).not.toHaveBeenCalled();
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 3 }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(300);
    rerender(<AutoPass enabled={true} onEnabledChange={vi.fn()} view={{ ...window, version: 4, waitingChoice: { playerId: 'p1', kind: 'target', title: '选择牺牲角色' } }} busy={false} uncertain={false} connection="online" onAction={submit} />);
    advance(1000); expect(submit).not.toHaveBeenCalled();
  });
});

describe('single-turn senator shortcut', () => {
  const senator = {kind:'activate',id:'act',cardId:'senator',abilityId:'batch3-xq22-orient',label:'横置或重置'};
  const other = {...senator,id:'other',abilityId:'different'};
  const turn: View = {...emptyWindow,phase:'confrontation',legalActions:[pass,senator],regions:[{
    id:'r',name:'伦敦',index:0,cardId:'world',threshold:4,points:2,influence:[0,0],
    characters:[{...testView.hand[0],cardId:'XQ22',instanceId:'senator'}],
  }]};
  const props = {enabled:false,onEnabledChange:vi.fn(),busy:false,uncertain:false,connection:'online' as const};
  const toggle = () => screen.getByRole('switch',{name:'本回合忽略议员'});
  it('opts in for one seat and turn, never activates the card, and cancels for other choices', () => {
    const submit=vi.fn();
    const ui=(view:View)=><AutoPass {...props} view={view} onAction={submit}/>;
    const {rerender}=render(ui(turn));
    advance();expect(submit).not.toHaveBeenCalled();
    fireEvent.click(toggle());
    advance(300);
    rerender(ui({...turn,legalActions:[pass,senator,other]}));
    advance();expect(submit).not.toHaveBeenCalled();
    rerender(ui(turn));advance();
    expect(submit).toHaveBeenCalledExactlyOnceWith(pass);
    rerender(ui({...turn,turn:2,version:2}));advance();
    expect(toggle()).not.toBeChecked();expect(submit).toHaveBeenCalledTimes(1);
  });
  it('only passes an untargeted live response if all sources are the senator', () => {
    const submit=vi.fn();
    const top={id:'event',controller:'p1',label:'事件'};
    const win:NonNullable<View['responseWindow']>={id:'w',stackTopId:'event',holderTeam:0,canBegin:true,
      members:[{playerId:'p0',status:'undecided',deadlineMs:90000}],previewSources:[senator]};
    const ui=(patch:Partial<View>)=><AutoPass {...props} onAction={submit} view={{...turn,legalActions:[pass],stack:[top],responseWindow:win,serverNowMs:0,...patch}}/>;
    const {rerender}=render(ui({}));
    fireEvent.click(toggle());
    for(const state of [
      {responseWindow:{...win,previewSources:[senator,other]}},
      {responseWindow:{...win,previewSources:[]}},
      {pendingChoice:testChoice},
      {stack:[{...top,targetSummaries:[{kind:'player',instanceId:'p0',label:'甲',valid:true,status:'valid' as const}]}]},
    ]) {rerender(ui(state));advance();}
    expect(submit).not.toHaveBeenCalled();
    rerender(ui({}));advance();
    expect(submit).toHaveBeenCalledExactlyOnceWith({kind:'passResponse',windowId:'w'});
  });
});

describe('turn-scoped response preferences', () => {
  const ability = {kind:'activate',cardId:'instance-a',abilityId:'first'};
  const props = {enabled:false,onEnabledChange:vi.fn(),busy:false,uncertain:false,connection:'online' as const};
  const frame: View = {...emptyWindow,serverNowMs:100,stack:[{id:'e',controller:'p0',label:'事件'}],
    responseWindow:{id:'first',stackTopId:'e',holderTeam:0,canBegin:true,previewSources:[ability],
      members:[{playerId:'p0',status:'undecided',deadlineMs:8000}]}};
  const toggle = (name: RegExp) => fireEvent.click(screen.getByLabelText(name));
  it('reserves one live response across revisions and leaves the following one to the preference', () => {
    const submit = vi.fn();
    const ui = (view:View) => <AutoPass {...props} enabled view={view} onAction={submit}/>;
    const {rerender} = render(ui(emptyWindow));
    toggle(/保留下一次/);
    rerender(ui(frame));advance();
    rerender(ui({...frame,version:2}));advance();
    expect(submit).not.toHaveBeenCalled();
    rerender(ui({...frame,version:3,responseWindow:{...frame.responseWindow!,id:'second'}}));advance();
    expect(submit).toHaveBeenCalledExactlyOnceWith({kind:'passResponse',windowId:'second'});
    expect(screen.getByLabelText(/保留下一次/)).not.toBeChecked();
  });
  it('skips friendly responses only and protects direct targets and incomplete previews', () => {
    const submit = vi.fn();
    const ui = (patch:Partial<View>) => <AutoPass {...props} view={{...frame,...patch}} onAction={submit}/>;
    const {rerender} = render(ui({}));
    toggle(/只在对手/);
    for(const patch of [
      {stack:[{...frame.stack[0],controller:'p1'}]}, {stack:[{...frame.stack[0],targetId:'p0'}]},
      {stack:[{...frame.stack[0],targets:['instance-a']}]}, {responseWindow:{...frame.responseWindow!,previewSources:[]}},
      {serverNowMs:7800}, {turn:2},
    ]) {rerender(ui(patch));advance();}
    expect(submit).not.toHaveBeenCalled();
    expect(screen.getByLabelText(/只在对手/)).not.toBeChecked();
    rerender(ui({turn:2}));toggle(/只在对手/);advance();
    expect(submit).toHaveBeenCalledExactlyOnceWith({kind:'passResponse',windowId:'first'});
  });
  it('mutes an individual ability, stops for other copies, sources, inspection or a changed seat', () => {
    const submit = vi.fn();
    const ui = (sources: typeof ability[], patch:Partial<View>={}, inspecting=false) =>
      <AutoPass {...props} enabled inspecting={inspecting} onAction={submit}
        view={{...frame,responseWindow:{...frame.responseWindow!,previewSources:sources},...patch}}/>;
    const {rerender} = render(ui([ability]));
    toggle(/无知路人/);
    for (const extra of [{cardId:'copy'},{kind:'play'},{abilityId:'second'}]) {
      rerender(ui([ability,{...ability,...extra}]));advance();
    }
    rerender(ui([ability],{},true));advance();
    rerender(ui([ability],{phase:'action',responseWindow:undefined,legalActions:[pass,{...ability,id:'a',label:'发动'}]}));advance();
    expect(submit).not.toHaveBeenCalled();
    rerender(ui([ability]));advance();
    expect(submit).toHaveBeenCalledExactlyOnceWith({kind:'passResponse',windowId:'first'});
    rerender(ui([ability],{you:'p1'}));
    expect(screen.getByLabelText(/无知路人/)).not.toBeChecked();
  });
});

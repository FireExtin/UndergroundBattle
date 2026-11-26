// Compare the public target and owner DOM with the current Native room.
import {render} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {kernel as abi,catalog} from '../../../rust-game-wasm/tests/current-kernel.mjs';
import {loadCurrentFixture} from '../../../tools/current-native-source.mjs';
import {StackTargets} from './ResponseWindow';
import {Table} from './Table';
const fixture=loadCurrentFixture('xq23-owner');
const core=loadCurrentFixture('xq23');
const actor=core.scenarios.find(s=>s.name==='actor-0');
const paid=actor.steps.find(r=>!r.expected.errorCode && r.command.action.action?.abilityId==='xq23-return-asset-become-asset');
const control=paid.expected.state;
const game=JSON.parse(control).game, targetId=game.stack[0].target;
const otherAssetId=game.players[0].assets.find(card=>card.id!==targetId).id;
const invalid=core.invalid.filter(row=>row.name.startsWith('target-summary-'));
expect(game.stack[0].frame.targets[0].public).toMatchObject({instanceId:targetId,kind:'asset'});
expect(invalid.map(row=>row.name).sort()).toEqual(['target-summary-character-kind','target-summary-empty-uid','target-summary-hidden-kind','target-summary-other-asset-uid']);
beforeEach(()=>sessionStorage.clear());afterEach(()=>sessionStorage.clear());

it.each([0,1,2,3])('seat%s binds the real paid target UID to the public target DOM',seat=>{
 const view=JSON.parse(abi.view(control,seat)),effect=view.stack[0];
 expect(effect.targetSummaries[0].instanceId).toBe(targetId);
 const mounted=render(<StackTargets effect={effect} view={view}/>);
 expect(mounted.container.querySelector(`[data-target-instance="${targetId}"]`)).toHaveAttribute('data-target-valid','true');
 expect(mounted.container.querySelector(`[data-target-instance="${otherAssetId}"]`)).toBeNull();
});

it.each(invalid)('$name cannot produce a view for a target DOM',bad=>{
 expect(()=>abi.view(bad.state,0)).toThrow(/XQ23/);
});

it('removes the departed owner asset from the actual table while retaining a live foreign owner asset',()=>{
 const before=JSON.parse(fixture.beforeElimination).game;
 const removed=before.players[0].assets.find(c=>c.definition==='XQ23'&&c.owner===2).id;
 const retained=before.players[0].assets.find(c=>c.definition==='XQ23'&&c.owner===3).id;
 const view=JSON.parse(abi.view(fixture.afterElimination,0));
 expect(view.players[2]).toMatchObject({eliminated:true,score:4});expect(view.players[3]).toMatchObject({eliminated:false,score:2});
 const mounted=render(<Table view={view} catalog={catalog} busy={false} connection='online' onAction={vi.fn()}/>);
 expect(mounted.container.querySelector(`[data-card-instance="${removed}"]`)).toBeNull();
 const asset=mounted.container.querySelector(`[data-card-instance="${retained}"]`);
 expect(asset).toHaveAccessibleName('查看资产');expect(asset).toHaveAttribute('data-card-owner','p3');expect(asset).toHaveAttribute('data-card-controller','p0');
});

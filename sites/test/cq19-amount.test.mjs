import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {tsImport} from 'tsx/esm/api';
import {harness} from './xq23-http-harness.mjs';
import {kernel} from '../../rust-game-wasm/tests/current-kernel.mjs';

const {actionForRoom} = await tsImport('../../web/src/game/api.ts', import.meta.url);
const catalog = JSON.parse(kernel.catalog());
for (const [seed, commandIndex, seat, target, amount] of [
  [100007, 640, 1, 'i346', 1],
  [100030, 505, 0, 'i359', 0],
]) {
  test(`CQ19 HTTP seed ${seed} spends ${amount} charge`, async t => {
    const layout = new URL(`../../rust-game-wasm/examples/support/selfplay/cq19-${commandIndex}.json`, import.meta.url);
    const state = readFileSync(layout, 'utf8').trimEnd().replaceAll('@RULES@', catalog.rulesVersion)
      .replaceAll('@POOL@', catalog.cardPoolVersion).replaceAll('@ENGINE@', catalog.engineVersion);
    const views = [0, 1].map(s => JSON.parse(kernel.view(state, s)));
    const h = await harness(t, {initial: {state, views}});
    const view = (await h.api('state', seat)).body;
    const shot = view.legalActions.find(a => a.abilityId === 'import20-cq19-fire' && a.targetId === target && a.amount === amount);
    const command = {commandId: `selfplay-${commandIndex}`, expectedVersion: view.version, action: actionForRoom(view, shot)};
    const expected = JSON.parse(kernel.applyRoom(state, seat, JSON.stringify(command), '0'));
    assert.equal(expected.outcome, 'accepted');
    const result = await h.api('commands', seat, command);
    assert.equal(result.status, 200, JSON.stringify(result.body));
    assert.equal((await h.store().room(h.id)).state, expected.state);
  });
}

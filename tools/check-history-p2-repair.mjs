// Fresh native prepared layouts and public Room commands, not browser play.
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import path from 'node:path';
import {kernel} from '../rust-game-wasm/tests/current-kernel.mjs';
import {assertCurrentCatalog, assertCurrentSourceBindings, currentWasmSha256,
  currentSourceManifestSha256, sha256, writeCurrentFixture} from './current-native-source.mjs';

const [directory, output] = process.argv.slice(2);
assert(directory, 'Pass freshly exported INDEPENDENT_HISTORY_OUT');
const names = ['jc055-unknown-payment-carrier', 'jz23-unknown-reveal',
  'jz26-composing-actual-trigger', 'jz34-attached-choice', 'moscow-attached-choice',
  'wm040-attached', 'wm040-board-control'];
const files = readdirSync(directory).filter(n => n.endsWith('.json')).sort();
assert.deepEqual(files.map(n => n.slice(0, -5)), names);
const scenarios = [], inputs = [];
let commands = 0, views = 0, rejected = 0, malformedRejections = 0, departedControls = 0;
for (const file of files) {
  const bytes = readFileSync(path.join(directory, file)), scenario = JSON.parse(bytes);
  scenario.name = file.slice(0, -5);
  assertCurrentCatalog(scenario.catalog);
  assertCurrentSourceBindings(scenario.sourceBindings);
  let state = scenario.initialState;
  assert.equal(typeof state, 'string');
  for (let seat = 0; seat < 4; seat++) {
    assert.deepEqual(JSON.parse(kernel.view(state, seat)), scenario.initialViews[seat]); views++;
  }
  for (const step of scenario.steps) {
    const actual = JSON.parse(kernel.applyRoom(state, step.seat, JSON.stringify(step.command), '0'));
    assert.deepEqual(actual, step.expected, `${scenario.name}/${commands}`);
    assert.equal(actual.state, step.expected.state, 'opaque state bytes');
    state = actual.state;
    for (let seat = 0; seat < 4; seat++) {
      assert.deepEqual(JSON.parse(kernel.view(state, seat)), step.views[seat]); views++;
    }
    if (actual.outcome === 'rejected') rejected++;
    commands++;
  }
  const observation = scenario.observation;
  if (observation?.mutatedState) {
    assert.equal(typeof observation.mutatedState, 'string');
    const message = file.startsWith('jc055') ? 'JC055时间费用载体不是登记卡牌'
      : '召集人的历史现身观察不是登记卡牌';
    for (const invoke of [() => kernel.view(observation.mutatedState, 0),
      () => kernel.pollRoom(observation.mutatedState, 0, '0'),
      () => kernel.applyRoom(observation.mutatedState, 0, '{}', '0')]) {
      let caught;
      try { invoke(); } catch (error) { caught = error; }
      assert.equal(caught, message, 'recoverable domain error, not WASM trap'); malformedRejections++;
    }
    const control = observation.departedHistoryControl;
    assert.equal(typeof control.state, 'string');
    for (let seat = 0; seat < 4; seat++) {
      assert.deepEqual(JSON.parse(kernel.view(control.state, seat)), control.views[seat]); views++;
    }
    departedControls++;
  }
  scenarios.push(scenario);
  inputs.push({file, bytes: bytes.length, sha256: sha256(bytes)});
}
if (output) writeCurrentFixture(output, {format: 'history-p2-repair-room-v1', scenarios});
console.log(JSON.stringify({ok: true, scenarios: scenarios.length, commands, views,
  rejectedCommands: rejected, malformedRejections, departedControls,
  wasmSha256: currentWasmSha256, currentSourceManifestSha256, inputs,
  fullTransitionsEqual: true, opaqueStateUnchanged: true,
  scope: 'Fresh Native/WASM targeted parity, not browser acceptance or full suite'}));

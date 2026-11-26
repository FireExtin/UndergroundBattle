// Native serializations are opaque. Compare the complete transitions and each seat projection.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { kernel, catalog } from './current-kernel.mjs';

const count = { scenarios: 0, commands: 0, projections: 0, quotes: 0, polls: 0, duplicates: 0, invalid: 0 };
const read = file => JSON.parse(readFileSync(file, 'utf8'));
function views(state, projections) {
  projections.forEach((expected, seat) => {
    assert.deepEqual(JSON.parse(kernel.view(state, seat)), expected);
    count.projections++;
  });
}
const invalidCommand = JSON.stringify({commandId: 'restore-probe', expectedVersion: 0, action: {kind: 'pauseRoom'}});
function invalid(row) {
  for (let seat = 0; seat < 4; seat++) {
    for (const call of [() => kernel.view(row.state, seat), () => kernel.applyRoom(row.state, seat, invalidCommand, '0'),
      () => kernel.quoteRoom(row.state, seat, '{}'), () => kernel.pollRoom(row.state, seat, '0')]) {
      assert.throws(call, error => !row.roomError || String(error) === row.roomError);
    }
  }
  count.invalid++;
}
function step(row) {
  const time = row.serverNowMs ?? '0';
  if (row.kind === 'quote') {
    const quote = () => JSON.parse(kernel.quoteRoom(row.state, row.seat, JSON.stringify(row.request)));
    if (row.error) assert.throws(quote, error => String(error) === row.error);
    else assert.deepEqual(quote(), row.expected);
    count.quotes++;
    return row.state;
  }
  let state = row.state;
  if (row.command || row.kind === 'poll') {
    const apply = input => JSON.parse(kernel.applyRoom(input, row.seat, JSON.stringify(row.command), time));
    const actual = row.kind === 'poll' ? JSON.parse(kernel.pollRoom(state, row.seat, time)) : apply(state);
    assert.deepEqual(actual, row.expected);
    state = actual.state;
    if (row.kind === 'poll') count.polls++;
    else count.commands++;
    if (row.duplicate) {
      assert.deepEqual(apply(state), row.duplicate);
      count.duplicates++;
    }
  }
  if (row.views) views(state, row.views);
  return state;
}
function scenario(entry) {
  let state = entry.initial?.state ?? entry.initialState;
  if (entry.initial?.views) views(state, entry.initial.views);
  for (const row of entry.steps) {
    assert.equal(row.state, state, entry.name);
    state = step(row);
  }
  if (entry.finalState) assert.equal(state, entry.finalState);
  count.scenarios++;
}
function packet(data) {
  if (data.catalog) assert.deepEqual(data.catalog, catalog);
  for (const entry of data.scenarios ?? data.cases ?? [data]) scenario(entry);
  for (const row of data.invalid ?? []) invalid(row);
  for (const row of data.legalRestores ?? []) {
    views(row.state, row.views);
    if (row.continuation) step({state: row.state, ...row.continuation});
  }
}
function records(directory, check) {
  const names = readdirSync(directory).filter(name => name.endsWith('.json')).sort();
  assert.ok(names.length, directory);
  for (const name of names) check(read(join(directory, name)));
}
if (process.argv[2] === '--generated') {
  const root = process.argv[3], raw = join(root, 'raw');
  for (const name of ['bq035', 'jc035', 'jc037', 'jc041', 'jc041-regions', 'jc044', 'jc046', 'jc054', 'jc057', 'jc060', 'jc066',
    'jc095', 'jz46', 'msjc0405', 'response-preview', 'wm062', 'xq23', 'xq23-owner', 'core-candidate']) {
    try { packet(read(join(root, name + '.json'))); } catch (cause) { throw Error(name, {cause}); }
  }
  records(join(raw, 'jc046/invalid'), invalid);
  for (const name of ['jc052', 'jc061', 'jc087', 'jc094', 'jz35', 'wm023', 'wm038', 'wm056', 'xq25']) {
    records(join(raw, name, 'trace'), step);
    records(join(raw, name, 'invalid'), invalid);
  }
  for (const name of ['jz31', 'jz48', 'jz49', 'jz55', 'jc089']) {
    records(join(raw, name, 'trace'), step);
    records(join(raw, name, 'chains'), scenario);
  }
  records(join(raw, 'jz55/receipts'), row => {
    const actual = JSON.parse(kernel.applyRoom(row.initialState, row.expected.seat, JSON.stringify(row.command), '0'));
    assert.deepEqual(actual, row.expected);
    assert.equal(actual.state, row.persistedState);
    count.commands++;
  });
} else {
  for (const path of process.argv.slice(2)) packet(read(path));
}
assert.ok(count.scenarios && count.commands && count.projections);
console.log(JSON.stringify(count));

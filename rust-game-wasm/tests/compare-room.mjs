// Compare Native Room traces without parsing the opaque state inside an envelope.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { kernel, catalog } from './current-kernel.mjs';

let cases = 0, commands = 0, projections = 0, duplicates = 0;
function compareViews(state, views) {
  views.forEach((expected, seat) => {
    assert.deepEqual(JSON.parse(kernel.view(state, seat)), expected);
    projections++;
  });
}
for (const path of process.argv.slice(2)) {
  const packet = JSON.parse(readFileSync(path, 'utf8'));
  assert.deepEqual(packet.catalog, catalog);
  assert.ok(packet.cases.length);
  for (const scenario of packet.cases) {
    let state = scenario.initial.state;
    compareViews(state, scenario.initial.views);
    for (const row of scenario.steps) {
      assert.equal(row.state, state, scenario.name);
      const apply = input => JSON.parse(kernel.applyRoom(input, row.seat, JSON.stringify(row.command), row.serverNowMs));
      const actual = apply(state);
      assert.deepEqual(actual, row.expected, scenario.name);
      state = actual.state;
      compareViews(state, row.views);
      if (row.duplicate) {
        assert.deepEqual(apply(state), row.duplicate, scenario.name);
        duplicates++;
      }
      commands++;
    }
    cases++;
  }
}
assert.ok(cases && commands && projections);
console.log(JSON.stringify({cases, commands, projections, duplicates}));

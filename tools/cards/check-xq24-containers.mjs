// Actual Native-produced opaque inputs; production WASM restore entrypoints.
// Never parse/reserialize a state: the regression producer uses u64::MAX.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { pathToFileURL } from 'node:url';
import { resolve } from 'node:path';

const [bindingsPath = 'rust-game-wasm/pkg/hegemony_wasm.js', output, nativeDirectory] = process.argv.slice(2);
const bindings = pathToFileURL(resolve(bindingsPath));
const abi = await import(bindings.href);
const wasm = readFileSync(new URL('./hegemony_wasm_bg.wasm', bindings));
abi.initSync({ module: wasm });
const root = new URL('../../', import.meta.url);
const catalog = JSON.parse(abi.catalog());
assert(nativeDirectory, 'Provide current Native XQ24 outputs');
const pool = JSON.parse(readFileSync(new URL('rust-game/data/cards.json',root)));
assert.equal(catalog.engineVersion,pool.engineVersion);
assert.equal(catalog.cardPoolVersion,pool.cardPoolVersion);
const report = { passed:false, normalScenarios:0, normalCommands:0, seatViews:0,
  wasmBytes:wasm.length, wasmSha256:createHash('sha256').update(wasm).digest('hex') };
// Previously exported real Native Room commands retain exactly the same result.
// Includes optional acceptance/decline, source movement/removal and lost regions.
const scenarios = readdirSync(resolve(nativeDirectory, 'room')).filter(name => name.endsWith('.json')).sort()
  .map(name => JSON.parse(readFileSync(resolve(nativeDirectory, 'room', name))));
const legal = { catalog: scenarios[0]?.catalog, scenarios };
assert.deepEqual(JSON.parse(abi.catalog()), legal.catalog);
for (const scenario of legal.scenarios) {
  if (nativeDirectory) assert.deepEqual(scenario.catalog, legal.catalog);
  let previous;
  for (const s of scenario.steps) {
    if (previous !== undefined) assert.equal(s.state, previous);
    const result = JSON.parse(abi.applyRoom(s.state, s.seat, JSON.stringify(s.command), s.serverNowMs));
    assert.deepEqual(result, s.expected);
    assert.equal(result.state, s.expected.state);
    for (let seat=0; seat<s.views.length; seat++) {
      assert.deepEqual(JSON.parse(abi.view(result.state, seat)), s.views[seat]);
      report.seatViews++;
    }
    previous=result.state; report.normalCommands++;
  }
  report.normalScenarios++;
}
assert.equal(report.normalScenarios, 12);
assert.equal(report.normalCommands, 117);
report.passed = true;
if (output) writeFileSync(output, JSON.stringify(report, null, 2)+'\n');
console.log(JSON.stringify(report));

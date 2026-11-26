import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { catalog, moduleBytes } from '../rust-game-wasm/tests/current-kernel.mjs';

export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');
export const currentWasmSha256 = sha256(moduleBytes);
export const currentIdentity = Object.fromEntries(
  ['rulesVersion', 'cardPoolVersion', 'engineVersion'].map(key => [key, catalog[key]]));

function fixturePath(name) {
  assert(/^[a-z0-9-]+$/.test(name), 'Expected a Native scenario name');
  const directory = process.env.NATIVE_FIXTURE_DIR;
  if (!directory) throw Error('Run scripts/check.sh or set NATIVE_FIXTURE_DIR to its generated Native inputs.');
  return path.join(directory, name + '.json');
}

export function loadCurrentFixture(name) {
  const fixture = JSON.parse(readFileSync(fixturePath(name), 'utf8'));
  if (fixture.catalog) assert.deepEqual(fixture.catalog, catalog, name + ' Native/WASM catalog');
  if (fixture.wasmSha256) assert.equal(fixture.wasmSha256, currentWasmSha256, name + ' WASM bytes');
  return fixture;
}

export function writeCurrentFixture(name, fixture) {
  writeFileSync(fixturePath(name), JSON.stringify(fixture));
}

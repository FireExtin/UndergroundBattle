import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { routeKernels } from '../../sites/src/kernel-router.mjs';
import { kernel } from './current-kernel.mjs';

const read = file => JSON.parse(readFileSync(join(process.argv[2], file)));
const router = routeKernels(kernel);
function retired(state) {
  assert.throws(() => router.view(state, 0), e => e.status === 410 && e.code === 'unsupported_room_version');
}
let count = 0;
for (const entry of read('commands.json').cases) {
  const steps = read(entry.fixtureFile).steps;
  retired(steps[0].state);
  count++;
}
for (const scenario of [...read('bq058.json').cases, read('death.json')]) {
  retired(scenario.initial.state);
  count++;
}
console.log(`Retired engine returned 410 for ${count} recorded rooms.`);

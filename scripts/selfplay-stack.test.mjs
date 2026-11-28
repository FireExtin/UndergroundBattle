import test from 'node:test';
import assert from 'node:assert/strict';
import { tmpdir } from 'node:os';
import { game } from './selfplay-stack.mjs';

for (const [mode, seats] of [['duel',2],['teams',4]]) {
  test(`byte-exact seat projections through the ${mode} lobby and first mulligans`,async()=>{
    const row=await game({mode,seed:'18446744073709551615',limit:18,out:tmpdir()});
    assert.equal(row.outcome,'maxSteps',row.failure);
    assert.equal(row.auditSeats,seats);
    assert.ok(row.privacyViews>row.steps*seats);
    assert.equal(row.steps,18);
  });
}

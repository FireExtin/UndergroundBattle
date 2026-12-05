import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
export const kernel = require('../pkg/hegemony_wasm.js');
kernel.initSync({ module: readFileSync(require.resolve('../pkg/hegemony_wasm_bg.wasm')) });
export const catalog = JSON.parse(kernel.catalog());

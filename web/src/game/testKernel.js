import { kernel, catalog } from '../../../rust-game-wasm/tests/current-kernel.mjs';

export { kernel, catalog };
export const definitions = new Map(catalog.cards.map(c => [c.id, c]));

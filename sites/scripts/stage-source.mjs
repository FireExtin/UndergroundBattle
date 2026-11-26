// Copy only the game, adapter and existing WASM into a standalone private Site checkout.
// Raw rule PDFs, the original card archive, runtime databases, traces and credentials stay out.
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';

const project = fileURLToPath(new URL('../', import.meta.url));
if (existsSync(project + 'web/package.json')) throw new Error('Stage from the product Git checkout, not an already staged Site source.');
const repository = fileURLToPath(new URL('../../', import.meta.url));
const destination = process.argv[2];
if (!destination || !path.isAbsolute(destination) || path.relative(repository, destination).startsWith('..') === false) {
  throw new Error('Use a separate absolute Site checkout outside the original repository.');
}
const manifest = JSON.parse(readFileSync(project + '.openai/hosting.json', 'utf8'));
if (existsSync(destination) && readdirSync(destination).length) {
  const prior = JSON.parse(readFileSync(path.join(destination, '.openai/hosting.json'), 'utf8'));
  if (prior.project_id !== manifest.project_id) throw new Error('Preserve this destination; it belongs to a different project.');
}
// Plan this finite copy list before any write/remove, including nested parents.
const copies = [];
const copy = (from, relative, directory = false) => copies.push({ from, relative, directory });
for (const file of ['package.json', 'package-lock.json', 'wrangler.jsonc', 'drizzle.config.ts', 'README.md', '.openai/hosting.json']) copy(project + file, file);
for (const directory of ['src', 'db', 'drizzle', 'test', 'scripts']) copy(project + directory, directory, true);
copy(repository + 'tools', 'tools', true);
copy(repository + 'docs/factions/card-specifications.json', 'docs/factions/card-specifications.json');
copy(repository + 'docs/factions/import20-rulings-2026-10-24.json', 'docs/factions/import20-rulings-2026-10-24.json');
for (const file of ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml']) copy(repository + file, file);
copy(repository + 'rust-game-wasm/build.sh', 'rust-game-wasm/build.sh');
copy(repository + 'web/src', 'web/src', true);
copy(repository + 'web/public', 'web/public', true);
// Preserve relative public symlinks and copy only their canonical targets.
const specs = JSON.parse(readFileSync(repository + 'docs/factions/card-specifications.json')).cards;
const pool = JSON.parse(readFileSync(repository + 'rust-game/data/cards.json'));
const faces = readdirSync(repository + 'web/public/cards').map(filename => path.parse(filename).name);
const sources = new Set([...faces, ...pool.cards.map(card => card.id)].map(id => specs[id].sourceVerification.imagePath));
for (const source of sources) copy(repository + source, source);
for (const file of ['package.json', 'package-lock.json', 'index.html', 'vite.config.ts', 'tsconfig.json', 'tsconfig.app.json', 'tsconfig.node.json']) copy(repository + 'web/' + file, 'web/' + file);
for (const crate of ['rust-game', 'rust-game-wasm']) {
  copy(repository + crate + '/src', crate + '/src', true);
  for (const directory of ['tests', 'examples']) if (existsSync(repository + crate + '/' + directory))
    copy(repository + crate + '/' + directory, crate + '/' + directory, true);
  for (const file of ['Cargo.toml', 'Cargo.lock']) if (existsSync(repository + crate + '/' + file)) copy(repository + crate + '/' + file, crate + '/' + file);
}
// Only executable card definitions belong in the bounded Site source.
// Research/evidence indexes can contain every archived record and stay private in the original repository.
const removedDirectories = ['rust-game/data', 'rust-game-wasm/frozen', 'docs/evidence'];
copy(repository + 'rust-game/data/cards.json', 'rust-game/data/cards.json');
for (const file of ['hegemony_wasm.js', 'hegemony_wasm_bg.wasm']) copy(repository + 'rust-game-wasm/pkg/' + file, 'rust-game-wasm/pkg/' + file);
// The standalone Site ships only the current core. Historical evidence stays in Git.
const wasmDestination = path.join(destination, 'rust-game-wasm');
if (existsSync(wasmDestination)) {
  for (const name of readdirSync(wasmDestination).filter(name => /^legacy-v0\.2\.\d+(?:-resource-policy)?$/.test(name))) removedDirectories.push('rust-game-wasm/' + name);
}
mkdirSync(destination, { recursive: true });
for (const relative of removedDirectories) rmSync(path.join(destination, relative), { recursive: true, force: true });
for (const { from, relative, directory } of copies) {
  const to = path.join(destination, relative);
  if (directory) rmSync(to, { recursive: true, force: true });
  mkdirSync(path.dirname(to), { recursive: true });
  cpSync(from, to, { recursive: directory, verbatimSymlinks: true });
}
writeFileSync(path.join(destination, '.gitignore'), 'node_modules\n/.build-cache/\ndist/\n.wrangler/\ngenerated/\n/public/\nweb/dist/\nrust-game/target/\nrust-game-wasm/target/\n.env*\n.sites-runtime/\n');
// Sites flattens the adapter by one directory. Relocate only literal links
// from adapter tests/scripts to shared repository inputs; game code stays unchanged.
for (const directory of ['test', 'scripts']) {
  const relocate = folder => {
    for (const entry of readdirSync(folder, {withFileTypes: true})) {
      const file = path.join(folder, entry.name);
      if (entry.isDirectory()) relocate(file);
      else if (entry.name.endsWith('.mjs')) {
        const source = readFileSync(file, 'utf8');
        const relocated = source.replace(/(['"])(\.\.\/)+(?=(?:tools|rust-game-wasm|rust-game|web|docs)\/)/g,
          (match, quote) => match.split('../').length > 2 ? quote + match.slice(quote.length + 3) : match);
        if (relocated !== source) writeFileSync(file, relocated);
      }
    }
  };
  relocate(path.join(destination, directory));
}
rmSync(path.join(destination, 'TEST_FIXTURE_STORAGE.md'), {force: true});
const wasmSha256 = createHash('sha256').update(readFileSync(repository + 'rust-game-wasm/pkg/hegemony_wasm_bg.wasm')).digest('hex');
const originalCommit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repository, encoding: 'utf8' }).trim();
writeFileSync(path.join(destination, 'source-provenance.json'), JSON.stringify({ originalRepository: 'https://github.com/FireExtin/UndergroundBattle.git', originalCommit, wasmSha256 }, null, 2) + '\n');
console.log(JSON.stringify({ checkout_path: destination, project_id: manifest.project_id, wasm_sha256: wasmSha256 }));

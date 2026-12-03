// Run from the product checkout: node tools/sync-sites-hosting.mjs <commit> <clean-site-checkout>
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

const git = (cwd, ...args) => execFileSync('git', args, { cwd, encoding: 'utf8' });
const [revision, directory] = process.argv.slice(2);
if (!revision || !directory) throw Error('Usage: node tools/sync-sites-hosting.mjs <commit> <clean-site-checkout>');
const repo = git('.', 'rev-parse', '--show-toplevel').trim();
const commit = git(repo, 'rev-parse', '--verify', '--end-of-options', revision + '^{commit}').trim();
const site = realpathSync(directory);
if (site === repo || site !== git(site, 'rev-parse', '--show-toplevel').trim()) throw Error('Choose a separate Site checkout root.');
git(site, 'ls-files', '--error-unmatch', '.openai/hosting.json', 'wrangler.jsonc');
if (git(site, 'status', '--porcelain')) throw Error('Save pending changes in the Site checkout before syncing.');

const temp = mkdtempSync(path.join(tmpdir(), 'sync-sites-'));
try {
  const source = path.join(temp, 'source'), stage = path.join(temp, 'stage');
  git(repo, 'clone', '--quiet', '--shared', '--no-checkout', '--', repo, source);
  git(source, 'checkout', '--quiet', '--detach', commit);
  const files = git(source, 'ls-files', '-z', '--',
    'sites/src', 'sites/db', 'sites/drizzle', 'sites/test', 'sites/scripts', 'sites/README.md',
    'sites/package*.json', 'sites/wrangler.jsonc', 'sites/drizzle.config.ts',
    'Cargo.*', 'rust-toolchain.toml', 'rust-game/build.rs', 'rust-game/data/cards.json', 'rust-game/data/effects',
    'rust-game*/Cargo.toml', 'rust-game/src', 'rust-game/examples', 'rust-game/tests',
    'rust-game-wasm/src', 'rust-game-wasm/examples', 'rust-game-wasm/tests', 'rust-game-wasm/build.sh',
    'web/src', 'web/public', 'web/package*.json', 'web/index.html', 'web/*config*.ts', 'web/tsconfig*.json',
    'tools/build-*.mjs', 'tools/current-native-source.*', 'tools/cards/scan-hash.mjs',
    'docs/factions/card-specifications.json', 'docs/factions/import20-rulings-2026-10-24.json'
  ).split('\0').filter(Boolean);
  const copy = (from, to) => {
    mkdirSync(path.dirname(to), { recursive: true });
    cpSync(from, to);
  };
  for (const file of files) {
    const from = path.join(source, file), to = path.join(stage, file.replace(/^sites\//, ''));
    if (lstatSync(from).isSymbolicLink()) {
      const original = path.relative(source, realpathSync(from));
      if (!file.startsWith('web/public/cards/') || !['resource/ymsj-fun.github.io/cards/', 'docs/factions/recovered-originals/'].some(dir => original.startsWith(dir)))
        throw Error('Unsupported source link: ' + file);
      copy(path.join(source, original), path.join(stage, original));
      copy(path.join(source, original), to);
    } else {
      copy(from, to);
    }
    // Flatten the adapter's imports, including the template literal in the CQ19 fixture.
    if (file.startsWith('sites/test/') && file.endsWith('.mjs')) {
      const content = readFileSync(to, 'utf8');
      writeFileSync(to, content.replace(/(['"`])\.\.\/\.\.\/(?=(?:tools|rust-game-wasm|rust-game|web|docs)\/)/g, '$1../'));
    }
    if (['tools/build-current-local-worker.mjs', 'tools/build-next20-public-test-worker.mjs'].includes(file)) {
      writeFileSync(to, readFileSync(to, 'utf8').replaceAll("'sites/", "'"));
    }
  }
  writeFileSync(path.join(stage, 'source-provenance.json'), JSON.stringify({
    originalRepository: 'https://github.com/FireExtin/UndergroundBattle.git', originalCommit: commit,
  }, null, 2) + '\n');
  // Remove obsolete mirrored files only. Hosting settings, historical notes and ignored local data belong to the Site.
  for (const file of git(site, 'ls-files', '-z').split('\0').filter(Boolean)) {
    const mirrored = /^(?:src|db|drizzle|scripts|test|tools|web|resource|rust-game|rust-game-wasm|docs\/factions)\//.test(file);
    const rootInput = ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'README.md', 'package.json', 'package-lock.json',
      'drizzle.config.ts', 'wrangler.jsonc'].includes(file);
    if ((mirrored || rootInput) && !existsSync(path.join(stage, file))) rmSync(path.join(site, file));
  }
  execFileSync('rsync', ['-a', '--checksum', stage + '/', site + '/']);
  console.log(commit);
} finally {
  rmSync(temp, { recursive: true, force: true });
}

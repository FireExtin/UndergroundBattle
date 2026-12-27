import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

test('sync the selected revision and public art while preserving Site settings and local data', t => {
  const dir = mkdtempSync(path.join(tmpdir(), 'sync-test-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (cwd, ...args) => execFileSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@localhost', ...args], { cwd });
  function checkout(name, files) {
    const root = path.join(dir, name);
    mkdirSync(root);
    git(root, 'init', '-q');
    for (const [file, data] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), data);
    }
    git(root, 'add', '.');
    git(root, 'commit', '-qm', 'base');
    return root;
  }
  const art = 'resource/ymsj-fun.github.io/cards/A.jpg';
  const source = checkout('product', {
    'sites/.openai/hosting.json': 'another Site', 'sites/wrangler.jsonc': '{}', 'sites/test/example.mjs': "import '../../tools/cards/scan-hash.mjs';",
    'rust-game/data/effects/a.json': '{}', 'rust-game/data/nn-card-slots.json': '["A"]', [art]: 'face', 'resource/private.pdf': 'private',
  });
  mkdirSync(path.join(source, 'web/public/cards'), { recursive: true });
  symlinkSync('../../../' + art, path.join(source, 'web/public/cards/A.jpg'));
  git(source, 'add', 'web');
  git(source, 'commit', '-qm', 'art');
  const revision = git(source, 'rev-parse', 'HEAD').toString().trim();
  writeFileSync(path.join(source, art), 'later');
  git(source, 'commit', '-qam', 'later');
  const site = checkout('site', {
    '.openai/hosting.json': 'overseas', 'wrangler.jsonc': '{}', 'test/removed.mjs': '', [art]: 'old scan', '.gitignore': '.wrangler/',
  });
  mkdirSync(path.join(site, '.wrangler'));
  writeFileSync(path.join(site, '.wrangler/db'), 'local');
  execFileSync(process.execPath, [fileURLToPath(new URL('./sync-sites-hosting.mjs', import.meta.url)), revision, site], { cwd: source });
  const read = file => readFileSync(path.join(site, file), 'utf8');
  assert.equal(read('.openai/hosting.json'), 'overseas');
  assert.equal(read('.wrangler/db'), 'local');
  assert.equal(read('test/example.mjs'), "import '../tools/cards/scan-hash.mjs';");
  assert.equal(read('rust-game/data/effects/a.json'), '{}');
  assert.equal(read('rust-game/data/nn-card-slots.json'), '["A"]');
  assert.equal(read('web/public/cards/A.jpg'), 'face');
  assert.equal(existsSync(path.join(site, art)), false);
  assert.equal(JSON.parse(read('source-provenance.json')).originalCommit, revision);
  assert.equal(existsSync(path.join(site, 'test/removed.mjs')), false);
  assert.equal(existsSync(path.join(site, 'resource/private.pdf')), false);
});

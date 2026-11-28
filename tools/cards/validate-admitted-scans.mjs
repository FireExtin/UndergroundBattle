// Validate original scans, served bytes, and the independently controlled client admission.
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repository = fileURLToPath(new URL('../../', import.meta.url));
const hash = bytes => createHash('sha256').update(bytes).digest('hex');

export function validateAdmittedScans(root = repository, readFile = readFileSync) {
  const read = relative => readFile(path.join(root, relative));
  const pool = JSON.parse(read('rust-game/data/cards.json'));
  const specs = JSON.parse(read('docs/factions/card-specifications.json')).cards;
  const manifest = JSON.parse(read('web/public/card-scans.json'));
  const clientText = read('web/src/game/cardScans.ts').toString();
  const client = JSON.parse(clientText.match(/const scans: Record<string, string> = (\{[\s\S]*?\});/)[1]);
  const originals = new Map();
  function original(id) {
    if (!originals.has(id)) {
      const pin = specs[id]?.sourceVerification;
      if (!/^[A-Z0-9]+$/.test(id) || !pin?.imagePath ||
          !['resource/', 'docs/factions/recovered-originals/'].some(prefix => pin.imagePath.startsWith(prefix))) {
        throw Error(id + ': unexpected original path');
      }
      if (hash(read(pin.imagePath)) !== pin.imageSha256) throw Error(id + ': original scan mismatch');
      originals.set(id, pin);
    }
    return originals.get(id);
  }
  for (const filename of readdirSync(path.join(root, 'web/public/cards'))) {
    const pin = original(path.parse(filename).name);
    if (hash(read('web/public/cards/' + filename)) !== pin.imageSha256) throw Error(filename + ': published bytes differ');
  }
  for (const [id, scan] of Object.entries(manifest)) {
    const pin = original(id);
    if (scan.source !== pin.imagePath || scan.sha256 !== pin.imageSha256
        || scan.url !== '/cards/' + id + path.extname(pin.imagePath)
        || hash(read('web/public' + scan.url)) !== pin.imageSha256) throw Error(id + ': manifest differs from original');
  }
  for (const [id, url] of Object.entries(client)) {
    if (manifest[id]?.url !== url) throw Error(id + ': incorrect client URL');
  }
  for (const card of pool.cards) {
    const pin = original(card.id);
    const privateSubtitle = card.supported === false && pin.status === 'blocked'
      && pin.blockingFields?.length === 1 && pin.blockingFields[0] === 'subtitle';
    if (pin.status !== 'completeGameplayFieldsForPinnedImage' && !privateSubtitle) throw Error(card.id + ': incomplete pinned original');
    if (card.supported !== false && !client[card.id]) throw Error(card.id + ': supported card is missing its face');
    const declared = [card.source?.image, card.source?.imagePath, card.source?.file?.match(/\.(?:jpg|jpeg|png)$/i) && card.source.file];
    if (declared.some(value => value && value !== pin.imagePath)) throw Error(card.id + ': pool original path differs');
    const hashes = [card.sourceImageSha256, card.source?.sha256, card.source?.imageSha256];
    if (hashes.some(value => value && value !== pin.imageSha256)) throw Error(card.id + ': pool source hash differs');
  }
  const checkedIds = pool.cards.map(c => c.id);
  return { checkedCards: checkedIds.length, checkedIds, manifestEntries: Object.keys(manifest).length };
}

if (path.resolve(process.argv[1] || '') === fileURLToPath(import.meta.url)) {
  console.log(JSON.stringify(validateAdmittedScans()));
}

import { readFileSync } from 'node:fs';
const self = import.meta.url;
const { cards } = JSON.parse(readFileSync(new URL('../../docs/factions/card-specifications.json', self), 'utf8'));
export const originalScanHash = id => cards[id].sourceVerification.imageSha256;
const scans = JSON.parse(readFileSync(new URL('../../web/public/card-scans.json', self), 'utf8'));
export const publishedScanHash = id => scans[id].sha256;

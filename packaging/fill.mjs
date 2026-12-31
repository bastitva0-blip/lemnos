// Fills the winget and Homebrew templates for a published release.
// Usage: node packaging/fill.mjs 1.0.0 <path to .msi> <path to .dmg>
// Writes the filled copies to packaging/out/; the templates stay unchanged.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [version, msi, dmg] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+$/.test(version ?? '') || !msi || !dmg) {
  console.error('usage: node packaging/fill.mjs <version> <msi> <dmg>');
  process.exit(1);
}
const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex').toUpperCase();
const values = { VERSION: version, MSI_SHA256: sha(msi), DMG_SHA256: sha(dmg).toLowerCase() };
const fill = (text) => text.replace(/\{\{(\w+)\}\}/g, (_, k) => values[k]);

const here = new URL('.', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');
const out = join(here, 'out', version);
for (const dir of ['winget', 'homebrew']) {
  mkdirSync(join(out, dir), { recursive: true });
  for (const f of readdirSync(join(here, dir))) {
    writeFileSync(join(out, dir, f), fill(readFileSync(join(here, dir, f), 'utf8')));
  }
}
console.log(`written to ${out}`);

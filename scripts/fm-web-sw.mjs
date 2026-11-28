// Writes dist-fm/sw.js from fm/crates/fm-app/web-sw/sw.js: the list of the files of the build, and a hash over their names and bytes as the name
// of its cache (a new build never reads the old one's files). Called by scripts/fm-web-build.sh last.   node scripts/fm-web-sw.mjs <dist> <template>
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const [dir, template] = process.argv.slice(2);
const files = [];
(function walk(d) {
  for (const name of readdirSync(d).sort()) {
    const path = join(d, name);
    if (statSync(path).isDirectory()) walk(path);
    else if (name !== 'sw.js') files.push(relative(dir, path).split('\\').join('/'));
  }
})(dir);
const hash = createHash('sha256');
for (const f of files) hash.update(f).update(readFileSync(join(dir, f)));
const build = hash.digest('hex').slice(0, 12);
writeFileSync(join(dir, 'sw.js'), readFileSync(template, 'utf8').replace('__BUILD__', build).replace('__FILES__', JSON.stringify(files)));
console.log(`sw.js: build ${build}, ${files.length} files`);

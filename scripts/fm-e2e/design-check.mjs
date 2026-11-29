// The design manifest (docs/design/MANIFEST.md, §8), checked in a browser on the try-out Aktion: every page, sheet and window on a phone
// of 360 and 390 px and a desktop of 1280 px, light and dark. Fails on what the manifest forbids and names where.
//   node scripts/fm-e2e/design-check.mjs              (needs dist-fm: scripts/fm-web-build.sh --release)
//   SHOTS=/some/dir node scripts/fm-e2e/design-check.mjs   also keeps a screenshot of every view
//   ONLY=360 node scripts/fm-e2e/design-check.mjs          one width, light only
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const DIST = fileURLToPath(new URL('../../dist-fm/', import.meta.url));
const SHOTS = process.env.SHOTS;
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png' };
const server = createServer(async (req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  const file = join(DIST, path.endsWith('/') ? `${path}index.html` : path);
  let body;
  try { body = await readFile(file); } catch { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(body);
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}/`;
const browser = await chromium.launch();
const found = [];
let views = 0;

// The rules, run in the page on what is visible now. Answers one line per breach.
function audit() {
  const out = [];
  const seen = (el) => { if (el.closest('.dialog:not(.open), [inert], .sheet:not(.open)')) return false; if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false; const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.05 && r.bottom > 0 && r.top < innerHeight; };
  const name = (el) => `${el.tagName.toLowerCase()}${el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).slice(0, 3).join('.') : ''}${el.getAttribute('aria-label') ? `[${el.getAttribute('aria-label')}]` : ''}`;
  const controls = 'button, [role="radio"], [role="tab"], [role="switch"], a[href], input:not([type="hidden"]), select, label.accent-swatch';
  // §1.3: nothing runs out of the screen sideways
  if (document.scrollingElement.scrollWidth > innerWidth + 1) out.push(`page wider than the screen (${document.scrollingElement.scrollWidth} > ${innerWidth})`);
  for (const el of document.querySelectorAll('.sheet.open, .sheet.open .sheet-body, .page, .page .studio-body, .dialog.open, .panel')) {
    if (seen(el) && el.scrollWidth > el.clientWidth + 1) out.push(`${name(el)} wider than itself (${el.scrollWidth} > ${el.clientWidth})`);
  }
  // §1.1, §1.2: a row of controls never wraps
  for (const el of document.querySelectorAll('body *')) {
    if (!seen(el)) continue;
    const s = getComputedStyle(el);
    if (s.display.includes('flex') && s.flexWrap === 'wrap' && el.querySelector(controls)) {
      const kids = [...el.children].filter(seen);
      const tops = new Set(kids.map((k) => Math.round(k.getBoundingClientRect().top)));
      out.push(`${name(el)} may wrap its controls (flex-wrap: wrap${tops.size > 1 ? `, wraps now into ${tops.size} rows` : ''})`);
    }
  }
  for (const el of document.querySelectorAll('[data-row]')) {
    if (!seen(el)) continue;
    const tops = new Set([...el.children].filter(seen).map((k) => Math.round(k.getBoundingClientRect().top)));
    if (tops.size > 1) out.push(`${name(el)} is one row but breaks into ${tops.size}`);
  }
  // §2.5: chips only up to four in a group
  for (const el of document.querySelectorAll('.chips')) {
    if (!seen(el)) continue;
    const n = [...el.querySelectorAll(':scope > .chip, :scope > * > .chip')].filter(seen).length;
    if (n > 4 && !el.matches('[data-strip]')) out.push(`${name(el)} has ${n} chips (a list from five on)`);
  }
  // §2.1: the rows of one list are equally high, kind by kind
  for (const list of document.querySelectorAll('ul.list')) {
    if (!seen(list)) continue;
    const by = new Map();
    for (const li of list.querySelectorAll(':scope > li, :scope > li > .list-item')) {
      const row = li.matches('.list-item') ? li : li.querySelector(':scope > .list-item') ?? li;
      if (!seen(row) || row !== li && li.matches('li') && li.querySelector(':scope > .list-item')) { if (row === li) continue; }
      const kind = `${row.classList.contains('two') ? 'two' : 'one'}`;
      const h = Math.round(row.getBoundingClientRect().height);
      by.set(kind, [...(by.get(kind) ?? []), h]);
    }
    for (const [kind, hs] of by) if (Math.max(...hs) - Math.min(...hs) > 2) out.push(`${name(list)}: rows of the same kind (${kind}) are ${Math.min(...hs)} to ${Math.max(...hs)} px high`);
  }
  // §5.3, §5.4: readable, and big enough for a thumb
  for (const el of document.querySelectorAll(controls)) {
    if (!seen(el) || el.closest('.maplibregl-ctrl, .diag-log, [aria-hidden="true"]') || el.matches('input[type="color"]')) continue;
    // a field is tapped on its whole box (the search bar), not on its line of text
    const r = (el.matches('input, select') ? el.closest('.searchbar, .field, .select-field, label') ?? el : el).getBoundingClientRect();
    if (Math.min(r.width, r.height) < 39.5) out.push(`${name(el)} is ${Math.round(r.width)}×${Math.round(r.height)} px (too small to tap)`);
  }
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const small = new Set();
  const mono = new Set();
  while (walker.nextNode()) {
    const t = walker.currentNode;
    const el = t.parentElement;
    if (!t.textContent.trim() || !el || !seen(el) || el.closest('.maplibregl-ctrl, .crash-card')) continue;
    const s = getComputedStyle(el);
    if (parseFloat(s.fontSize) < 12) small.add(`${name(el)} (${s.fontSize})`);
    if (/mono|courier|consolas/i.test(s.fontFamily) && !el.closest('.code-text, code, pre')) mono.add(name(el));
  }
  for (const x of small) out.push(`text smaller than 12 px: ${x}`);
  for (const x of mono) out.push(`fixed-width font for UI text: ${x}`);
  // §4.2: no sentences right under a heading
  // (a question before what cannot be taken back is allowed: dialogs are left out)
  for (const h of document.querySelectorAll('.sheet.open h3, .page h3, .sheet.open h2 + p, .page h2 + p')) {
    const next = h.matches('p') ? h : h.nextElementSibling;
    if (next && next.matches('p') && seen(next) && /[a-zäöü]{3,}\. [A-ZÄÖÜ]|[a-zäöü]{3,}\.$/.test(next.textContent.trim())) out.push(`a sentence under a heading: "${next.textContent.trim().slice(0, 60)}"`);
  }
  return out;
}

async function open(width, height, persona, dark) {
  const touch = width < 600;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: dark ? 'dark' : 'light' });
  const page = await context.newPage();
  await page.goto(base + '?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText(persona, { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  return { context, page };
}

/** One view: reached and checked, or named as not reached (the check goes on with the next). */
async function step(page, where, go) {
  try {
    await go();
    await check(page, where);
  } catch (e) {
    found.push(`${where}: not reached (${String(e.message).split('\n')[0].slice(0, 120)})`);
    await page.keyboard.press('Escape').catch(() => {});
  }
}

async function check(page, where) {
  await page.waitForTimeout(450);
  views++;
  const breaches = await page.evaluate(audit);
  for (const b of breaches) found.push(`${where}: ${b}`);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/design-${where.replace(/[^a-z0-9]+/gi, '-')}.png` });
}

const press = (page, name) => page.getByRole('button', { name, exact: true }).first().click();
async function startfeld(page) { await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click(); await page.locator('.startfeld').waitFor(); }
async function place(page, label) { await startfeld(page); await page.locator('.start-place', { hasText: label }).click(); }
async function close(page) { await page.keyboard.press('Escape'); await page.waitForTimeout(250); await page.keyboard.press('Escape'); await page.waitForTimeout(250); }

// ONLY=360 checks one width, light only (for Gegenproben)
const SIZES = process.env.ONLY ? [[Number(process.env.ONLY), 800]] : [[360, 780], [390, 844], [1280, 800]];
for (const [width, height] of SIZES) {
  for (const dark of process.env.ONLY ? [false] : [false, true]) {
    const tag = `${width}${dark ? '-dark' : ''}`;
    const phone = width < 600;
    const { context, page } = await open(width, height, 'Leitung der Aktion', dark);
    await step(page, `${tag} map`, async () => {});
    if (phone) {
      await step(page, `${tag} startfeld`, () => startfeld(page));
      await close(page);
      for (const label of ['Gebiete', 'Läufe', 'Team']) {
        await step(page, `${tag} page ${label}`, () => place(page, label));
        if (label === 'Team') {
          await step(page, `${tag} invite`, () => page.locator('.page-head').getByRole('button', { name: 'Einladen' }).click());
          await step(page, `${tag} invite lead`, () => page.getByRole('radio', { name: /^Gruppenleitung/ }).click());
          await step(page, `${tag} invite made`, () => page.getByRole('button', { name: 'Code erstellen' }).click());
          await close(page);
        }
        await page.getByRole('button', { name: 'Zur Karte' }).click({ timeout: 2000 }).catch(() => {});
        await page.waitForTimeout(300);
      }
      await step(page, `${tag} lauf`, async () => {
        await startfeld(page);
        await page.locator('.startfeld ul[aria-label="Gerade unterwegs"] .list-item').first().click();
      });
      await close(page);
    } else {
      for (const label of ['Gebiete', 'Läufe', 'Team']) await step(page, `${tag} panel ${label}`, () => page.locator('.rail-nav').getByRole('button', { name: label }).click());
      await step(page, `${tag} invite`, () => page.locator('.section-head').getByRole('button', { name: 'Einladen' }).click());
      await close(page);
    }
    await step(page, `${tag} settings`, () => page.getByRole('button', { name: phone ? 'Konto und Einstellungen' : 'Einstellungen' }).first().click());
    await step(page, `${tag} diag Status`, () => page.locator('.sheet.open').getByRole('button', { name: /^Diagnose/ }).first().click());
    for (const tab of ['Engine', 'Sync', 'Netz', 'Karte', 'Markieren', 'Log']) await step(page, `${tag} diag ${tab}`, () => page.locator('.diag-tabs').getByRole('tab', { name: tab }).click());
    await close(page);
    await context.close();
    // marking, as a member: the card of the marker, the bench and its rows
    const m = await open(width, height, 'Mitglied', dark);
    await step(m.page, `${tag} marker`, () => press(m.page, 'Markieren'));
    await step(m.page, `${tag} bench`, async () => {
      await m.page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
      await m.page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).click();
      await m.page.waitForSelector('.bench-paint');
    });
    await step(m.page, `${tag} bench status`, () => m.page.locator('.bench-paint').click());
    await m.page.keyboard.press('Escape');
    await step(m.page, `${tag} bench tools`, () => m.page.locator('.bench-tool').click());
    await m.context.close();
  }
}

await browser.close();
server.close();
const unique = [...new Set(found)];
if (unique.length) {
  console.log(`design check: ${unique.length} breaches of the manifest in ${views} views`);
  for (const f of unique) console.log(`  ${f}`);
  process.exit(1);
}
console.log(`design check: ${views} views, no breach of the manifest`);

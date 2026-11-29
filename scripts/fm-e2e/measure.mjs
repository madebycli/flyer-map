// What a mid-range phone feels, measured in Chromium with the CPU slowed four times (as Lighthouse's "mid-tier mobile"), on the try-out
// Aktion: from a finger on a house to its colour on the screen, and how long the main thread is blocked while a new Gebiet's houses are
// derived. Not a real phone: a stand-in that runs everywhere. Needs dist-fm (scripts/fm-web-build.sh).
//   node scripts/fm-e2e/measure.mjs        prints the numbers and fails past the limits below
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');
const DIST = fileURLToPath(new URL('../../dist-fm/', import.meta.url));
const SLOW = Number(process.env.SLOW ?? 4);
/** Limits at four times slower: a tap shows within six frames at 60 Hz; making a Gebiet never freezes the map for longer than 150 ms at a
 * time (measured 60 to 106 ms; it was 439 ms before reading and cutting the pieces moved to the background thread). */
const TAP_MS = 100, BLOCK_MS = 150;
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

async function open(persona) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  // every task of the main thread longer than 50 ms, from the start
  await page.addInitScript(() => {
    window.__long = [];
    new PerformanceObserver((l) => { for (const e of l.getEntries()) window.__long.push({ at: e.startTime, ms: e.duration }); }).observe({ type: 'longtask', buffered: true });
  });
  await page.goto(base + '?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText(persona, { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  const cdp = await context.newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: SLOW });
  return { context, page, errors };
}

const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];

// 1. a finger on a house to its colour: from the pointer going down to the first frame that shows the new status
{
  const { context, page, errors } = await open('Mitglied');
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForSelector('.bench');
  // close up where the open houses are (the try-out Aktion marks at random from the clock, so the middle of the Gebiet may be done)
  await page.waitForFunction(() => window.__fmMap.querySourceFeatures('fm-houses').length + window.__fmMap.querySourceFeatures('fm-dots').length > 0, null, { timeout: 15000 });
  await page.evaluate(() => {
    const m = window.__fmMap; const open = [];
    for (const source of ['fm-houses', 'fm-dots']) for (const f of m.querySourceFeatures(source)) {
      if (m.getFeatureState({ source, id: f.properties.key }).s) continue;
      const g = f.geometry; open.push(g.type === 'Point' ? g.coordinates : [(g.coordinates[0][0][0] + g.coordinates[0][2][0]) / 2, (g.coordinates[0][0][1] + g.coordinates[0][2][1]) / 2]);
    }
    open.sort((a, b) => a[0] - b[0]); const lng = open[Math.floor(open.length / 2)]?.[0];
    open.sort((a, b) => a[1] - b[1]); const lat = open[Math.floor(open.length / 2)]?.[1];
    m.jumpTo({ zoom: 16.7, center: lng === undefined ? m.getCenter() : [lng, lat] });
  });
  await page.waitForTimeout(1500);
  const houses = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const out = [];
    for (const f of m.querySourceFeatures('fm-houses')) {
      if (m.getFeatureState({ source: 'fm-houses', id: f.properties.key }).s) continue;
      const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
      if (p.x > 40 && p.x < c.width - 40 && p.y > 140 && p.y < c.height - 140 && !out.some((o) => o.key === f.properties.key)) out.push({ key: f.properties.key, x: c.x + p.x, y: c.y + p.y });
    }
    return out.slice(0, 12);
  });
  assert.ok(houses.length >= 8, `enough open houses on screen (${houses.length})`);
  const taps = [];
  for (const h of houses) {
    await page.evaluate((key) => {
      window.__tap = null;
      const canvas = window.__fmMap.getCanvasContainer();
      canvas.addEventListener('pointerdown', () => {
        const t0 = performance.now();
        const look = () => {
          if (window.__fmMap.getFeatureState({ source: 'fm-houses', id: key }).s) requestAnimationFrame(() => { window.__tap = performance.now() - t0; });
          else requestAnimationFrame(look);
        };
        requestAnimationFrame(look);
      }, { once: true, capture: true });
    }, h.key);
    await page.mouse.click(h.x, h.y);
    await page.waitForFunction(() => window.__tap !== null, null, { timeout: 10000 });
    taps.push(await page.evaluate(() => window.__tap));
    await page.waitForTimeout(300);
  }
  const m = median(taps), worst = Math.max(...taps);
  console.log(`tap to colour at ${SLOW}x slower: median ${m.toFixed(0)} ms, worst ${worst.toFixed(0)} ms (${taps.length} taps)`);
  assert.ok(m <= TAP_MS, `tap to colour median ${m.toFixed(0)} ms exceeds ${TAP_MS} ms`);
  assert.equal(errors.length, 0, errors.join(' | '));
  await context.close();
}

// 2. a new Gebiet: its houses are derived on the background thread; the main thread stays free meanwhile
{
  const { context, page, errors } = await open('Leitung der Aktion');
  // a new Gebiet from the map: the last line of the marker's card
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: 'Neues Gebiet zeichnen' }).click();
  await page.waitForSelector('.bench');
  const free = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const boxes = m.querySourceFeatures('fm-areas').map((f) => {
      const xs = f.geometry.coordinates[0].map((p) => m.project(p));
      return [Math.min(...xs.map((p) => p.x)), Math.min(...xs.map((p) => p.y)), Math.max(...xs.map((p) => p.x)), Math.max(...xs.map((p) => p.y))];
    });
    const side = 50;
    for (let y = c.height * 0.25; y < c.height * 0.7; y += 10) for (let x = 20; x < c.width - side - 20; x += 10) {
      if (boxes.every(([a, b, cc, d]) => x + side < a - 8 || x > cc + 8 || y + side < b - 8 || y > d + 8)) return [c.x + x, c.y + y, side];
    }
    return null;
  });
  const [fx, fy, side] = free;
  for (const [dx, dy] of [[0, 0], [side, 0], [side, side], [0, side]]) await page.mouse.click(fx + dx, fy + dy);
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.getByLabel('Name des Gebiets').fill('Messviertel');
  const prof = await context.newCDPSession(page);
  if (process.env.PROFILE) { await prof.send('Profiler.enable'); await prof.send('Profiler.start'); }
  const t0 = await page.evaluate(() => performance.now());
  await page.getByRole('button', { name: 'Speichern' }).click();
  // said quietly: a note, or a word over the bench once the new Gebiet is worked in (Plan 064 U9)
  const said = (await (await page.waitForFunction(() => { const t = document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? ''; return /Gebiet angelegt( ·|,)/.test(t) ? t : null; }, null, { timeout: 60000 })).jsonValue()).trim();
  const t1 = await page.evaluate(() => performance.now());
  if (process.env.PROFILE) {
    const { profile } = await prof.send('Profiler.stop');
    const self = new Map(); const dt = profile.timeDeltas; const byId = new Map(profile.nodes.map((n) => [n.id, n]));
    profile.samples.forEach((id, i) => { const n = byId.get(id); const k = n.callFrame.functionName || n.callFrame.url.split('/').pop() || '(?)'; self.set(k, (self.get(k) ?? 0) + (dt[i] ?? 0) / 1000); });
    console.log([...self].sort((a, b) => b[1] - a[1]).slice(0, 25).map(([k, v]) => `${v.toFixed(0).padStart(6)} ms  ${k.slice(0, 110)}`).join('\n'));
  }
  const long = await page.evaluate(([a, b]) => window.__long.filter((e) => e.at >= a && e.at <= b).map((e) => e.ms), [t0, t1]);
  const worst = long.length ? Math.max(...long) : 0;
  console.log(`new Gebiet at ${SLOW}x slower: ${said} after ${(t1 - t0).toFixed(0)} ms; longest block of the main thread ${worst.toFixed(0)} ms (${long.length} over 50 ms)`);
  assert.ok(/· [1-9]/.test(said), 'the houses were found');
  assert.ok(worst <= BLOCK_MS, `the main thread was blocked for ${worst.toFixed(0)} ms`);
  assert.equal(errors.length, 0, errors.join(' | '));
  await context.close();
}

await browser.close();
server.close();

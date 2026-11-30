// The bench (the bar while working on the map) in a browser, on the try-out Aktion: how much of the screen it takes, and that every way of
// using it does what it says. Needs dist-fm (scripts/fm-web-build.sh) and serves it itself.
//   node scripts/fm-e2e/bench-flow.mjs            phone 360 and 390, tablet 820, desktop 1280; light and dark
//   SHOTS=/some/dir node scripts/fm-e2e/bench-flow.mjs   also keeps screenshots
//   KEEP_GOING=1 node scripts/fm-e2e/bench-flow.mjs      names every check that fails instead of stopping at the first (for Gegenproben
//                                                       with several independent faults built in at once); exits 1 if any failed
import assert from 'node:assert/strict';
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

let checks = 0;
const failed = [];
const ok = (c, what) => {
  checks++;
  if (!process.env.KEEP_GOING) return assert.ok(c, what);
  if (!c) { failed.push(what); console.log(`NOT OK: ${what}`); }
};
const browser = await chromium.launch();

async function open(width, height, persona, dark = false, { noVibrate = false, slowGround = 0 } = {}) {
  const touch = width < 600;
  const context = await browser.newContext({ viewport: { width, height }, hasTouch: touch, isMobile: touch, colorScheme: dark ? 'dark' : 'light' });
  // a browser without vibration (Safari on an iPhone)
  if (noVibrate) await context.addInitScript(() => { delete Navigator.prototype.vibrate; });
  // a slow background thread: every answer of the worker that opens Gebiete comes `slowGround` ms late (a slow phone, a big Gebiet)
  if (slowGround) {
    await context.addInitScript((ms) => {
      const desc = Object.getOwnPropertyDescriptor(Worker.prototype, 'onmessage');
      const W = window.Worker;
      window.Worker = function (url, opts) {
        const w = new W(url, opts);
        if (String(url).includes('derive')) {
          Object.defineProperty(w, 'onmessage', { get: () => desc.get.call(w), set: (fn) => desc.set.call(w, (e) => setTimeout(() => fn(e), ms)) });
        }
        return w;
      };
    }, slowGround);
  }
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => { if (m.text().includes('panicked')) errors.push(m.text()); });
  await page.goto(base + '?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText(persona, { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  return { context, page, errors };
}

/** Into the Nordstadt (the Gebiet in the middle of the made-up place), from its sheet. */
async function work(page) {
  // the middle of the Nordstadt as the map draws it
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen|Häuser ansehen/ }).first().click();
  await page.waitForSelector('.bench');
  // the houses come from the worker that opens the Gebiet in the background: wait for them, not for a time
  // (as areas below zoom 16, as dots above it)
  await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(800);
}

/** A spot of the map on the screen that is in no Gebiet and under no control (for a tap on "nothing"). */
async function emptySpot(page) {
  return page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const boxes = m.querySourceFeatures('fm-areas').map((f) => {
      const xs = f.geometry.coordinates[0].map((p) => m.project(p));
      return [Math.min(...xs.map((p) => p.x)), Math.min(...xs.map((p) => p.y)), Math.max(...xs.map((p) => p.x)), Math.max(...xs.map((p) => p.y))];
    });
    for (let y = c.height * 0.3; y < c.height * 0.75; y += 10) for (let x = 30; x < c.width - 100; x += 10) {
      if (boxes.every(([a, b, cc, d]) => x < a - 20 || x > cc + 20 || y < b - 20 || y > d + 20)) return [c.x + x, c.y + y];
    }
    return null;
  });
}

/** A new Gebiet from the map: the last line of the marker's card (Plan 064 N5: there is no second button for it). */
async function drawNew(page) {
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: 'Neues Gebiet zeichnen' }).click();
  await page.waitForSelector('.bench');
}

const rect = (page, sel) => page.evaluate((s) => { const r = document.querySelector(s)?.getBoundingClientRect(); return r && { x: r.x, y: r.y, w: r.width, h: r.height, b: r.bottom }; }, sel);
const paint = (page) => page.locator('.bench-paint').getAttribute('aria-label');
const tool = (page) => page.locator('.bench-tool').getAttribute('aria-label');
const unfolded = (page) => page.evaluate(() => document.querySelector('.bench')?.classList.contains('unfolded'));
const shot = async (page, name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

// 1. a member on phones: the room the bench takes, and every way of using it
for (const [w, h] of [[360, 740], [390, 844]]) {
  const { context, page, errors } = await open(w, h, 'Mitglied');
  if (w === 360) {
    // the start panel offers what the rights allow (the server decides; this is the hint): a member does not invite
    await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
    await page.locator('.startfeld').waitFor();
    const places = await page.locator('.start-place').allTextContents();
    ok(places.join('|') === 'Gebiete|Läufe|Team', `member: the start panel offers no inviting (${places.join('|')})`);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
  }
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5, `${w}: the bench is one row (${bench.h} px)`);
  ok(h - bench.y <= 72, `${w}: it takes at most 72 px of the height (${Math.round(h - bench.y)})`);
  ok(bench.w <= w - 24, `${w}: it fits the width with room at the sides (${Math.round(bench.w)} of ${w})`);
  ok(!(await page.locator('.live').isVisible()), `${w}: no live strip while working`);
  // the owner, 2026-11-29: the search stays while marking (a street may need finding)
  ok(await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).isVisible(), `${w}: the search stays while working`);
  ok(w - (bench.x + bench.w) <= 32, `${w}: the bench sits at the right, under the thumb (${Math.round(w - bench.x - bench.w)} px from the edge)`);
  ok(await page.getByRole('button', { name: 'Norden oben' }).count() === 0, `${w}: no compass while the map points north`);
  ok((await page.locator('.snackbar.open').count()) === 0, `${w}: nothing explains itself on arrival`);
  await shot(page, `bench-${w}-folded`);

  // a tap unfolds the statuses in the same row; a second tap takes one and folds back
  await page.locator('.bench-paint').click();
  await page.waitForTimeout(500);
  ok(await unfolded(page), `${w}: the status unfolds`);
  const row = await rect(page, '.bench');
  ok(row.h <= 56.5 && row.w <= w - 16, `${w}: unfolded it is still one row inside the screen (${Math.round(row.w)} px)`);
  // B5: a lit or pressed status is not cut off: every button sits with room inside the clip of its row
  const room = await page.evaluate(() => {
    const clip = document.querySelector('.fold.open .fold-in').getBoundingClientRect();
    const gaps = [...document.querySelectorAll('.fold.open .fold-in [role="radio"]')].map((b) => b.getBoundingClientRect())
      .flatMap((r) => [r.top - clip.top, clip.bottom - r.bottom, r.left - clip.left, clip.right - r.right]);
    return Math.min(...gaps);
  });
  ok(room >= 3, `${w}: a pressed status is not cut off at the edge of its row (${room.toFixed(1)} px room)`);
  await shot(page, `bench-${w}-status`);
  await page.getByRole('radio', { name: 'Später' }).click();
  await page.waitForTimeout(500);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Später', `${w}: a tap takes "Später" and folds`);

  // press, slide, let go: one gesture takes a status
  const trigger = await rect(page, '.bench-paint');
  await page.mouse.move(trigger.x + trigger.w / 2, trigger.y + trigger.h / 2);
  await page.mouse.down();
  await page.waitForTimeout(450);
  const target = await rect(page, '[data-pick="p3"]');
  await page.mouse.move(target.x + target.w / 2, target.y + target.h / 2, { steps: 6 });
  ok(await page.locator('[data-pick="p3"].hover').count() === 1, `${w}: the choice under the finger lifts`);
  await page.mouse.up();
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Geht nicht', `${w}: slide and let go takes "Geht nicht"`);

  // let go away from every choice: nothing changes
  const t2 = await rect(page, '.bench-paint');
  await page.mouse.move(t2.x + t2.w / 2, t2.y + t2.h / 2);
  await page.mouse.down();
  await page.mouse.move(t2.x + t2.w / 2, t2.y - 150, { steps: 5 });
  await page.mouse.up();
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)) && (await paint(page)) === 'Status: Geht nicht', `${w}: letting go elsewhere takes nothing`);

  // the tools the same way; a tap on the map folds the row and marks nothing
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(500);
  await shot(page, `bench-${w}-tools`);
  // the status of every house and street the map holds here, read from the map's state (not from what happens to be drawn this frame)
  const ids = await page.evaluate(() => ['fm-houses', 'fm-streets'].flatMap((source) => [...new Set(window.__fmMap.querySourceFeatures(source).map((f) => f.id))].map((id) => [source, id])));
  const states = (list) => page.evaluate((list) => JSON.stringify(list.map(([source, id]) => [id, window.__fmMap.getFeatureState({ source, id }).s ?? null])), list);
  const before = await states(ids);
  const map = await rect(page, '.map');
  await page.mouse.click(map.x + map.w * 0.4, map.y + map.h * 0.45);
  await page.waitForTimeout(400);
  ok(!(await unfolded(page)), `${w}: a tap on the map folds the row`);
  const after = await states(ids);
  ok(ids.length > 20 && before === after, `${w}: and marks nothing (${ids.length} looked at)`);

  // Lasso: a loop around houses sets them all, the bench steps away while the finger draws, and the count rises over it
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  await page.getByRole('radio', { name: 'Lasso' }).click();
  await page.waitForTimeout(400);
  ok((await tool(page)) === 'Werkzeug: Lasso', `${w}: Lasso in the hand`);
  const houses = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    return m.queryRenderedFeatures({ layers: m.getStyle().layers.filter((l) => l.source === 'fm-houses' || l.source === 'fm-dots').map((l) => l.id) })
      .map((f) => m.project(f.geometry.type === 'Point' ? f.geometry.coordinates : f.geometry.coordinates[0][0])).map((p) => [p.x + c.x, p.y + c.y]);
  });
  ok(houses.length > 4, `${w}: houses on screen (${houses.length})`);
  const [cx, cy] = houses[Math.floor(houses.length / 2)];
  const loop = Array.from({ length: 24 }, (_, i) => [cx + 70 * Math.cos((i / 23) * 2 * Math.PI), cy + 70 * Math.sin((i / 23) * 2 * Math.PI)]);
  await page.mouse.move(loop[0][0], loop[0][1]);
  await page.mouse.down();
  for (const [x, y] of loop.slice(1, 12)) await page.mouse.move(x, y);
  await page.waitForTimeout(250);
  ok(await page.locator('.bench.away').count() === 1, `${w}: the bench steps away while a finger draws`);
  // the loop is filled, as in v5, on a canvas of its own over the map (a map fill tears a loop that crosses itself, Plan 064 B2): inside
  // the loop the canvas is tinted, the map's ink layer holds nothing
  const ink = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); if (!el) return null;
    const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (px, py) => el.getContext('2d').getImageData(Math.round((px - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    return { inside: a(x, y), outside: a(x + 150, y + 150), layer: window.__fmMap.getSource('fm-ink').serialize().data.features.length };
  }, [cx, cy + 35]);
  ok(ink && ink.inside > 20 && ink.inside < 120 && ink.outside === 0 && ink.layer === 0, `${w}: the lasso is a see-through filled shape on its own canvas (${JSON.stringify(ink)})`);
  for (const [x, y] of loop.slice(12)) await page.mouse.move(x, y);
  await page.mouse.up();
  await page.waitForTimeout(150);
  const flash = await page.locator('.bench-flash').textContent().catch(() => null);
  ok(flash && Number(flash.trim()) > 1, `${w}: the count rises over the bench (${flash?.trim()})`);
  await shot(page, `bench-${w}-flash`);
  await page.waitForTimeout(600);
  ok(await page.locator('.bench.away').count() === 0, `${w}: and comes back`);
  ok(await page.getByRole('button', { name: 'Zurück' }).isEnabled(), `${w}: a step back is offered`);
  await page.getByRole('button', { name: 'Zurück' }).click();
  await page.waitForTimeout(300);
  ok((await page.locator('.bench-flash').textContent()).includes('Zurück'), `${w}: the step back is said over the bench`);

  // done: the bench goes, the bar of the map comes back
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.bench').count() === 0 && await page.locator('.workbar.idle').count() === 1, `${w}: done leaves the Gebiet`);
  ok(errors.length === 0, `${w}: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 2. keys on a desktop: 1 2 3 and T W S L A, Escape folds
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied', true);
  // the list beside the map says how many houses each Gebiet has (counted when its map was pinned, nothing to put together for it)
  ok(await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent().then((t) => /[1-9]\d* Häuser/.test(t)), 'desktop: the list shows the houses of a Gebiet');
  await work(page);
  // and it follows the marks as they come (B15: a row keyed by the Gebiet's name alone kept its old numbers): a loop of the lasso
  const was = await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent();
  await page.keyboard.press('l');
  const spots = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    return m.queryRenderedFeatures({ layers: m.getStyle().layers.filter((l) => l.source === 'fm-houses' || l.source === 'fm-dots').map((l) => l.id) })
      .map((f) => m.project(f.geometry.type === 'Point' ? f.geometry.coordinates : f.geometry.coordinates[0][0])).map((p) => [p.x + c.x, p.y + c.y]);
  });
  const [lx, ly] = spots[Math.floor(spots.length / 2)];
  const ring = Array.from({ length: 24 }, (_, i) => [lx + 90 * Math.cos((i / 23) * 2 * Math.PI), ly + 90 * Math.sin((i / 23) * 2 * Math.PI)]);
  await page.mouse.move(ring[0][0], ring[0][1]);
  await page.mouse.down();
  for (const [x, y] of ring.slice(1)) await page.mouse.move(x, y);
  await page.mouse.up();
  const followed = await page.waitForFunction((w) => [...document.querySelectorAll('.panel .list-item')].some((r) => r.textContent.includes('Nordstadt') && r.textContent !== w), was, { timeout: 8000 }).then(() => true, () => false);
  ok(followed, `desktop: the list follows the marks (${was.trim()} -> ${(await page.locator('.panel .list-item', { hasText: 'Nordstadt' }).first().textContent()).trim()})`);
  await page.keyboard.press('2');
  ok((await paint(page)) === 'Status: Später', 'desktop: 2 is "Später"');
  await page.keyboard.press('w');
  ok((await tool(page)) === 'Werkzeug: Wischen', 'desktop: W is Wischen');
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  await shot(page, 'bench-1280-dark-tools');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(!(await unfolded(page)), 'desktop: Escape folds');
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5, 'desktop: the same one row');
  await shot(page, 'bench-1280-dark');
  ok(errors.length === 0, `desktop: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 2b. a tablet is used like a phone (owner, 2026-11-29): no rail, no tab bar, no menu button: the search bar is the way; the bench at the
//     right edge
{
  const { context, page, errors } = await open(820, 1180, 'Gruppenleitung');
  ok(await page.locator('.rail-nav, .bar-nav, .gmenu').count() === 0, 'tablet: no rail, no tab bar, no menu button');
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  ok(await page.locator('.startfeld').isVisible(), 'tablet: the search bar unfolds into the start panel');
  await page.keyboard.press('Escape');
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5 && 820 - (bench.x + bench.w) <= 32, 'tablet: one row, at the right edge, under the thumb');
  ok(await page.locator('.workbar.idle').count() === 0, 'tablet: while working only the bench at the bottom');
  await shot(page, 'bench-820');
  ok(errors.length === 0, `tablet: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 10. the way around on a phone (Plan 064 N1-N4): no bar and no button at the bottom for it. The search bar unfolds into the start panel
//     (the places, who is out, the Gebiete); a place opens as a page whose head is the bar, and its field filters the list; who is out is
//     a dot in the bar, so the map buttons sit right under it; nothing floats over a page
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  ok(await page.locator('.bar-nav, .gmenu').count() === 0 && await page.getByRole('button', { name: 'Menü' }).count() === 0, 'way: no tab bar, no menu button');
  // who is out: a beating dot with the number in the bar, no row under it
  const dot = page.locator('.top .searchbar .live-pill');
  ok(await dot.isVisible() && /^\d+ unterwegs$/.test(await dot.getAttribute('aria-label')), `way: who is out is a dot in the bar (${await dot.getAttribute('aria-label')})`);
  ok(await page.locator('.live').count() === 0, 'way: no live strip under the bar');
  const bar = await rect(page, '.top .searchbar');
  const rail = await rect(page, '.rail');
  ok(rail.y - bar.b <= 24, `way: the map buttons right under the search (${Math.round(rail.y - bar.b)} px)`);
  // the dot opens the start panel at the Läufe under way
  await dot.click();
  await page.locator('.startfeld').waitFor();
  ok(await page.locator('.startfeld ul[aria-label="Gerade unterwegs"] .list-item').count() >= 1, 'way: the dot opens the panel at the Läufe under way');
  // a tap on the map (below the panel) folds it, and nothing else happens
  await page.mouse.click(150, 780);
  await page.waitForTimeout(400);
  ok(await page.locator('.startfeld').count() === 0 && !(await page.locator('.sheet.open').count()), 'way: a tap on the map only folds the panel');
  // the empty bar: the places, right under it
  await search.click();
  await page.locator('.startfeld').waitFor();
  await page.waitForTimeout(500);
  const places = await page.locator('.start-place').allTextContents();
  ok(places.join('|') === 'Gebiete|Läufe|Team|Einladen', `way: the places (${places.join('|')})`);
  const panel = await rect(page, '.startfeld');
  ok(panel.y - bar.b <= 12 && panel.x >= 0 && panel.x + panel.w <= 390, `way: the panel unfolds right under the bar (${Math.round(panel.y - bar.b)} px), on the screen`);
  await shot(page, 'way-start');
  // typing makes it the search; Escape folds it
  await page.keyboard.type('hilfe');
  await page.waitForTimeout(300);
  ok(await page.locator('.startfeld').count() === 0 && (await page.locator('.search-results .list-item').allTextContents()).some((t) => t.includes('Hilfe')), 'way: typing turns the panel into the search');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await page.locator('.search-results').count() === 0, 'way: Escape folds it');
  // a place opens as a page; its head is the bar where the bar was: back, and a field that filters the list
  await search.click();
  await page.getByRole('button', { name: 'Gebiete', exact: true }).click();
  await page.waitForSelector('.page');
  ok(await page.locator('.page .page-title').textContent() === 'Gebiete' && await page.locator('.startfeld').count() === 0, 'way: Gebiete opens as a page, the panel folds');
  const head = await rect(page, '.page .page-bar');
  ok(Math.abs(head.y - bar.y) <= 1 && Math.abs(head.w - bar.w) <= 1, 'way: the head of the page stands where the bar stood');
  await page.waitForTimeout(600);
  const filter = page.getByRole('searchbox', { name: 'Gebiete durchsuchen' });
  const all = await page.locator('.page .list-item .list-headline').allTextContents();
  await filter.fill('nord');
  await page.waitForTimeout(300);
  const some = await page.locator('.page .list-item .list-headline').allTextContents();
  ok(some.length > 0 && some.length < all.length && !some.includes('Südviertel'), `way: the field filters the list (${some.join(', ')} of ${all.length})`);
  await filter.fill('xyzzy');
  await page.waitForTimeout(300);
  ok(await page.locator('.page .list-item').count() === 0 && await page.locator('.page .search-none').isVisible(), 'way: nothing fits, and it says so');
  await filter.fill('');
  await page.waitForTimeout(300);
  await shot(page, 'way-page');
  // a new Gruppe shows at once, also before it has a Gebiet (Plan 064 B8)
  await page.getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.getByLabel('Name').fill('Westend');
  await page.getByRole('button', { name: 'Anlegen' }).click();
  await page.waitForTimeout(500);
  const heads = await page.locator('.page .studio-group .list-heading').allTextContents();
  ok(heads.some((h) => h.includes('Gruppe Westend')), `way: a new Gruppe shows at once, before it has a Gebiet (${heads.join(', ')})`);
  // the first Escape empties the field, the next one goes back to the map
  await filter.fill('nord');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  ok(await filter.inputValue() === '' && await page.locator('.page').count() === 1, 'way: Escape empties the field first');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'way: then back to the map');
  // Team holds people and inviting; its field finds a person
  await search.click();
  await page.getByRole('button', { name: 'Team', exact: true }).click();
  await page.waitForSelector('.page');
  ok(await page.locator('.page .page-title').textContent() === 'Team', 'way: Team opens as a page');
  await page.waitForTimeout(300);
  await page.getByRole('searchbox', { name: 'Team durchsuchen' }).fill('anna');
  await page.waitForTimeout(300);
  const people = await page.locator('.page .list-item .list-headline').allTextContents();
  ok(people.length === 1 && people[0].startsWith('Anna'), `way: the field finds a person (${people.join(', ')})`);
  await page.getByRole('searchbox', { name: 'Team durchsuchen' }).fill('');
  await page.waitForTimeout(300);
  // nothing floats over a page: scrolled to the end, a finger anywhere on the last entry meets the entry, also at its end and its lower
  // edge (where the button at the bottom of the map stands; this page has more entries than fit, and the map shows that button here)
  ok(await page.locator('.marker-btn').count() === 1, 'way: the map has its button at the bottom while the page is open');
  await page.evaluate(() => { const b = document.querySelector('.page .studio-body'); b.scrollTop = b.scrollHeight; });
  await page.waitForTimeout(200);
  ok(await page.evaluate(() => {
    const r = [...document.querySelectorAll('.page .list-item')].pop().getBoundingClientRect();
    const xs = [r.x + r.width / 2, r.right - 24], ys = [r.y + 8, r.y + r.height / 2, r.bottom - 8];
    return r.bottom > innerHeight - 100 && xs.every((x) => ys.every((y) => document.elementFromPoint(x, y)?.closest('.page .list-item') != null));
  }), 'way: nothing covers the last entry of a page');
  await page.getByRole('button', { name: 'Zur Karte' }).click();
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'way: back to the map');
  // the map buttons: zoom on a phone too
  ok(await page.getByRole('button', { name: 'Näher' }).isVisible() && await page.getByRole('button', { name: 'Weiter weg' }).isVisible(), 'map buttons: zoom on a phone');
  // a message stands above the button at the bottom, not on it
  const meets = (a, b) => a && b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
  await page.evaluate(() => { const s = document.querySelector('.snackbar'); s.classList.add('open'); s.querySelector('.grow').textContent = 'Eine Meldung'; });
  await page.waitForTimeout(500);
  const snack = await rect(page, '.snackbar');
  ok(!meets(snack, await rect(page, '.marker-btn')), `way: a message does not cover the button at the bottom (${Math.round(snack.b)} px)`);
  await page.evaluate(() => document.querySelector('.snackbar').classList.remove('open'));
  // and so does a note (what went well, Plan 064 U9): small, light, above the button
  await page.evaluate(() => { const n = document.querySelector('.note'); n.classList.add('open'); n.textContent = 'Einladung erstellt'; });
  await page.waitForTimeout(500);
  const note = await rect(page, '.note');
  ok(note.w < 300 && !meets(note, await rect(page, '.marker-btn')), `way: a note is small and does not cover the button at the bottom (${Math.round(note.w)} px wide, ${Math.round(note.b)} px)`);
  // a long one is as wide as the screen allows, and still stands above the button
  await page.evaluate(() => { document.querySelector('.note').textContent = 'Passkey angelegt. Ab jetzt geht die Anmeldung ohne Passwort.'; });
  await page.waitForTimeout(300);
  const long = await rect(page, '.note');
  ok(!meets(long, await rect(page, '.marker-btn')), `way: a long note does not cover the button either (${Math.round(long.w)} px wide, ${Math.round(long.b)} px)`);
  await page.evaluate(() => document.querySelector('.note').classList.remove('open'));
  ok(errors.length === 0, `way: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 11. the marker (Plan 064 N5): one button at the bottom. It asks which Gebiet and how (with the Lauf under way, a new Lauf, without one),
//     then the bench takes its place, and "Fertig" brings it back. Being out with a Lauf is what the others see ("gerade online" in it).
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const marker = page.getByRole('button', { name: 'Markieren' });
  const search = page.getByRole('searchbox', { name: 'Suchen oder Befehl' });
  // how many are out with the Lauf of the Nordstadt, as its sheet says (the others' devices hear the same)
  const online = async () => {
    await search.fill('Nordstadt');
    await page.locator('.search-results').getByRole('button', { name: /^Nordstadt/ }).first().click();
    await page.locator('.sheet.open .gebiet-sheet').waitFor();
    const n = Number((await page.locator('.sheet.open').textContent()).match(/(\d+) gerade online/)?.[1]);
    await page.keyboard.press('Escape');
    await page.waitForTimeout(300);
    return n;
  };
  const becomes = async (want) => { let n; for (let i = 0; i < 12; i++) { n = await online(); if (n === want) break; await page.waitForTimeout(500); } return n; };
  const before = await online();
  ok(await marker.isVisible() && await page.getByRole('button', { name: 'Gebiet zeichnen' }).count() === 0, 'marker: one button at the bottom, no pen');
  const btn = await rect(page, '.marker-btn');
  ok(390 - (btn.x + btn.w) <= 24 && 844 - btn.b <= 24 && btn.w >= 56, `marker: at the bottom right, under the thumb (${Math.round(btn.w)} px wide, ${Math.round(390 - btn.x - btn.w)} px from the right, ${Math.round(844 - btn.b)} px from the bottom)`);
  await marker.click();
  await page.waitForTimeout(500);
  const rows = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(rows[0] === 'Nordstadt' && rows.includes('Am Hang') && !rows.includes('Südviertel') && !rows.includes('Neues Gebiet zeichnen'), `marker: the member's Gebiete, the one with a Lauf first (${rows.join(', ')})`);
  const card = await rect(page, '.marker-card');
  ok(card.b <= btn.y - 4 && card.x >= 0 && card.y > (await rect(page, '.top .searchbar')).b, 'marker: the card stands above the button, on the screen, under the search');
  await shot(page, 'marker-card');
  // a tap on the map closes it and does nothing else; so does Escape
  await page.mouse.click(100, 300);
  await page.waitForTimeout(400);
  ok(!(await page.locator('.marker.open').count()) && !(await page.locator('.sheet.open').count()), 'marker: a tap on the map only closes the card');
  await marker.click();
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(!(await page.locator('.marker.open').count()), 'marker: Escape closes the card');
  // the Nordstadt has a Lauf under way: with it, or without
  await marker.click();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
  await page.waitForTimeout(300);
  const how = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(how.join('|') === 'Mitmachen|Ohne Lauf', `marker: with the Lauf under way or without (${how.join('|')})`);
  await shot(page, 'marker-how');
  await page.locator('.marker-card').getByRole('button', { name: /^Mitmachen/ }).click();
  await page.waitForSelector('.bench');
  ok(await page.locator('.marker-btn').count() === 0 && await page.locator('.bench').isVisible(), 'marker: the bench takes the place of the button');
  const now = await becomes(before + 1);
  ok(now === before + 1, `marker: out with the Lauf, one more is online in it (${before} -> ${now})`);
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.bench').count() === 0 && await marker.isVisible(), 'marker: "Fertig" brings the button back');
  const after = await becomes(before);
  ok(after === before, `marker: done, no longer out with the Lauf (${after})`);
  ok(errors.length === 0, `marker: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// 11b. the Leitung: a new Gebiet is the last line of the card; a Gebiet without a Lauf offers to start one, and starting it goes marking
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.waitForTimeout(400);
  const rows = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(rows[rows.length - 1] === 'Neues Gebiet zeichnen', `marker: who may draw finds a new Gebiet as the last line (${rows.join(', ')})`);
  await page.locator('.marker-card').getByRole('button', { name: /^Am Hang/ }).click();
  await page.waitForTimeout(300);
  const how = await page.locator('.marker-card .list-item .list-headline').allTextContents();
  ok(how.join('|') === 'Lauf starten|Ohne Lauf', `marker: no Lauf under way: start one, or without (${how.join('|')})`);
  await page.locator('.marker-card').getByRole('button', { name: /^Lauf starten/ }).click();
  await page.locator('.sheet.open').getByRole('button', { name: 'Lauf starten' }).click();
  const working = await page.waitForSelector('.bench', { timeout: 5000 }).then(() => true, () => false);
  ok(working && !(await page.locator('.sheet.open').count()), 'marker: the Lauf is started and the bench is there');
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.startfeld').waitFor();
  // (the device judges the start once it holds the Gebiet's sheet, which comes with opening it a moment later)
  await page.waitForFunction(() => [...document.querySelectorAll('.startfeld ul[aria-label="Gerade unterwegs"] .list-headline')].some((h) => h.textContent === 'Am Hang'), null, { timeout: 5000 }).catch(() => {});
  const out = await page.locator('.startfeld ul[aria-label="Gerade unterwegs"] .list-headline').allTextContents();
  ok(out.includes('Am Hang'), `marker: the new Lauf is under way (${out.join(', ')})`);
  ok(errors.length === 0, `marker: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 12. the map's buttons and the map on request (Plan 064 N6, N7): closer, farther, all Gebiete, where I am; the compass only while the
//     map is turned.
//     A tap on an empty spot puts everything floating away and the next one brings it back; a finger dragging the map lets the buttons step
//     back until it lets go.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const names = await page.locator('.rail button').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  ok(names.join('|') === 'Näher|Weiter weg|Alle Gebiete zeigen|Mein Standort', `buttons: closer, farther, all Gebiete, where I am (${names.join('|')})`);
  // all Gebiete: the map goes far enough out to hold every one of them (owner, 2026-11-29: the focus over all is wanted on the map)
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 18 }));
  await page.waitForTimeout(300);
  await page.getByRole('button', { name: 'Alle Gebiete zeigen' }).click();
  await page.waitForTimeout(900);
  const all = await page.evaluate(() => {
    const m = window.__fmMap; const b = m.getBounds();
    return m.querySourceFeatures('fm-areas').every((f) => f.geometry.coordinates[0].every(([x, y]) => b.contains([x, y])));
  });
  ok(all, 'buttons: "Alle Gebiete zeigen" brings every Gebiet into view');
  await page.evaluate(() => window.__fmMap.setBearing(40));
  await page.waitForTimeout(500);
  const compass = page.getByRole('button', { name: 'Norden oben' });
  ok(await compass.isVisible(), 'buttons: the compass comes when the map is turned');
  await compass.click();
  await page.waitForTimeout(1000);
  ok(await compass.count() === 0 && Math.abs(await page.evaluate(() => window.__fmMap.getBearing())) < 0.5, 'buttons: north again, and the compass goes');
  const shown = async () => Promise.all(['.top .searchbar', '.rail', '.marker-btn'].map((sel) => page.locator(sel).isVisible()));
  const spot = await emptySpot(page);
  ok(spot, 'bare: an empty spot on the screen');
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => !v) && await page.locator('.sheet.open').count() === 0, `bare: a tap on an empty spot gives the screen to the map, and opens nothing (${await shown()})`);
  await shot(page, 'bare');
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => v), `bare: the next tap brings it all back (${await shown()})`);
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(500);
  ok((await shown()).every((v) => v), 'bare: so does Escape');
  // put away, a tap on a Gebiet opens it, and everything is back
  await page.mouse.click(spot[0], spot[1]);
  await page.waitForTimeout(500);
  const [nx, ny] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(nx, ny);
  await page.waitForSelector('.sheet.open');
  ok(await page.locator('.top .searchbar').isVisible(), 'bare: a tap on a Gebiet opens it and brings the rest back');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  // a drag: the buttons step back while the finger moves, and come back when it lets go
  const opacity = () => page.evaluate(() => ['.rail', '.workbar.idle'].map((sel) => Number(getComputedStyle(document.querySelector(sel)).opacity)));
  await page.mouse.move(spot[0], spot[1]);
  await page.mouse.down();
  await page.mouse.move(spot[0] + 60, spot[1] + 40, { steps: 8 });
  await page.waitForTimeout(400);
  const during = await opacity();
  await page.mouse.up();
  await page.waitForTimeout(500);
  const after = await opacity();
  ok(during.every((o) => o < 0.2), `drag: the buttons step back while the map moves (${during})`);
  ok(after.every((o) => o > 0.9), `drag: and come back when the finger lets go (${after})`);
  ok(errors.length === 0, `map: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 13. fingers on a phone (found on the owner's phone, 2026-11-29): touch events, not a mouse. The browser ends the pointer of a touch after
//     its first move, so the tools must follow the touch itself. As in v5: a finger that rests a moment is taken by the tool (a ring shows
//     it) and draws, the map stays; Lasso and Wischen set houses, Wischen is a wide see-through stroke (Plan 064 B4); a finger that moves
//     at once moves the map, and so do two fingers.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(800);
  const cdp = await context.newCDPSession(page);
  const touch = (type, pts) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const centre = () => page.evaluate(() => window.__fmMap.getCenter().toArray().join());
  const choose = async (name) => { await page.locator('.bench-tool').tap(); await page.waitForTimeout(300); await page.getByRole('radio', { name }).tap(); await page.waitForTimeout(400); };
  const said = () => page.evaluate(() => Number(document.querySelector('.bench-flash')?.textContent.replace(/\D/g, '') || 0));
  // the middle of the open houses on screen
  const [cx, cy] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const xs = [];
    for (const s of ['fm-dots', 'fm-houses']) for (const f of m.querySourceFeatures(s)) {
      if (m.getFeatureState({ source: s, id: f.properties.key }).s) continue;
      const g = f.geometry; const p = m.project(g.type === 'Point' ? g.coordinates : g.coordinates[0][0]);
      if (p.x > 60 && p.x < c.width - 60 && p.y > 200 && p.y < c.height - 220) xs.push([c.x + p.x, c.y + p.y]);
    }
    xs.sort((a, b) => a[0] - b[0]); return xs[Math.floor(xs.length / 2)] ?? [195, 420];
  });
  // Lasso by finger
  await choose('Lasso');
  const was = await centre();
  const loop = Array.from({ length: 30 }, (_, i) => [cx + 80 * Math.cos((i / 29) * 2 * Math.PI), cy + 80 * Math.sin((i / 29) * 2 * Math.PI)]);
  await touch('touchStart', [loop[0]]);
  await page.waitForTimeout(260);
  ok(await page.locator('.map .fm-arm.on').count() === 1, 'finger: resting a moment, it is taken by the tool (the ring)');
  for (const p of loop.slice(1)) await touch('touchMove', [p]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const lassoed = await said();
  ok(lassoed >= 2 && await centre() === was, `finger: a loop of the lasso sets the houses in it, the map stays (${lassoed})`);
  // Wischen by finger: a wide see-through stroke while drawing, then the houses along it
  await choose('Wischen');
  const line = Array.from({ length: 20 }, (_, i) => [60 + i * 14, cy + 40]);
  await touch('touchStart', [line[0]]);
  await page.waitForTimeout(260);
  for (const p of line.slice(1, 15)) await touch('touchMove', [p]);
  await page.waitForTimeout(150);
  const stroke = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); if (!el) return null;
    const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (px, py) => el.getContext('2d').getImageData(Math.round((px - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    return { on: a(x, y), beside: a(x, y + 16), away: a(x, y + 40), opacity: getComputedStyle(el).opacity };
  }, [line[8][0], line[8][1]]);
  ok(stroke && stroke.on > 0 && stroke.beside > 0 && stroke.away === 0 && Number(stroke.opacity) < 0.6, `finger: Wischen is a wide see-through stroke (${JSON.stringify(stroke)})`);
  for (const p of line.slice(15)) await touch('touchMove', [p]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  ok(await page.locator('.bench-flash').count() === 1 && await centre() === was, 'finger: Wischen sets the houses along it, the map stays');
  // a finger that moves at once moves the map, and sets nothing
  const flashes = await page.locator('.bench-flash').getAttribute('data-seq');
  await touch('touchStart', [[200, 380]]);
  for (let i = 1; i <= 10; i++) await touch('touchMove', [[200 + i * 8, 380 + i * 6]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const moved = await centre();
  ok(moved !== was && await page.locator('.bench-flash').getAttribute('data-seq') === flashes, 'finger: moving at once, it moves the map and sets nothing');
  // a second finger while a stroke is drawn: the stroke is let go (nothing set) and the two fingers move the map
  await choose('Wischen');
  const flashSeq = () => page.evaluate(() => document.querySelector('.bench-flash')?.dataset.seq ?? null);
  const seq2 = await flashSeq();
  const before2 = await centre();
  await touch('touchStart', [[120, cy + 60]]);
  await page.waitForTimeout(260);
  for (let i = 1; i <= 4; i++) await touch('touchMove', [[120 + i * 12, cy + 60]]);
  await touch('touchStart', [[168, cy + 60], [260, cy + 60]]);
  for (let i = 1; i <= 8; i++) await touch('touchMove', [[168 + i * 10, cy + 60 + i * 8], [260 + i * 10, cy + 60 + i * 8]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const seq3 = await flashSeq();
  const after2 = await centre();
  ok(after2 !== before2 && seq3 === seq2, `finger: a second finger lets the stroke go and the two move the map (${before2 === after2 ? 'map stayed' : 'moved'}, ${seq2} -> ${seq3})`);
  // and one finger moves the map again afterwards (the tool gave the map back, it does not keep it)
  await touch('touchStart', [[200, 420]]);
  for (let i = 1; i <= 10; i++) await touch('touchMove', [[200 - i * 8, 420 - i * 6]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  const after3 = await centre();
  ok(after3 !== after2, 'finger: after that one finger moves the map again');
  // two fingers from the start move the map too
  await touch('touchStart', [[150, 400], [250, 400]]);
  for (let i = 1; i <= 8; i++) await touch('touchMove', [[150 + i * 10, 400 + i * 8], [250 + i * 10, 400 + i * 8]]);
  await touch('touchEnd', []);
  await page.waitForTimeout(400);
  ok(await centre() !== after3, 'finger: two fingers move the map while a stroke tool is in the hand');
  ok(errors.length === 0, `finger: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 14. Strecke (as in v5, Plan 064 P10): street pieces tapped one after another, the way between them along the streets shown with its houses
//     before anything is set; a line over the bench says how many houses and metres; "Setzen" sets it all in one step (taken back
//     as one); the same piece again takes it back, Escape lets the Strecke go.
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied');
  await work(page);
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: window.__fmMap.getZoom() + 0.6 }));
  await page.waitForTimeout(700);
  await page.keyboard.press('s');
  ok((await tool(page)) === 'Werkzeug: Strecke', 'strecke: S takes it');
  const line = () => page.locator('.walk-pill .walk-count').textContent();
  ok(/Straße oder Häuser antippen/.test(await line()), `strecke: the line says what to do (${await line()})`);
  // the middle of every street piece on screen, and how many keys the map shows as part of the Strecke
  const pieces = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const seen = new Map();
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      if (seen.has(f.id) || f.geometry.type !== 'LineString') continue;
      const xs = f.geometry.coordinates.map((p) => m.project(p)); let len = 0;
      for (let i = 1; i < xs.length; i++) len += Math.hypot(xs[i].x - xs[i - 1].x, xs[i].y - xs[i - 1].y);
      let half = len / 2, at = xs[0];
      for (let i = 1; i < xs.length; i++) {
        const d = Math.hypot(xs[i].x - xs[i - 1].x, xs[i].y - xs[i - 1].y);
        if (half <= d) { const t = d ? half / d : 0; at = { x: xs[i - 1].x + t * (xs[i].x - xs[i - 1].x), y: xs[i - 1].y + t * (xs[i].y - xs[i - 1].y) }; break; }
        half -= d;
      }
      if (at.x > 500 && at.x < c.width - 60 && at.y > 120 && at.y < c.height - 160 && len > 20) seen.set(f.id, [c.x + at.x, c.y + at.y]);
    }
    return [...seen.entries()];
  });
  const hinted = () => page.evaluate(() => {
    const m = window.__fmMap; const n = { streets: 0, houses: 0 };
    for (const [s, k] of [['fm-streets', 'streets'], ['fm-houses', 'houses'], ['fm-dots', 'houses']]) {
      for (const id of new Set(m.querySourceFeatures(s).map((f) => f.id))) if (m.getFeatureState({ source: s, id }).hint) n[k]++;
    }
    return n;
  });
  ok(pieces.length > 4, `strecke: street pieces on screen (${pieces.length})`);
  const [, a] = pieces[Math.floor(pieces.length / 2)];
  const b = pieces.map(([, p]) => p).find((p) => Math.hypot(p[0] - a[0], p[1] - a[1]) > 180 && Math.hypot(p[0] - a[0], p[1] - a[1]) < 320);
  await page.mouse.click(a[0], a[1]);
  await page.waitForTimeout(300);
  const one = await hinted();
  ok(/Endpunkt antippen/.test(await line()) && one.streets === 1, `strecke: one piece is shown and asks for the other end (${await line()}, ${JSON.stringify(one)})`);
  ok(await page.locator('.walk-set').isDisabled(), 'strecke: one piece alone is not set yet');
  // the same piece again takes it back
  await page.mouse.click(a[0], a[1]);
  await page.waitForTimeout(300);
  ok((await hinted()).streets === 0 && await page.locator('.walk-set').count() === 0, 'strecke: the same piece again takes it back');
  // the keys the map shows as the Strecke, and their status (the try-out has others marking too: only these are looked at)
  const wayKeys = () => page.evaluate(() => {
    const m = window.__fmMap; const out = [];
    for (const s of ['fm-streets', 'fm-houses']) for (const id of new Set(m.querySourceFeatures(s).map((f) => f.id))) if (m.getFeatureState({ source: s, id }).hint) out.push([s, id]);
    return out;
  });
  const states = (list) => page.evaluate((list) => list.map(([source, id]) => window.__fmMap.getFeatureState({ source, id }).s ?? 0), list);
  await page.mouse.click(a[0], a[1]);
  await page.mouse.click(b[0], b[1]);
  await page.waitForTimeout(400);
  const way = await hinted();
  const said = await line();
  const m = /(\d+) Häuser · (\d+) m/.exec(said);
  ok(m && way.streets >= 3 && Number(m[1]) === way.houses && Number(m[2]) >= way.streets * 5, `strecke: the way runs along the streets between the two, with a line (${said}, ${JSON.stringify(way)})`);
  const keys = await wayKeys();
  const before = await states(keys);
  await page.waitForTimeout(300);
  ok(JSON.stringify(await states(keys)) === JSON.stringify(before) && before.some((s) => s === 0), 'strecke: nothing of it is set before "Setzen"');
  await page.getByRole('button', { name: 'Setzen' }).click();
  await page.waitForTimeout(500);
  const set = await states(keys);
  ok(keys.length >= way.streets + Number(m?.[1] ?? 0) && set.every((s) => s === set[0] && s !== 0) && (await hinted()).streets === 0, `strecke: "Setzen" sets the way and its houses (${keys.length} keys: ${[...new Set(set)].join()})`);
  ok(/antippen/.test(await line()), 'strecke: and starts a new one');
  await page.keyboard.press('Control+z');
  await page.waitForTimeout(500);
  ok(JSON.stringify(await states(keys)) === JSON.stringify(before), 'strecke: one step back takes all of it back');
  // Escape lets a Strecke go
  await page.mouse.click(a[0], a[1]);
  await page.mouse.click(b[0], b[1]);
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok((await hinted()).streets === 0 && JSON.stringify(await states(keys)) === JSON.stringify(before), 'strecke: Escape lets it go, nothing set');
  // a tap on a street right beside a house takes the street, not the house (Strecke cares for streets, v5)
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 16.15 }));
  await page.waitForTimeout(700);
  const beside = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); let best = null;
    const centres = m.queryRenderedFeatures({ layers: ['houses-fill'] }).map((f) => { const r = f.geometry.coordinates[0].map((p) => m.project(p)); return { x: r.reduce((a, p) => a + p.x, 0) / r.length, y: r.reduce((a, p) => a + p.y, 0) / r.length }; });
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      const xs = f.geometry.coordinates.map((p) => m.project(p));
      for (const h of centres) for (let i = 1; i < xs.length; i++) {
        const [a, b] = [xs[i - 1], xs[i]]; const dx = b.x - a.x, dy = b.y - a.y; const l2 = dx * dx + dy * dy || 1;
        const t = Math.max(0.2, Math.min(0.8, ((h.x - a.x) * dx + (h.y - a.y) * dy) / l2)); const q = { x: a.x + t * dx, y: a.y + t * dy };
        const d = Math.hypot(h.x - q.x, h.y - q.y);
        if (d > 6 && d < 21 && q.x > 500 && q.x < c.width - 60 && q.y > 120 && q.y < c.height - 160 && (!best || d < best.d)) best = { d, x: c.x + q.x, y: c.y + q.y };
      }
    }
    return best;
  });
  ok(beside, `strecke: a street right beside a house on screen (${beside && Math.round(beside.d)} px)`);
  if (beside) {
    await page.mouse.click(beside.x, beside.y);
    await page.waitForTimeout(300);
    ok(/Endpunkt antippen/.test(await line()) && (await hinted()).streets === 1, `strecke: a tap on the street beside a house takes the street (${await line()})`);
    await page.keyboard.press('Escape');
  }
  await shot(page, 'strecke-1280');
  ok(errors.length === 0, `strecke: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 15. the choices of the tools (Plan 064 P10, as in v5): over the unfolded tools; a tap on a street takes the whole street between two
//     crossings with its houses ("+ Häuser"), or only the street; "Nur mit Häusern" leaves streets without houses out and does not draw
//     them; the width of Wischen; Wischen shows what it takes while the finger is on the map, and the stroke fades after; kept on reload.
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied');
  await work(page);
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.7 }));
  await page.waitForTimeout(700);
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(400);
  const opts = page.locator('.tool-options');
  ok(await opts.isVisible(), 'options: over the unfolded tools');
  const pressed = (name) => page.locator('.tool-opt', { hasText: name }).getAttribute('aria-pressed');
  const brush = () => page.locator('.tool-opt', { hasText: 'Strich' }).textContent();
  ok(await pressed('+ Häuser') === 'true' && await pressed('Nur mit Häusern') === 'false' && /Mittel/.test(await brush()), 'options: as in v5 at first (+ Häuser, all streets, Mittel)');
  await page.getByRole('radio', { name: 'Tippen' }).click();
  await page.waitForTimeout(300);
  ok(!(await opts.isVisible()), 'options: fold with the tools');
  // the streets on screen, by their street between crossings (the part of the key before "~")
  const pieces = () => page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect(); const out = [];
    const all = new Set(m.querySourceFeatures('fm-streets').map((f) => f.id));
    for (const f of m.queryRenderedFeatures({ layers: ['streets-line'] })) {
      const xs = f.geometry.coordinates.map((p) => m.project(p)); const a = xs[0], b = xs[xs.length - 1];
      const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      const group = String(f.id).split('~')[0];
      const mates = [...all].filter((id) => String(id).split('~')[0] === group);
      if (mid.x > 500 && mid.x < c.width - 60 && mid.y > 120 && mid.y < c.height - 160 && mates.length >= 3) out.push({ id: f.id, group, mates, x: c.x + mid.x, y: c.y + mid.y, s: mates.map((id) => m.getFeatureState({ source: 'fm-streets', id }).s ?? 0) });
    }
    return out;
  });
  const flashSeq = () => page.evaluate(() => document.querySelector('.bench-flash')?.dataset.seq ?? null);
  const stateOf = (ids) => page.evaluate((ids) => ids.map((id) => window.__fmMap.getFeatureState({ source: 'fm-streets', id }).s ?? 0), ids);
  const fresh = (await pieces()).filter((p) => p.s.every((x) => x === 0));
  ok(fresh.length >= 2, `options: open streets of several pieces on screen (${fresh.length})`);
  // what a tap set, exactly: taken back with one step back (the others of the try-out mark houses now and then; those stay)
  const houseStates = () => page.evaluate(() => { const m = window.__fmMap; return Object.fromEntries([...new Set(m.querySourceFeatures('fm-houses').map((f) => f.id))].map((id) => [id, m.getFeatureState({ source: 'fm-houses', id }).s ?? 0])); });
  const tapAndTakeBack = async (st) => {
    await page.mouse.click(st.x, st.y);
    await page.waitForTimeout(400);
    const [pieces, set] = [await stateOf(st.mates), await houseStates()];
    await page.keyboard.press('Control+z');
    await page.waitForTimeout(400);
    const back = await houseStates();
    return { pieces, houses: Object.keys(set).filter((id) => set[id] === 1 && back[id] === 0).length };
  };
  const groups = [...new Map(fresh.map((p) => [p.group, p])).values()];
  let took = null;
  for (const g of groups.slice(0, 6)) { const t = await tapAndTakeBack(g); if (!took || t.houses > took.houses) took = { ...t, n: g.mates.length }; if (t.houses >= 1) break; }
  ok(took && took.pieces.every((x) => x === 1) && took.houses >= 1, `options: a tap takes the whole street (${took?.n} pieces: ${took?.pieces.join('')}) with its houses (${took?.houses})`);
  // without the houses: only the street
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  await page.locator('.tool-opt', { hasText: '+ Häuser' }).click();
  ok(await pressed('+ Häuser') === 'false', 'options: "+ Häuser" off');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  let none = { houses: 0, pieces: [] };
  for (const g of groups.slice(0, 6)) { const t = await tapAndTakeBack(g); none = { houses: none.houses + t.houses, pieces: [...none.pieces, ...t.pieces] }; }
  ok(none.pieces.every((x) => x === 1) && none.houses === 0, `options: without "+ Häuser" only the streets (${none.pieces.length} pieces, ${none.houses} houses)`);
  // only streets with houses: the try-out has none without, so here only that it is kept and nothing goes missing (that streets without
  // houses are left out and not drawn is checked in Rust: tools::streets)
  const drawn = () => page.evaluate(() => new Set(window.__fmMap.querySourceFeatures('fm-streets').map((f) => f.id)).size);
  const all = await drawn();
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  await page.locator('.tool-opt', { hasText: 'Nur mit Häusern' }).click();
  await page.waitForTimeout(600);
  ok(await pressed('Nur mit Häusern') === 'true' && await drawn() === all && all > 0, `options: "Nur mit Häusern" on, every street of the try-out has houses (${all})`);
  await page.locator('.tool-opt', { hasText: 'Nur mit Häusern' }).click();
  await page.waitForTimeout(300);
  // the width of Wischen: Breit reaches farther than Mittel; the houses it takes light up while the finger is down; the stroke fades after
  await page.locator('.tool-opt', { hasText: 'Strich' }).click();
  ok(/Breit/.test(await brush()), `options: Strich takes the next width (${await brush()})`);
  await page.getByRole('radio', { name: 'Wischen' }).click();
  await page.waitForTimeout(300);
  const y0 = 300;
  const line = Array.from({ length: 16 }, (_, i) => [560 + i * 14, y0]);
  await page.mouse.move(line[0][0], line[0][1]);
  await page.mouse.down();
  for (const [x, y] of line.slice(1)) await page.mouse.move(x, y);
  await page.waitForTimeout(200);
  const live = await page.evaluate(([x, y]) => {
    const el = document.querySelector('.map canvas.fm-ink'); const r = el.getBoundingClientRect(); const k = el.width / r.width;
    const a = (py) => el.getContext('2d').getImageData(Math.round((x - r.x) * k), Math.round((py - r.y) * k), 1, 1).data[3];
    const m = window.__fmMap; let lit = 0;
    for (const s of ['fm-houses', 'fm-streets']) for (const id of new Set(m.querySourceFeatures(s).map((f) => f.id))) if (m.getFeatureState({ source: s, id }).hint) lit++;
    return { far: a(y + 30), away: a(y + 44), lit };
  }, [line[8][0], y0]);
  ok(live.far > 0 && live.away === 0, `options: Breit reaches farther (${JSON.stringify(live)})`);
  ok(live.lit > 0, `options: what the stroke takes lights up while the finger is down (${live.lit})`);
  await page.mouse.up();
  await page.waitForTimeout(150);
  const fading = await page.evaluate(() => document.querySelector('.map canvas.fm-ink')?.classList.contains('fading'));
  await page.waitForTimeout(900);
  const gone = await page.evaluate(() => { const el = document.querySelector('.map canvas.fm-ink'); const d = el.getContext('2d').getImageData(0, 0, el.width, el.height).data; for (let i = 3; i < d.length; i += 4) if (d[i]) return false; return true; });
  ok(fading && gone, `options: the stroke fades after lifting (${fading}, then ${gone ? 'gone' : 'still there'})`);
  // kept on the device
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(900);
  await work(page);
  await page.locator('.bench-tool').click();
  await page.waitForTimeout(300);
  ok(/Breit/.test(await brush()) && await pressed('+ Häuser') === 'false', 'options: kept on reload');
  ok(errors.length === 0, `options: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 16. the page of a Lauf (Plan 064 P6, U12): a Lauf under way opens its page, not the map: where, since when, how many houses and people,
//     who set how many. The Leitung counts people, chooses who may join, hands on a link to join, and ends it.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.evaluate(() => { delete Navigator.prototype.share; });
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.startfeld').waitFor();
  await page.locator('.startfeld ul[aria-label="Gerade unterwegs"] .list-item').first().click();
  await page.locator('.lauf-sheet').waitFor();
  const title = await page.locator('.sheet.open .sheet-title, .sheet.open h2').first().textContent();
  ok(/^Lauf in /.test(title.trim()), `lauf: a Lauf under way opens its page (${title.trim()})`);
  const stats = await page.locator('.lauf-sheet .stat').allTextContents();
  ok(stats.length === 3 && /Häuser/.test(stats[0]) && /Personen/.test(stats[1]), `lauf: its numbers (${stats.join(' | ')})`);
  // who set how many: from the marks of the Gebiet, which the page fetches (the Leitung does not work there)
  const houses = Number(stats[0].replace(/\D/g, ''));
  const listed = await page.waitForFunction(() => document.querySelectorAll('.lauf-sheet ul[aria-label="Wer hat wie viel"] .list-item').length > 0, null, { timeout: 5000 }).then(() => true, () => false);
  const rows = await page.locator('.lauf-sheet ul[aria-label="Wer hat wie viel"] .list-item').allTextContents();
  ok(houses === 0 || (listed && rows.every((r) => /\d+ (Haus|Häuser)$/.test(r.trim()))), `lauf: who set how many (${houses} houses: ${rows.join(' | ')})`);
  const people = Number(stats[1].replace(/\D/g, ''));
  await page.getByRole('button', { name: 'Eine Person mehr' }).click();
  await page.waitForTimeout(400);
  const after = Number((await page.locator('.lauf-sheet .stat').nth(1).textContent()).replace(/\D/g, ''));
  ok(after === people + 1, `lauf: one more person counted (${people} -> ${after})`);
  // with a link: the Leitung hands it on (here: copied); it holds an invitation code after "#", which no server sees
  ok(await page.getByRole('button', { name: 'Link teilen' }).count() === 0, 'lauf: no link while the team joins');
  await page.locator('.lauf-sheet').getByRole('radio', { name: 'Mit Link' }).click();
  await page.waitForTimeout(400);
  await page.getByRole('button', { name: 'Link teilen' }).click();
  await page.waitForTimeout(600);
  const link = await page.evaluate(() => navigator.clipboard.readText());
  ok(/#code=[A-Z0-9]{5}-[A-Z0-9]{5}$/.test(link) && !link.includes('?'), `lauf: the link to join holds the code after # (${link.replace(/code=.*/, 'code=…')})`);
  // a Lauf ends after asking
  await page.getByRole('button', { name: 'Lauf beenden' }).click();
  await page.waitForTimeout(3000);
  ok(await page.locator('.dialog.open').count() === 1, 'lauf: the question stays open while others mark');
  await page.locator('.dialog.open').getByRole('button', { name: 'Beenden' }).click();
  const ended = await page.waitForFunction(() => / bis /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 }).then(() => true, () => false);
  ok(ended && await page.getByRole('button', { name: 'Lauf beenden' }).count() === 0, 'lauf: ended, it says until when');
  // gone on with (D1): within a day it runs again, what was marked since counts with it
  await page.getByRole('button', { name: 'Fortsetzen' }).click();
  const again = await page.waitForFunction(() => / seit /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 }).then(() => true, () => false);
  ok(again && await page.getByRole('button', { name: 'Lauf beenden' }).count() === 1, 'lauf: an ended Lauf is gone on with');
  await page.getByRole('button', { name: 'Lauf beenden' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Beenden' }).click();
  await page.waitForFunction(() => / bis /.test(document.querySelector('.lauf-sheet .body')?.textContent ?? ''), null, { timeout: 5000 });
  // and from the button at the bottom: the Gebiet offers to go on with it
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await page.getByRole('button', { name: 'Markieren' }).click();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).click();
  ok(await page.locator('.marker-card').getByRole('button', { name: /^Weitermachen/ }).count() === 1, 'lauf: the button at the bottom offers to go on with it');
  const outBefore = await page.locator('.top .searchbar .live-pill').count();
  await page.locator('.marker-card').getByRole('button', { name: /^Weitermachen/ }).click();
  await page.waitForSelector('.bench');
  const outAfter = await page.waitForFunction(() => !!document.querySelector('.top .searchbar .live-pill'), null, { timeout: 5000 }).then(() => true, () => false);
  ok(outBefore === 0 && outAfter, 'lauf: it runs again, and the person is out with it');
  await page.getByRole('button', { name: 'Fertig' }).click().catch(() => {});
  // the link is an invitation as a member of this Gebiet, listed with the Gebiet by its name
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.startfeld').waitFor();
  await page.locator('.start-place', { hasText: 'Team' }).click();
  await page.waitForSelector('.page');
  const linkRow = await page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Gebiet' }).first().textContent().catch(() => '');
  ok(/Mitglied/.test(linkRow) && /Gebiet Nordstadt/.test(linkRow), `lauf: the link is listed as an invitation into the Gebiet, by name (${linkRow})`);
  ok(errors.length === 0, `lauf: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 17. inviting (Plan 064 P5, design manifest §2, §3): the team page lists people and open invitations; its plus opens a window: the roles
//     one may hand out as a list, then where (a list, only where the role fits), then the code in the same window to share or copy.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.evaluate(() => { delete Navigator.prototype.share; });
  const openInvite = async (p) => {
    await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
    await p.locator('.startfeld').waitFor();
    await p.locator('.start-place', { hasText: 'Team' }).click();
    await p.waitForSelector('.page');
    await p.locator('.page-head').getByRole('button', { name: 'Einladen' }).click();
    await p.locator('.sheet.open [aria-label="Rolle"]').waitFor();
  };
  await openInvite(page);
  ok(await page.locator('.page .section-choice, .page [role="tab"]').count() === 0, 'invite: no tab of its own, a window from the team page');
  const roleList = page.locator('.sheet.open ul[aria-label="Rolle"]');
  const roles = await roleList.locator('.list-headline').allTextContents();
  ok(roles.join('|') === 'Leitung der Aktion|Gruppenleitung|Mitglied|Helfer|Zuschauen', `invite: the roles as a list (${roles.join('|')})`);
  ok(await roleList.locator('[aria-checked="true"] .list-headline').textContent() === 'Mitglied', 'invite: a member is chosen at first');
  await roleList.getByRole('radio', { name: /^Gruppenleitung/ }).click();
  const placeList = page.locator('.sheet.open ul[aria-label="Für"]');
  const places = await placeList.locator('.list-headline').allTextContents();
  ok(places.length >= 2 && places.every((x) => /^Gruppe /.test(x)), `invite: a Gruppenleitung only for a Gruppe, as a list (${places.join('|')})`);
  await placeList.getByRole('radio').nth(1).click();
  await page.getByRole('button', { name: 'Code erstellen' }).click();
  await page.locator('.invite-made').waitFor();
  const code = (await page.locator('.invite-made .invite-code').textContent()).trim();
  ok(/^[A-Z0-9]{5}-[A-Z0-9]{5}$/.test(code) && (await page.locator('.invite-made .label').textContent()).includes(places[1]), `invite: the code in the window, for what was chosen (${await page.locator('.invite-made .label').textContent()})`);
  await page.locator('.invite-made').getByRole('button', { name: 'Link teilen' }).click();
  await page.waitForTimeout(400);
  ok((await page.evaluate(() => navigator.clipboard.readText())).endsWith(`#code=${code}`), 'invite: "Link teilen" hands on the link with the code');
  await page.locator('.invite-made').getByRole('button', { name: 'Code kopieren' }).click();
  await page.waitForTimeout(400);
  ok(await page.evaluate(() => navigator.clipboard.readText()) === code, 'invite: "Code kopieren" the code alone');
  await page.locator('.invite-made').getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  const row = page.locator('.page ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Gruppenleitung' }).first();
  ok(await page.locator('.sheet.open').count() === 0 && await row.count() === 1 && (await row.textContent()).includes(places[1]) && / bis \d/.test(await row.textContent()), `invite: then listed under the open ones (${await row.textContent()})`);
  const before = await page.locator('.page ul[aria-label="Offene Einladungen"] .list-item').count();
  await row.getByRole('button', { name: 'Einladung zurückziehen' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.page ul[aria-label="Offene Einladungen"] .list-item').count() === before - 1, 'invite: withdrawn');
  // another role starts from its first place again (the Leitung has one: the whole Aktion)
  await page.locator('.page-head').getByRole('button', { name: 'Einladen' }).click();
  await page.locator('.sheet.open ul[aria-label="Rolle"]').getByRole('radio', { name: /^Gruppenleitung/ }).click();
  await page.locator('.sheet.open ul[aria-label="Für"]').getByRole('radio').nth(1).click();
  await page.locator('.sheet.open ul[aria-label="Rolle"]').getByRole('radio', { name: /^Leitung der Aktion/ }).click();
  await page.locator('.sheet.open').getByLabel('Name').fill('Flur');
  await page.getByRole('button', { name: 'Code erstellen' }).click();
  const made = await page.locator('.invite-made .label').waitFor({ timeout: 3000 }).then(() => page.locator('.invite-made .label').textContent(), () => '');
  ok(made === 'Leitung der Aktion · ganze Aktion', `invite: another role, its own place (${made})`);
  // a name leads its row; a tap on it changes the name and how long it holds
  await page.locator('.invite-made').getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(400);
  const named = page.locator('.page ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Flur' });
  const was = await named.textContent();
  ok(await named.locator('.list-headline').textContent() === 'Flur' && /Leitung der Aktion · ganze Aktion · bis/.test(was), `invite: its name leads the row (${was})`);
  await named.getByRole('button', { name: /^Einladung ändern/ }).click();
  const change = page.locator('.dialog.open');
  await change.getByLabel('Name').fill('Treppenhaus');
  await change.getByRole('radio', { name: '4 Wochen' }).click();
  await change.getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(400);
  const now = page.locator('.page ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Treppenhaus' });
  const until = (t) => /bis (.*)$/.exec(t)?.[1];
  ok(await now.count() === 1 && until(await now.textContent()) !== until(was), `invite: renamed and holding longer (${await now.textContent()})`);
  ok(errors.length === 0, `invite: no errors: ${errors.join(' | ')}`);
  await context.close();
  // a Gruppenleitung hands out members and viewers only
  const lead = await open(390, 844, 'Gruppenleitung');
  await openInvite(lead.page);
  const leadRoles = await lead.page.locator('.sheet.open ul[aria-label="Rolle"] .list-headline').allTextContents();
  ok(leadRoles.join('|') === 'Mitglied|Zuschauen', `invite: a Gruppenleitung offers only what it may hand out (${leadRoles.join('|')})`);
  await lead.context.close();
}

// 18. diagnostics (Plan 064 P1, as v5): from the settings; what is wrong in words first; the parts (engine, sync, network, map, marking)
//     with timings and counters; the log with filters and the previous session; a report to copy that holds no places, names or ids;
//     diagnose mode shows a readout on the map.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 15000 });
  await page.waitForTimeout(600);
  // a few taps to mark, and a fault from outside with a name and a place in its text
  for (const [x, y] of [[120, 420], [200, 460], [260, 380]]) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  await page.evaluate(() => setTimeout(() => { throw new Error('Kim Albrecht at 51.20134, 13.00612 https://x.example/a?b=c'); }));
  await page.waitForTimeout(300);
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
  await page.getByRole('button', { name: 'Diagnose' }).click();
  await page.locator('.diag').waitFor();
  const tab = async (name) => { await page.locator('.diag-tabs').getByRole('tab', { name }).click(); await page.waitForTimeout(250); };
  const finding = await page.locator('.diag-finding').first().textContent();
  ok(/unerwartete Fehler/.test(finding), `diag: what is wrong comes first, in words (${finding})`);
  ok(await page.locator('.diag-table', { hasText: 'Gerät' }).count() === 1, 'diag: the device');
  await tab('Engine');
  ok(/engine\.ground_ms/.test(await page.locator('.diag').textContent()) && /Gebiete mit Häusern1/.test(await page.locator('.diag').textContent()), 'diag: the street engine, with how long opening a Gebiet took');
  await tab('Sync');
  ok(/Verbundenja/.test(await page.locator('.diag').textContent()) && /sync\.send/.test(await page.locator('.diag').textContent()), 'diag: sync, what it holds and what it sent');
  await tab('Markieren');
  const marking = await page.locator('.diag').textContent();
  ok(/marking\.apply_ms/.test(marking) && /mark\.tap/.test(marking), 'diag: marking, how long to the colour, the last steps');
  await tab('Karte');
  await page.waitForTimeout(1600);
  const map = await page.locator('.diag').textContent();
  const tiles = Number((/Kacheln geladen(\d+)/.exec(map) || [])[1] || 0);
  ok(/Bilder pro Sekunde/.test(map) && /Ebenen\d+/.test(map) && tiles > 0, `diag: the map, frames per second and what it holds (${tiles} tiles)`);
  await tab('Log');
  const lines = await page.locator('.diag-line').count();
  ok(lines >= 3 && await page.locator('.diag-line', { hasText: 'Gebiet geöffnet' }).count() >= 1, `diag: the log (${lines} lines)`);
  await page.locator('.diag').getByRole('button', { name: 'Fehler', exact: true }).click();
  ok(await page.locator('.diag-line.error').count() >= 1 && await page.locator('.diag-line:not(.error)').count() === 0, 'diag: the log by level');
  // the report: copied, and nothing in it names a person or a place
  await tab('Status');
  await page.getByRole('button', { name: 'Bericht kopieren' }).click();
  await page.waitForTimeout(400);
  const report = await page.evaluate(() => navigator.clipboard.readText());
  const parsed = JSON.parse(report);
  ok(parsed.schema === 1 && parsed.histograms['marking.apply_ms'] && parsed.probes.sync, 'diag: the report holds the timings and the parts');
  ok(!/Kim|Albrecht|51\.2013|13\.0061|example|nordstadt/i.test(report), 'diag: the report names no person, place, address or id');
  // what this page ended with is there after a reload
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
  await page.getByRole('button', { name: 'Diagnose' }).click();
  await tab('Log');
  await page.locator('.diag').getByRole('button', { name: 'Vorherige Sitzung' }).click();
  ok(await page.locator('.diag-line.error').count() >= 1, 'diag: the previous session keeps its faults');
  ok(errors.length <= 1, `diag: no other errors: ${errors.join(' | ')}`);
  await context.close();
  // diagnose mode: the readout on the map
  const d = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const p2 = await d.newPage();
  await p2.goto(base + '?debug&diag=1');
  await p2.waitForSelector('#splash', { state: 'detached' });
  await p2.getByText('Mitglied', { exact: true }).first().click();
  await p2.locator('.diag-readout').waitFor();
  await p2.waitForTimeout(1500);
  ok(/\d+ fps · sync/.test(await p2.locator('.diag-readout').textContent()), `diag: diagnose mode shows a readout (${await p2.locator('.diag-readout').textContent()})`);
  await d.close();
}

// 19. settings as v5 (Plan 064 P1): an accent colour (also one's own) that the app takes on and keeps; the screen stays on while marking.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  // count what is asked of the screen
  await page.evaluate(() => {
    window.__wake = 0;
    navigator.wakeLock.request = async () => { window.__wake++; const l = new EventTarget(); l.release = async () => {}; return l; };
  });
  const primary = () => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--primary').trim());
  const green = await primary();
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
  await page.getByRole('radio', { name: 'Blau' }).click();
  await page.waitForTimeout(200);
  const blue = await page.evaluate(() => { const d = document.createElement('div'); d.style.color = 'var(--primary)'; document.body.append(d); const c = getComputedStyle(d).color; d.remove(); return c; });
  ok(await primary() !== green && /rgb\(\d+, \d+, (\d+)\)/.exec(blue) && Number(/rgb\((\d+), (\d+), (\d+)\)/.exec(blue)[3]) > Number(/rgb\((\d+), (\d+), (\d+)\)/.exec(blue)[1]), `settings: an accent colour (${blue})`);
  ok(await page.getByRole('radio', { name: 'Blau' }).getAttribute('aria-checked') === 'true', 'settings: the chosen colour is marked');
  ok(await page.locator('.sheet.open ul[aria-label="Vorlage"]').count() === 0, 'settings: templates only for who manages the Aktion');
  await page.locator('.accent-swatch.own input').evaluate((el) => { el.value = '#ff0000'; el.dispatchEvent(new Event('input', { bubbles: true })); });
  await page.waitForTimeout(200);
  ok(await page.evaluate(() => document.documentElement.style.getPropertyValue('--ah')) === '0' && await page.locator('.accent-swatch.own').getAttribute('aria-checked') === 'true', 'settings: a colour of one\'s own');
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  ok(await page.evaluate(() => document.documentElement.hasAttribute('data-accent') && document.documentElement.style.getPropertyValue('--ah') === '0'), 'settings: kept on the device');
  await page.evaluate(() => { localStorage.removeItem('fm-accent'); });
  // the screen: asked to stay on when marking starts
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap);
  await page.evaluate(() => {
    window.__wake = 0;
    navigator.wakeLock.request = async () => { window.__wake++; const l = new EventTarget(); l.release = async () => {}; return l; };
  });
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForTimeout(400);
  ok(await page.evaluate(() => window.__wake) >= 1, 'settings: the screen stays on while marking');
  ok(errors.length === 0, `settings: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 20. Gruppen (Plan 064 P2, U7, as v5): a Gruppe's heading on the page of the Gebiete opens its window: name, colour (also one of one's
//     own), its Gebiete (a tap hands one over or takes it back), delete once it holds none.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const gebiete = async () => {
    await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
    await page.locator('.startfeld').waitFor();
    await page.locator('.start-place', { hasText: 'Gebiete' }).click();
    await page.waitForSelector('.page');
  };
  await gebiete();
  await page.locator('.page .heading-btn', { hasText: 'Gruppe Nord' }).click();
  await page.locator('.gruppe-sheet').waitFor();
  ok(/Gruppe Nord/.test(await page.locator('.sheet.open h2').first().textContent()), 'gruppe: its heading opens its window');
  // the name
  await page.locator('.gruppe-sheet').getByRole('button', { name: /^Name/ }).click();
  await page.locator('.dialog.open input:not([type="color"])').fill('Nordost');
  await page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  ok(/Gruppe Nordost/.test(await page.locator('.sheet.open h2').first().textContent()), 'gruppe: renamed');
  // the colour, and one of one's own
  await page.locator('.gruppe-sheet .color-pick').nth(4).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.gruppe-sheet .color-pick').nth(4).getAttribute('aria-checked') === 'true', 'gruppe: a colour');
  await page.locator('.gruppe-sheet .own-color input').evaluate((el) => { el.value = '#00ff00'; el.dispatchEvent(new Event('change', { bubbles: true })); });
  await page.waitForTimeout(400);
  ok(await page.locator('.gruppe-sheet .own-color.chosen').count() === 1 && await page.locator('.gruppe-sheet .color-pick[aria-checked="true"]').count() === 0, 'gruppe: a colour of one\'s own');
  // its Gebiete: one of another Gruppe is handed over, and taken back
  const sued = page.locator('.gruppe-sheet .pick-row', { hasText: 'Südviertel' });
  ok(/Gruppe Süd/.test(await sued.textContent()) && await sued.getAttribute('aria-checked') === 'false', 'gruppe: every Gebiet is listed, with its Gruppe now');
  await sued.click();
  await page.waitForTimeout(500);
  ok(await page.locator('.gruppe-sheet .pick-row', { hasText: 'Südviertel' }).getAttribute('aria-checked') === 'true', 'gruppe: a Gebiet handed to it');
  await page.locator('.gruppe-sheet .pick-row', { hasText: 'Südviertel' }).click();
  await page.waitForTimeout(500);
  ok(/keine Gruppe/.test(await page.locator('.gruppe-sheet .pick-row', { hasText: 'Südviertel' }).textContent()), 'gruppe: and taken back (then it has none)');
  ok(await page.locator('.gruppe-sheet').getByRole('button', { name: 'Gruppe löschen' }).isDisabled(), 'gruppe: not deleted while it holds Gebiete');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  // a new one: made, then deleted
  await page.locator('.page').getByRole('button', { name: 'Neue Gruppe' }).click();
  await page.locator('.dialog.open input:not([type="color"])').fill('Probe');
  await page.locator('.dialog.open .color-pick').nth(2).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Anlegen' }).click();
  await page.waitForTimeout(500);
  await page.locator('.page .heading-btn', { hasText: 'Gruppe Probe' }).click();
  await page.locator('.gruppe-sheet').getByRole('button', { name: 'Gruppe löschen' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Löschen' }).click();
  await page.waitForTimeout(600);
  ok(await page.locator('.page .heading-btn', { hasText: 'Gruppe Probe' }).count() === 0, 'gruppe: deleted');
  ok(errors.length === 0, `gruppe: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 21. managing a Gebiet (Plan 064 P4, U7, as v5): from its sheet, a list: rename, its Gruppe (chosen from a list), a new outline (its
//     corners go into the drawing, it can be drawn anew, "Fertig" saves it and its houses are found again), delete.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  const sheetOf = async (name) => {
    await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
    await page.locator('.startfeld').waitFor();
    await page.locator('.start-place', { hasText: 'Gebiete' }).click();
    await page.waitForSelector('.page');
    await page.locator('.page .list-item', { hasText: name }).first().click();
    await page.locator('.gebiet-sheet').waitFor();
  };
  await sheetOf('Nordstadt');
  // B12: the wave of how far stands still and ends on the middle line: its length is whole half waves (1.25rem)
  const wave = await page.evaluate(() => {
    const bar = document.querySelector('.gebiet-sheet .progress');
    // at 37 % (the Gebiet of the try-out may be at 0 %, where the bar is a flat line)
    bar.classList.remove('flat');
    bar.style.setProperty('--value', '37');
    const done = bar.querySelector('.progress-done');
    done.style.transition = 'none';
    const half = 1.25 * parseFloat(getComputedStyle(document.documentElement).fontSize);
    const w = done.getBoundingClientRect().width;
    return { w, half, whole: bar.getBoundingClientRect().width, still: getComputedStyle(done).animationName };
  });
  const rest = wave.w % wave.half;
  ok(wave.still === 'none', `gebiet: the wave stands still (${wave.still})`);
  ok((rest < 0.5 || wave.half - rest < 0.5) && wave.w <= wave.whole * 0.37 + 0.5 && wave.w > wave.whole * 0.37 - wave.half,
    `gebiet: the wave ends on the middle line (${wave.w.toFixed(1)} px of ${wave.whole.toFixed(0)} at 37 %)`);
  const manage = page.locator('.sheet.open ul[aria-label="Verwalten"]');
  ok((await manage.locator('.list-headline').allTextContents()).join('|') === 'Umbenennen|Gruppe|Umriss bearbeiten|Löschen', 'gebiet: what can be done, as a list');
  await manage.getByRole('button', { name: /^Gruppe/ }).click();
  await page.locator('.dialog.open ul[aria-label="Gruppe"]').getByRole('radio', { name: 'Süd' }).click();
  await page.waitForTimeout(500);
  ok(/Süd/.test(await manage.getByRole('button', { name: /^Gruppe/ }).textContent()), 'gebiet: handed to another Gruppe, from a list');
  await manage.getByRole('button', { name: 'Umbenennen' }).click();
  // the window stays while the others of the try-out mark (the sheet is drawn anew with every mark; its windows must not be)
  await page.waitForTimeout(3000);
  ok(await page.locator('.dialog.open input').count() === 1, 'gebiet: a window stays open while others mark');
  await page.locator('.dialog.open input').fill('Nordstadt Mitte');
  await page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(500);
  ok(/Nordstadt Mitte/.test(await page.locator('.sheet.open h2').first().textContent()), 'gebiet: renamed');
  // a new outline: the corners come into the drawing, the last one goes, "Fertig" saves
  const ringOf = () => page.evaluate(() => window.__fmMap.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt')?.geometry.coordinates[0].length ?? 0);
  const before = await ringOf();
  await manage.getByRole('button', { name: 'Umriss bearbeiten' }).click();
  await page.waitForSelector('.bench .bench-count');
  const corners = Number((await page.locator('.bench-count').textContent()).replace(/\D/g, ''));
  ok(corners === before - 1 && corners >= 4, `gebiet: its corners come into the drawing (${corners} of a ring of ${before})`);
  // drawn anew: a smaller square inside the old outline
  await page.getByRole('button', { name: 'Neu zeichnen' }).click();
  const box = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const xs = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0].map((p) => m.project(p));
    const cx = xs.reduce((a, p) => a + p.x, 0) / xs.length, cy = xs.reduce((a, p) => a + p.y, 0) / xs.length;
    const r = Math.min(...xs.map((p) => Math.abs(p.x - cx))) * 0.4;
    return [[cx - r, cy - r], [cx + r, cy - r], [cx + r, cy + r], [cx - r, cy + r]].map(([x, y]) => [c.x + x, c.y + y]);
  });
  for (const [x, y] of box) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  ok(Number((await page.locator('.bench-count').textContent()).replace(/\D/g, '')) === 4, 'gebiet: drawn anew');
  await page.getByRole('button', { name: 'Fertig' }).click();
  const saved = await page.waitForFunction(() => /Umriss gespeichert/.test(document.querySelector('.note.open, .bench-flash')?.textContent ?? ''), null, { timeout: 15000 }).then(() => true, () => false);
  await page.waitForTimeout(500);
  ok(saved && await ringOf() === 5 && await page.locator('.bench').count() === 0, `gebiet: the new outline is saved and its houses found again (${await ringOf()} points)`);
  ok(errors.length === 0, `gebiet: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 22. hints and notes (Plan 064 P8, as v5): on a house as a list of switches and a note; the house gets a ring on the map; all of a Gebiet
//     in one window, by kind, a tap shows the house; "Nochmal" is a task that is ticked off; a note on the whole Gebiet.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 15000 });
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.5 }));
  await page.waitForTimeout(800);
  await page.keyboard.press('a');
  await page.locator('.bench-tool').tap();
  await page.getByRole('radio', { name: 'Ansehen' }).tap();
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.queryRenderedFeatures({ layers: ['houses-fill'] }).find((f) => { const p = m.project(f.geometry.coordinates[0][0]); return p.x > 60 && p.x < c.width - 60 && p.y > 200 && p.y < c.height - 250; });
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    return { key: f.properties.key, x: c.x + p.x, y: c.y + p.y };
  });
  await page.mouse.click(house.x, house.y);
  await page.locator('.sheet.open ul[aria-label="Hinweise"]').waitFor();
  ok(await page.locator('.sheet.open ul[aria-label="Hinweise"] [role="checkbox"]').count() === 5, 'notes: the hints of a house as a list of switches');
  await page.locator('.sheet.open ul[aria-label="Hinweise"]').getByRole('checkbox', { name: /Nochmal/ }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.sheet.open ul[aria-label="Hinweise"]').getByRole('checkbox', { name: /Nochmal/ }).getAttribute('aria-checked') === 'true', 'notes: a hint given');
  ok(await page.evaluate((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).note === true, house.key), 'notes: the house carries a ring on the map');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  // the window of the Gebiet
  await page.locator('.bench-ring').tap();
  await page.locator('.gebiet-sheet').waitFor();
  await page.locator('.sheet.open ul[aria-label="Mehr"]').getByRole('button', { name: 'Hinweise' }).click();
  await page.locator('.notes-sheet ul[aria-label="Hinweise"]').waitFor();
  const rows = await page.locator('.notes-sheet ul[aria-label="Hinweise"] .list-item').count();
  ok(rows >= 1 && await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() >= 1, `notes: all of the Gebiet in one window (${rows})`);
  await page.locator('.notes-sheet select').selectOption('info');
  await page.waitForTimeout(300);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() === 0, 'notes: by kind');
  await page.locator('.notes-sheet select').selectOption('');
  await page.locator('.notes-sheet input').fill('Hof hinten über das Tor');
  await page.locator('.notes-sheet').getByRole('button', { name: 'Speichern' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Hof hinten' }).count() === 1 && /ganzes Gebiet/.test(await page.locator('.notes-sheet .list-item', { hasText: 'Hof hinten' }).textContent()), 'notes: a note on the whole Gebiet');
  const before = await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count();
  await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).first().getByRole('button', { name: 'Erledigt' }).click();
  await page.waitForTimeout(400);
  ok(await page.locator('.notes-sheet .list-item', { hasText: 'Nochmal' }).count() === before - 1, '"Nochmal" is a task, ticked off');
  ok(errors.length === 0, `notes: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 23. what the team did (Plan 064 P7, as v5): on the team page, per person how many houses today, and the latest changes.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  // the others of the try-out mark now and then: wait for some of it
  await page.waitForTimeout(4000);
  await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
  await page.locator('.startfeld').waitFor();
  await page.locator('.start-place', { hasText: 'Team' }).click();
  await page.waitForSelector('.page');
  const today = await page.waitForFunction(() => [...document.querySelectorAll('.page .list-support')].some((s) => /^heute \d+ (Haus|Häuser)/.test(s.textContent)), null, { timeout: 15000 }).then(() => true, () => false);
  ok(today, 'team: how many houses each did today');
  const last = await page.locator('.page ul[aria-label="Zuletzt"] .list-item').count();
  ok(last >= 1 && last <= 8, `team: the latest changes (${last})`);
  ok(errors.length === 0, `team: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 24. Abholen (Plan 064 P9, as v5): a collecting area lists its parts and offers to draw one (the drawing then is a part of it: no choice of
//     kind); a helper takes a part over, says it is done (every house of it done in one step) and gives it back.
{
  const { context, page, errors } = await open(390, 844, 'Helfer');
  const sheetOf = async (p, name) => {
    await p.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click();
    await p.locator('.startfeld').waitFor();
    await p.locator('.start-place', { hasText: 'Gebiete' }).click();
    await p.waitForSelector('.page');
    await p.locator('.page .list-item', { hasText: name }).first().click();
    await p.locator('.gebiet-sheet').waitFor();
  };
  await sheetOf(page, 'Ost 1');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await page.locator('.sheet.open').getByRole('button', { name: 'Gebiet erledigt' }).waitFor({ timeout: 5000 });
  ok(true, 'abholen: a helper takes a part over');
  let said = '';
  for (let i = 0; i < 10 && !/Gebiet erledigt ·/.test(said); i++) {
    await page.locator('.sheet.open').getByRole('button', { name: 'Gebiet erledigt' }).click();
    await page.waitForTimeout(700);
    said = await page.evaluate(() => [...document.querySelectorAll('.note.open, .snackbar.open')].map((n) => n.textContent).join(' '));
  }
  ok(/Gebiet erledigt · \d+/.test(said), `abholen: done, every house of it at once (${said})`);
  const pct = await page.locator('.gebiet-sheet .title.tabular').textContent();
  ok(/100 %/.test(pct), `abholen: the part is done (${pct})`);
  await page.getByRole('button', { name: 'Zurückgeben' }).click();
  await page.waitForTimeout(500);
  ok(await page.getByRole('button', { name: 'Übernehmen' }).count() === 1, 'abholen: and given back');
  ok(errors.length === 0, `abholen: no errors: ${errors.join(' | ')}`);
  await context.close();
  const lead = await open(390, 844, 'Leitung der Aktion');
  await sheetOf(lead.page, 'Sammelbezirk Ost');
  const parts = await lead.page.locator('.sheet.open ul[aria-label="Teilgebiete"] .list-headline').allTextContents();
  ok(parts.join('|') === 'Ost 1|Ost 2|Teilgebiet zeichnen', `abholen: a collecting area lists its parts (${parts.join('|')})`);
  await lead.page.locator('.sheet.open ul[aria-label="Teilgebiete"]').getByRole('button', { name: 'Teilgebiet zeichnen' }).click();
  await lead.page.waitForSelector('.bench .bench-count');
  const c = await lead.page.evaluate(() => { const r = document.querySelector('.map').getBoundingClientRect(); return [r.width / 2, r.height / 2]; });
  for (const [dx, dy] of [[-40, -40], [40, -40], [40, 40]]) { await lead.page.mouse.click(c[0] + dx, c[1] + dy); await lead.page.waitForTimeout(150); }
  await lead.page.getByRole('button', { name: 'Fertig' }).click();
  await lead.page.locator('.sheet.open').waitFor();
  ok(await lead.page.locator('.sheet.open').getByRole('radio', { name: 'Austeilen' }).count() === 0, 'abholen: a part is drawn as a part of it, no choice of kind');
  await lead.context.close();
}

// 25. Sonder-Marker (Plan 064 P8, as v5): at a house, set in a window (what is fetched, a hint); a point on the map in the colour of its
//     status; a tap opens its window, the status chosen from a list; in the list of the Gebiet as its own kind; deleted from its window.
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  await page.getByRole('button', { name: 'Markieren' }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Nordstadt/ }).tap();
  await page.locator('.marker-card').getByRole('button', { name: /^Ohne Lauf/ }).tap();
  await page.waitForSelector('.bench');
  await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 15000 });
  await page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.5 }));
  await page.waitForTimeout(800);
  await page.locator('.bench-tool').tap();
  await page.getByRole('radio', { name: 'Ansehen' }).tap();
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.queryRenderedFeatures({ layers: ['houses-fill'] }).find((f) => { const p = m.project(f.geometry.coordinates[0][0]); return p.x > 60 && p.x < c.width - 60 && p.y > 200 && p.y < c.height - 250; });
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    return { key: f.properties.key, x: c.x + p.x, y: c.y + p.y };
  });
  await page.mouse.click(house.x, house.y);
  const list = page.locator('.sheet.open ul[aria-label="Sonder-Marker"]');
  await list.waitFor();
  const add = async (title, hint) => {
    await list.getByRole('button', { name: 'Sonder-Marker setzen' }).click();
    const d = page.locator('.dialog.open');
    await d.locator('input').nth(0).fill(title);
    await d.locator('input').nth(1).fill(hint);
    await d.getByRole('button', { name: 'Setzen' }).click();
    await page.waitForTimeout(400);
  };
  await add('Altpapier', 'Hinterhof');
  const row = list.locator('.list-item', { hasText: 'Altpapier' });
  ok(await row.count() === 1 && /Offen · Hinterhof/.test(await row.textContent()), 'pin: set at a house, open, with its hint');
  ok(await page.locator('.sheet.open .list-item', { hasText: 'Hinterhof' }).count() === 1, 'pin: its hint is not shown again as a note');
  // a point comes once per tile it lies in: one per Sonder-Marker
  const color = () => page.evaluate(() => [...new Map(window.__fmMap.querySourceFeatures('fm-pins').map((f) => [f.properties.key, f.properties.color])).values()]);
  ok(JSON.stringify(await color()) === '["#c77dff"]', `pin: a point on the map in the colour of open (${JSON.stringify(await color())})`);
  await row.click();
  const status = page.locator('.dialog.open ul[aria-label="Status"]');
  await status.waitFor();
  ok((await status.locator('.list-headline').allTextContents()).join('|') === 'Offen|Abgeholt|Nachfassen|Nicht da', 'pin: its status chosen from a list');
  await status.getByRole('radio', { name: 'Abgeholt' }).click();
  await page.waitForTimeout(400);
  ok(await status.getByRole('radio', { name: 'Abgeholt' }).getAttribute('aria-checked') === 'true', 'pin: collected');
  await page.locator('.dialog.open').getByRole('button', { name: 'Fertig' }).click();
  await page.waitForTimeout(300);
  ok(/Abgeholt/.test(await row.textContent()) && JSON.stringify(await color()) === '["#3ee0b8"]', 'pin: shown so, in the list and on the map');
  // a second one, deleted again from its window
  await add('Kiste', '');
  ok(await list.locator('.list-item', { hasText: 'Kiste' }).count() === 1, 'pin: a second one at the same house');
  await list.locator('.list-item', { hasText: 'Kiste' }).click();
  await page.locator('.dialog.open').getByRole('button', { name: 'Löschen' }).click();
  await page.waitForTimeout(400);
  ok(await list.locator('.list-item', { hasText: 'Kiste' }).count() === 0 && (await color()).length === 1, 'pin: deleted from its window');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  // in the list of the Gebiet, as its own kind
  await page.locator('.bench-ring').tap();
  await page.locator('.gebiet-sheet').waitFor();
  await page.locator('.sheet.open ul[aria-label="Mehr"]').getByRole('button', { name: 'Hinweise' }).click();
  await page.locator('.notes-sheet ul[aria-label="Hinweise"]').waitFor();
  await page.locator('.notes-sheet select').selectOption('pin');
  await page.waitForTimeout(300);
  const kinds = await page.locator('.notes-sheet .list-item .list-headline').allTextContents();
  ok(kinds.join('|') === 'Altpapier' && /Abgeholt/.test(await page.locator('.notes-sheet .list-item').first().textContent()), `pin: in the list of the Gebiet as its own kind (${kinds.join('|')})`);
  ok(errors.length === 0, `pin: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 26. Vorlagen (Plan 064 P11, as v5): who manages the Aktion saves its map as a file and loads one; loading shows the plan as a list first;
//     the same file again plans nothing; a new Gruppe and a new Gebiet from a file are made; a foreign file is refused.
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
  const rows = page.locator('.sheet.open ul[aria-label="Vorlage"]');
  await rows.waitFor();
  const [download] = await Promise.all([page.waitForEvent('download'), rows.getByRole('button', { name: 'Als Vorlage speichern' }).click()]);
  const text = await readFile(await download.path(), 'utf8');
  const t = JSON.parse(text);
  ok(t.format === 'verteil-flyer-action-template' && t.version === 1 && t.areas.length >= 3 && t.teams.length >= 1 && /\.aktion\.json$/.test(download.suggestedFilename()),
    `vorlage: saved as a file (${t.areas.length} Gebiete, ${t.teams.length} Gruppen, ${download.suggestedFilename()})`);
  ok(!/"(marks|notes|houses|by)"/.test(text), 'vorlage: no progress and no people in it');
  const load = async (body) => {
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), rows.getByRole('button', { name: 'Vorlage laden' }).click()]);
    await chooser.setFiles({ name: 'v.aktion.json', mimeType: 'application/json', buffer: Buffer.from(body) });
    await page.waitForTimeout(500);
  };
  const plan = async () => Object.fromEntries(await page.locator('.dialog.open ul[aria-label="Plan"] .list-item').evaluateAll((items) =>
    items.map((i) => [i.querySelector('.list-headline').textContent, i.querySelector('.list-support').textContent])));
  await load(text);
  const same = await plan();
  // a window over a sheet stands in the middle of the screen, not in the sheet (the sheet moves with transform)
  const box = await page.locator('.dialog.open').boundingBox();
  ok(Math.abs(box.y + box.height / 2 - 844 / 2) < 24 && Math.abs(box.x - (390 - box.x - box.width)) < 2,
    `vorlage: the window stands in the middle of the screen (${Math.round(box.x)}, ${Math.round(box.y)}, ${Math.round(box.width)} × ${Math.round(box.height)})`);
  ok(same['Neue Gebiete'] === '0' && same['Neuer Umriss'] === '0' && same['Unverändert'] === String(t.areas.length), `vorlage: the same file again plans nothing (${JSON.stringify(same)})`);
  ok(await page.locator('.dialog.open').getByRole('button', { name: 'Übernehmen' }).isDisabled(), 'vorlage: and there is nothing to take over');
  await page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
  // a new Gruppe and a new Gebiet far from the others
  const [x, y] = t.areas[0].ring[0];
  const far = [[x + 0.05, y + 0.05], [x + 0.052, y + 0.05], [x + 0.052, y + 0.052], [x + 0.05, y + 0.052], [x + 0.05, y + 0.05]];
  const more = { ...t, teams: [...t.teams, { name: 'Westgruppe', color: '#2cba3a' }], areas: [...t.areas, { name: 'Neuland', team: 'Westgruppe', ring: far }] };
  await load(JSON.stringify(more));
  const fresh = await plan();
  ok(fresh['Neue Gruppen'] === '1' && fresh['Neue Gebiete'] === '1' && fresh['Unverändert'] === String(t.areas.length), `vorlage: the plan as a list (${JSON.stringify(fresh)})`);
  await page.locator('.dialog.open').getByRole('button', { name: 'Übernehmen' }).click();
  await page.waitForTimeout(800);
  const said = await page.evaluate(() => [...document.querySelectorAll('.note.open, .snackbar.open')].map((n) => n.textContent).join(' '));
  ok(/Vorlage übernommen · 2 Schritte/.test(said), `vorlage: taken over (${said})`);
  await load(JSON.stringify(more));
  const again = await plan();
  ok(again['Neue Gruppen'] === '0' && again['Neue Gebiete'] === '0', `vorlage: and is there now (${JSON.stringify(again)})`);
  await page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
  await load('{"format":"something-else"}');
  const told = await page.evaluate(() => [...document.querySelectorAll('.snackbar.open')].map((n) => n.textContent).join(' '));
  ok(/keine Vorlage/.test(told) && await page.locator('.dialog.open ul[aria-label="Plan"]').count() === 0, `vorlage: a foreign file is refused (${told})`);
  ok(errors.length === 0, `vorlage: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 3. a viewer: only how far, and done
{
  const { context, page, errors } = await open(390, 844, 'Zuschauen');
  await work(page);
  ok(await page.locator('.bench-paint').count() === 0 && await page.locator('.bench-tool').count() === 0, 'viewer: nothing to set is offered');
  ok(await page.getByRole('button', { name: 'Fertig' }).isVisible(), 'viewer: done is there');
  await shot(page, 'bench-viewer');
  ok(errors.length === 0, `viewer: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 4. drawing a Gebiet: the same pill, corners counted, done from three
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  await drawNew(page);
  const map = await rect(page, '.map');
  ok(await page.getByRole('button', { name: 'Fertig' }).isDisabled(), 'draw: done waits for three corners');
  for (const [fx, fy] of [[0.2, 0.2], [0.5, 0.18], [0.45, 0.32]]) await page.mouse.click(map.x + map.w * fx, map.y + map.h * fy);
  await page.waitForTimeout(300);
  ok((await page.locator('.bench-count').textContent()).trim() === '3', 'draw: three corners counted');
  ok(await page.getByRole('button', { name: 'Fertig' }).isEnabled(), 'draw: done is offered');
  ok((await rect(page, '.bench')).h <= 56.5, 'draw: one row');
  await shot(page, 'bench-draw');
  await page.getByRole('button', { name: 'Abbrechen' }).click();
  ok(await page.locator('.bench').count() === 0, 'draw: given up');
  // drawn to the end: named, saved, the houses derived on the background thread
  const asked = [];
  page.on('request', (r) => asked.push(new URL(r.url()).pathname));
  await drawNew(page);
  // a free square on the screen, beside every Gebiet the place already has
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
  ok(free !== null, 'draw: a free place on the screen');
  const [fx0, fy0, side] = free;
  for (const [dx, dy] of [[0, 0], [side, 0], [side, side], [0, side]]) await page.mouse.click(fx0 + dx, fy0 + dy);
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.getByLabel('Name des Gebiets').fill('Probeviertel');
  await page.getByRole('button', { name: 'Speichern' }).click();
  // what went well is said quietly (Plan 064 U9): working in the new Gebiet, a light word over the bench, never as a message (that is
  // for what went wrong); and no note stands on it
  const said = await page.waitForFunction(() => {
    const t = document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? '';
    return /Gebiet angelegt( ·|,)/.test(t) ? t : null;
  }, null, { timeout: 30000 }).then((h) => h.jsonValue(), () => '');
  ok(said && await page.locator('.snackbar.open').count() === 0 && await page.locator('.note.open').count() === 0, `draw: it is said quietly, not as a message (${said.trim()})`);
  ok(/Gebiet angelegt · [1-9][\d.]* Häuser/.test(said), `draw: the houses are found (${said.trim()})`);
  ok(asked.includes('/derive-worker.js') && asked.includes('/fm_derive_bg.wasm'), 'draw: derived on the background thread');
  ok(errors.length === 0, `draw: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 5. where the device is: found and followed, let go by a drag, followed again, hidden; a browser that does not allow it says so
{
  const at = { latitude: 51.2032, longitude: 13.0101, accuracy: 25 };
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, geolocation: at, permissions: ['geolocation'] });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(base + '?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Leitung der Aktion', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await page.waitForTimeout(600);
  const away = (a) => page.evaluate(({ latitude, longitude }) => { const c = window.__fmMap.getCenter(); return Math.hypot(c.lng - longitude, c.lat - latitude) * 111320; }, a);
  ok(await away(at) > 100, 'locate: the map starts elsewhere');
  await page.getByRole('button', { name: 'Mein Standort' }).click();
  await page.getByRole('button', { name: 'Standort ausblenden' }).waitFor({ timeout: 10000 });
  await page.waitForTimeout(900);
  ok(await away(at) < 3, 'locate: found, the map puts it in the middle');
  ok(await page.evaluate(() => window.__fmMap.queryRenderedFeatures({ layers: ['me-dot'] }).length === 1 && window.__fmMap.queryRenderedFeatures({ layers: ['me-accuracy'] }).length === 1), 'locate: the dot and its circle are drawn');
  ok(await page.evaluate(() => window.__fmMap.getZoom() >= 16.5), 'locate: close enough to see houses');
  await shot(page, 'locate-follow');
  const map = await rect(page, '.map');
  await page.mouse.move(map.x + map.w / 2, map.y + map.h / 2);
  await page.mouse.down();
  await page.mouse.move(map.x + map.w / 2 - 120, map.y + map.h / 2 + 80, { steps: 8 });
  await page.mouse.up();
  await page.getByRole('button', { name: 'Zum Standort' }).waitFor({ timeout: 5000 });
  ok(await away(at) > 20, 'locate: a drag lets the map go, the dot stays');
  await context.setGeolocation({ latitude: 51.2036, longitude: 13.0106, accuracy: 15 });
  await page.waitForTimeout(800);
  ok(await away(at) > 20, 'locate: a new position does not pull the map while it is let go');
  await page.getByRole('button', { name: 'Zum Standort' }).click();
  await page.waitForTimeout(900);
  ok(await away({ latitude: 51.2036, longitude: 13.0106 }) < 3, 'locate: followed again, to where the device is now');
  await page.getByRole('button', { name: 'Standort ausblenden' }).click();
  await page.waitForTimeout(400);
  ok(await page.getByRole('button', { name: 'Mein Standort' }).isVisible() && await page.evaluate(() => window.__fmMap.queryRenderedFeatures({ layers: ['me-dot'] }).length === 0), 'locate: hidden again');
  ok(errors.length === 0, `locate: no errors: ${errors.join(' | ')}`);
  await context.close();

  const { context: c2, page: p2, errors: e2 } = await open(390, 844, 'Leitung der Aktion');
  await p2.getByRole('button', { name: 'Mein Standort' }).click();
  await p2.waitForFunction(() => /nicht freigegeben/.test(document.querySelector('.snackbar.open')?.textContent ?? ''), null, { timeout: 10000 });
  ok(await p2.getByRole('button', { name: 'Mein Standort' }).isVisible(), 'locate: not allowed, said so, and the button is back');
  ok(e2.length === 0, `locate denied: no errors: ${e2.join(' | ')}`);
  await c2.close();
}

// 7. what a mark is felt and heard as: the choices stay on the device, and with the tone on a mark is heard
{
  const { context, page, errors } = await open(390, 844, 'Mitglied');
  const settings = async () => { await page.getByRole('button', { name: 'Konto und Einstellungen' }).click(); await page.getByRole('switch', { name: /^Ton/ }).waitFor(); };
  await settings();
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'false', 'feel: no tone unless asked for');
  await page.getByRole('switch', { name: /^Ton/ }).click();
  const vib = page.getByRole('switch', { name: /^Vibration/ });
  const vibrates = await vib.count() === 1;
  if (vibrates) await vib.click();
  await page.reload();
  await page.waitForSelector('#splash', { state: 'detached' });
  await page.getByText('Mitglied', { exact: true }).first().click();
  await page.waitForFunction(() => window.__fmMap && document.querySelector('.map canvas'));
  await settings();
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'true', 'feel: the tone stays on after a reload');
  ok(!vibrates || await vib.getAttribute('aria-checked') === 'false', 'feel: vibration stays off after a reload');
  await page.keyboard.press('Escape');
  await work(page);
  // an open house well inside the screen: a dot on a phone (below zoom 16), an area on a desktop
  const house = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    for (const source of ['fm-dots', 'fm-houses']) {
      for (const f of m.querySourceFeatures(source)) {
        const key = f.properties.key;
        if (m.getFeatureState({ source, id: key }).s) continue;
        const g = f.geometry; const at = g.type === 'Point' ? g.coordinates : [(g.coordinates[0][0][0] + g.coordinates[0][2][0]) / 2, (g.coordinates[0][0][1] + g.coordinates[0][2][1]) / 2];
        const p = m.project(at);
        if (p.x > 40 && p.x < c.width - 40 && p.y > 140 && p.y < c.height - 160) return { source, key, x: c.x + p.x, y: c.y + p.y };
      }
    }
    return null;
  });
  ok(house, 'feel: an open house on screen');
  await page.mouse.click(house.x, house.y);
  await page.waitForFunction(({ source, key }) => window.__fmMap.getFeatureState({ source, id: key }).s, house);
  ok(await page.evaluate(() => window.__fmSounds) === 1, 'feel: a mark is heard once');
  // "Offen" takes a mark back: the same house, set with Offen, has no status again (B7)
  await page.locator('.bench-paint').click();
  await page.getByRole('radio', { name: 'Offen' }).click();
  ok((await page.locator('.bench-paint').getAttribute('aria-label')) === 'Status: Offen', 'open: "Offen" can be chosen');
  await page.mouse.click(house.x, house.y);
  const back = await page.waitForFunction(({ source, key }) => !window.__fmMap.getFeatureState({ source, id: key }).s, house, { timeout: 5000 }).then(() => true, () => false);
  ok(back, 'open: the marked house is open again');
  ok(errors.length === 0, `feel: no errors: ${errors.join(' | ')}`);
  await context.close();
}
// 7b. a phone that cannot vibrate: no switch for it, the tone says why it is the way
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { noVibrate: true });
  ok(await page.evaluate(() => typeof navigator.vibrate) === 'undefined', 'no vibration: the browser has none');
  await page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
  await page.getByRole('switch', { name: /^Ton/ }).waitFor();
  ok(await page.getByRole('switch', { name: /^Vibration/ }).count() === 0, 'no vibration: no switch offered for it');
  ok(await page.getByRole('switch', { name: /^Ton/ }).getAttribute('aria-checked') === 'false', 'no vibration: the tone is still off unless asked for');
  ok(errors.length === 0, `no vibration: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 8. the houses of a Gebiet come after "Hier verteilen" (the background thread is slower than the finger): they are drawn when they come
{
  const { context, page, errors } = await open(390, 844, 'Mitglied', false, { slowGround: 1500 });
  const [x, y] = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const ring = m.querySourceFeatures('fm-areas').find((f) => f.properties.key === 'nordstadt').geometry.coordinates[0];
    const xs = ring.map((p) => m.project(p));
    return [c.x + xs.reduce((a, p) => a + p.x, 0) / xs.length, c.y + xs.reduce((a, p) => a + p.y, 0) / xs.length];
  });
  await page.mouse.click(x, y);
  await page.getByRole('button', { name: /Hier verteilen/ }).first().click();
  await page.waitForSelector('.bench');
  const count = () => page.evaluate(() => ['fm-houses', 'fm-dots'].reduce((n, s) => n + window.__fmMap.querySourceFeatures(s).length, 0));
  ok(await count() === 0, 'late houses: working before they are there');
  const came = await page.waitForFunction(() => ['fm-houses', 'fm-dots'].some((s) => window.__fmMap.querySourceFeatures(s).length > 0), null, { timeout: 8000 }).then(() => true, () => false);
  ok(came, 'late houses: drawn when they come');
  // and in their colours: the Nordstadt of the try-out has houses done already
  const painted = await page.waitForFunction(() => {
    const m = window.__fmMap;
    return ['fm-houses', 'fm-dots'].some((source) => m.querySourceFeatures(source).some((f) => m.getFeatureState({ source, id: f.properties.key }).s));
  }, null, { timeout: 3000 }).then(() => true, () => false);
  ok(painted, 'late houses: in their colours');
  ok(errors.length === 0, `late houses: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 9. drawing a Gebiet next to another (Plan 064 B1, B3): a corner that would cross the outline is not set; corners near a neighbour's
//    border snap onto it, so the new Gebiet shares that border instead of overlapping it, and can be saved
{
  const { context, page, errors } = await open(1280, 800, 'Leitung der Aktion');
  const ring = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'nordstadt');
    return f.geometry.coordinates[0].map((p) => { const q = m.project(p); return [c.x + q.x, c.y + q.y]; });
  });
  // above the Nordstadt (nothing there): the two corners on its north edge are tapped 6 px inside it
  const wx = Math.min(...ring.map((p) => p[0])), ex = Math.max(...ring.map((p) => p[0])), ny = Math.min(...ring.map((p) => p[1]));
  const w = ex - wx;
  const A = [wx + w * 0.2, ny + 6], B = [wx + w * 0.2, ny - 160], C = [wx + w * 0.7, ny - 160], D = [wx + w * 0.7, ny + 6];
  await drawNew(page);
  const corners = async () => Number((await page.locator('.bench-count').textContent()).trim());
  for (const [x, y] of [A, B, C]) { await page.mouse.click(x, y); await page.waitForTimeout(150); }
  ok(await corners() === 3, 'draw: three corners');
  await page.mouse.click(wx + w * 0.02, ny - 80);
  await page.waitForTimeout(200);
  ok(await corners() === 3, 'draw: a corner that would cross the outline is not set');
  ok((await page.locator('.bench-flash').textContent().catch(() => '')).includes('Kreuzt sich'), 'draw: and it says so');
  await page.mouse.click(D[0], D[1]);
  await page.waitForTimeout(150);
  ok(await corners() === 4, 'draw: four corners');
  await page.locator('.bench-go').click();
  await page.getByLabel('Name des Gebiets').fill('Am Rand');
  await page.waitForTimeout(400);
  const save = page.getByRole('button', { name: 'Speichern' });
  ok(await save.isEnabled(), `draw: snapped onto the neighbour's border it overlaps nothing (${(await page.locator('.sheet.open').textContent()).replace(/\s+/g, ' ').slice(0, 120)})`);
  await save.click();
  const made = await page.waitForFunction(() => /Gebiet angelegt/.test(document.querySelector('.note.open, .bench-flash.quiet')?.textContent ?? ''), null, { timeout: 15000 }).then(() => true, () => false);
  ok(made, 'draw: the Gebiet beside the other is saved');
  await shot(page, 'bench-draw-beside');
  ok(errors.length === 0, `draw beside: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 9b. round a neighbour's corner (Plan 064 B1): from the west side of the Südviertel out and round its south-west corner back onto its
//     south side. A straight closing line would cut the corner off the neighbour (refused); the new Gebiet takes the neighbour's border
//     between its two ends, corner included, and is saved
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  // close up on the Südviertel, so that the tapped points lie well away from its corner (near a corner they snap onto it anyway)
  await page.evaluate(() => {
    const m = window.__fmMap;
    const ring = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'suedviertel').geometry.coordinates[0];
    const xs = ring.map((p) => p[0]), ys = ring.map((p) => p[1]);
    m.jumpTo({ center: [Math.min(...xs), Math.min(...ys)], zoom: m.getZoom() + 1.6 });
  });
  await page.waitForTimeout(600);
  const box = await page.evaluate(() => {
    const m = window.__fmMap; const c = m.getCanvas().getBoundingClientRect();
    const f = m.getSource('fm-areas').serialize().data.features.find((x) => x.properties.key === 'suedviertel');
    const xs = f.geometry.coordinates[0].map((p) => { const q = m.project(p); return [c.x + q.x, c.y + q.y]; });
    return { w: Math.min(...xs.map((p) => p[0])), e: Math.max(...xs.map((p) => p[0])), n: Math.min(...xs.map((p) => p[1])), s: Math.max(...xs.map((p) => p[1])) };
  });
  const h = box.s - box.n, wd = box.e - box.w;
  await drawNew(page);
  const far = 90; // px from the corner, well beyond where a corner catches a tap
  ok(Math.min(h, wd) > 2 * far, `draw round a corner: the Südviertel is large enough on the screen (${Math.round(wd)} x ${Math.round(h)} px)`);
  for (const [x, y] of [[box.w - 2, box.s - far], [box.w - 50, box.s - far], [box.w - 50, box.s + 50], [box.w + far, box.s + 50], [box.w + far, box.s + 2]]) {
    await page.mouse.click(x, y);
    await page.waitForTimeout(150);
  }
  await page.getByRole('button', { name: 'Fertig' }).click();
  await page.getByLabel('Name des Gebiets').fill('Um die Ecke');
  await page.waitForTimeout(400);
  const save = page.getByRole('button', { name: 'Speichern' });
  ok(await save.isEnabled(), `draw round a corner: it takes the neighbour's border and overlaps nothing (${(await page.locator('.sheet.open').textContent()).replace(/\s+/g, ' ').slice(0, 120)})`);
  await save.click();
  const corner = await page.waitForFunction(() => {
    const m = window.__fmMap; const all = m.getSource('fm-areas').serialize().data.features;
    const sv = all.find((x) => x.properties.key === 'suedviertel')?.geometry.coordinates[0] ?? [];
    const sw = sv.reduce((a, p) => (p[0] <= a[0] && p[1] <= a[1] ? p : a), sv[0]);
    const made = all.find((x) => x.properties.name === 'Um die Ecke' || String(x.properties.key).startsWith('um-die-ecke'));
    return made && made.geometry.coordinates[0].some((p) => Math.abs(p[0] - sw[0]) < 1e-9 && Math.abs(p[1] - sw[1]) < 1e-9);
  }, null, { timeout: 15000 }).then(() => true, () => false);
  ok(corner, "draw round a corner: the new Gebiet has the neighbour's corner on its border");
  ok(errors.length === 0, `draw round a corner: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 6. a fault: the app cannot go on, the person is told and offered a reload, and the reload works
{
  const { context, page } = await open(390, 844, 'Leitung der Aktion');
  await page.evaluate(() => { try { window.__fmFail(); } catch { /* the fault itself */ } });
  await page.locator('#crash').waitFor();
  ok(await page.getByRole('alertdialog', { name: 'Etwas ist schiefgelaufen' }).isVisible(), 'fault: the person is told');
  ok(/Probe-Aktion beginnt danach von vorn/.test(await page.locator('#crash').textContent()), 'fault: in the try-out it promises nothing it does not keep');
  await shot(page, 'crash');
  await page.getByRole('link', { name: 'Neu laden' }).click();
  await page.waitForSelector('#splash', { state: 'detached' });
  ok(await page.locator('#crash').count() === 0 && await page.getByText('Leitung der Aktion', { exact: true }).first().isVisible(), 'fault: the reload starts the app again');
  await context.close();
}

await browser.close();
server.close();
if (failed.length) {
  console.log(`bench flow: ${failed.length} of ${checks} checks failed`);
  process.exit(1);
}
console.log(`bench flow: ${checks} checks passed`);

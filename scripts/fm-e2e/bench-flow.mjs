// The bench (the bar while working on the map) in a browser, on the try-out Aktion: how much of the screen it takes, and that every way of
// using it does what it says. Needs dist-fm (scripts/fm-web-build.sh) and serves it itself.
//   node scripts/fm-e2e/bench-flow.mjs            phone 360 and 390, tablet 820, desktop 1280; light and dark
//   SHOTS=/some/dir node scripts/fm-e2e/bench-flow.mjs   also keeps screenshots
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
const ok = (c, what) => { checks++; assert.ok(c, what); };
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

const rect = (page, sel) => page.evaluate((s) => { const r = document.querySelector(s)?.getBoundingClientRect(); return r && { x: r.x, y: r.y, w: r.width, h: r.height, b: r.bottom }; }, sel);
const paint = (page) => page.locator('.bench-paint').getAttribute('aria-label');
const tool = (page) => page.locator('.bench-tool').getAttribute('aria-label');
const unfolded = (page) => page.evaluate(() => document.querySelector('.bench')?.classList.contains('unfolded'));
const shot = async (page, name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

// 1. a member on phones: the room the bench takes, and every way of using it
for (const [w, h] of [[360, 740], [390, 844]]) {
  const { context, page, errors } = await open(w, h, 'Mitglied');
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5, `${w}: the bench is one row (${bench.h} px)`);
  ok(h - bench.y <= 72, `${w}: it takes at most 72 px of the height (${Math.round(h - bench.y)})`);
  ok(bench.w <= w - 24, `${w}: it fits the width with room at the sides (${Math.round(bench.w)} of ${w})`);
  ok(!(await page.locator('.live').isVisible()), `${w}: no live strip while working`);
  // the owner, 2026-11-29: the search stays while marking (a street may need finding)
  ok(await page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).isVisible(), `${w}: the search stays while working`);
  ok(w - (bench.x + bench.w) <= 32, `${w}: the bench sits at the right, under the thumb (${Math.round(w - bench.x - bench.w)} px from the edge)`);
  ok(await page.getByRole('button', { name: 'Norden oben' }).isVisible(), `${w}: the compass stays`);
  ok((await page.locator('.snackbar.open').count()) === 0, `${w}: nothing explains itself on arrival`);
  await shot(page, `bench-${w}-folded`);

  // a tap unfolds the statuses in the same row; a second tap takes one and folds back
  await page.locator('.bench-paint').click();
  await page.waitForTimeout(500);
  ok(await unfolded(page), `${w}: the status unfolds`);
  const row = await rect(page, '.bench');
  ok(row.h <= 56.5 && row.w <= w - 16, `${w}: unfolded it is still one row inside the screen (${Math.round(row.w)} px)`);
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
  // the loop is drawn as its line: a loop that crosses itself must not fill torn (Plan 064 B2)
  const ink = await page.evaluate(() => window.__fmMap.getSource('fm-ink').serialize().data.features.map((f) => f.geometry.type));
  ok(ink.length > 0 && ink.every((t) => t === 'LineString'), `${w}: the lasso is a line, not a filled shape (${ink.join(',')})`);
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
  ok(await page.locator('.bench').count() === 0 && await page.getByRole('button', { name: 'Menü' }).isVisible(), `${w}: done leaves the Gebiet`);
  ok(errors.length === 0, `${w}: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 2. keys on a desktop: 1 2 3 and T W S L A, Escape folds
{
  const { context, page, errors } = await open(1280, 800, 'Mitglied', true);
  await work(page);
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

// 2b. a tablet is used like a phone (owner, 2026-11-29): no rail and no tab bar, the global menu; the bench at the right edge
{
  const { context, page, errors } = await open(820, 1180, 'Gruppenleitung');
  ok(await page.locator('.rail-nav').count() === 0 && await page.locator('.bar-nav').count() === 0, 'tablet: no rail, no tab bar');
  ok(await page.getByRole('button', { name: 'Menü' }).isVisible(), 'tablet: the menu button');
  await work(page);
  const bench = await rect(page, '.bench');
  ok(bench.h <= 56.5 && 820 - (bench.x + bench.w) <= 32, 'tablet: one row, at the right edge, under the thumb');
  ok(await page.getByRole('button', { name: 'Menü' }).count() === 0, 'tablet: no menu while working (the map has the screen)');
  await shot(page, 'bench-820');
  ok(errors.length === 0, `tablet: no errors: ${errors.join(' | ')}`);
  await context.close();
}

// 10. the global menu of a phone (Plan 064 U1, U2): a button that opens the places as tiles; a tile opens its page, back to the map from
//     there; a tap on the map closes the menu without doing anything else; zoom buttons right under the search
{
  const { context, page, errors } = await open(390, 844, 'Leitung der Aktion');
  ok(await page.locator('.bar-nav').count() === 0, 'menu: no tab bar at the bottom');
  const menu = page.getByRole('button', { name: 'Menü' });
  const tiles = page.locator('.gmenu-card [role="menuitem"]');
  ok(!(await page.locator('.gmenu.open').count()), 'menu: closed at first');
  await menu.click();
  await page.waitForTimeout(450);
  ok(await page.locator('.gmenu.open').count() === 1 && await tiles.count() === 6, 'menu: six places');
  ok((await tiles.allTextContents()).join('|') === 'Gebiete|Läufe|Team|Einladen|Einstellungen|Hilfe', `menu: ${(await tiles.allTextContents()).join('|')}`);
  const card = await rect(page, '.gmenu-card');
  ok(card.x >= 0 && card.x + card.w <= 390 && card.y >= 0, 'menu: the card stays on the screen');
  await shot(page, 'menu-open');
  // a tap on the map: the menu closes, nothing opens
  await page.mouse.click(250, 400);
  await page.waitForTimeout(400);
  ok(!(await page.locator('.gmenu.open').count()) && !(await page.locator('.sheet.open').count()), 'menu: a tap on the map only closes it');
  await menu.click();
  await page.waitForTimeout(300);
  await page.getByRole('menuitem', { name: 'Gebiete' }).click();
  await page.waitForSelector('.page');
  ok(await page.locator('.page .section-head h2').textContent() === 'Gebiete' && !(await page.locator('.gmenu.open').count()), 'menu: Gebiete opens as a page, the menu closes');
  await page.waitForTimeout(600);
  await shot(page, 'menu-page');
  // nothing floating covers what one needs (owner, 2026-11-29): scrolled to the end, the last entry of the page lies clear of the menu button
  await page.evaluate(() => { const b = document.querySelector('.page .studio-body'); b.scrollTop = b.scrollHeight; });
  await page.waitForTimeout(200);
  const meets = (a, b) => a && b && a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
  const last = await page.evaluate(() => { const r = [...document.querySelectorAll('.page .list-item')].pop().getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }; });
  ok(!meets(last, await rect(page, '.gmenu-btn')), 'menu: the last entry of a page can be scrolled clear of the menu button');
  await page.getByRole('button', { name: 'Zur Karte' }).click();
  await page.waitForTimeout(300);
  ok(await page.locator('.page').count() === 0, 'menu: back to the map');
  await menu.click();
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  ok(!(await page.locator('.gmenu.open').count()), 'menu: Escape closes it');
  // the map buttons: zoom on a phone too, right under the search (no gap when nobody is out)
  ok(await page.getByRole('button', { name: 'Näher' }).isVisible() && await page.getByRole('button', { name: 'Weiter weg' }).isVisible(), 'map buttons: zoom on a phone');
  // a message stands above the buttons at the bottom, not on them
  await page.evaluate(() => { const s = document.querySelector('.snackbar'); s.classList.add('open'); s.querySelector('.grow').textContent = 'Eine Meldung'; });
  await page.waitForTimeout(500);
  const snack = await rect(page, '.snackbar');
  ok(!meets(snack, await rect(page, '.gmenu-btn')) && !meets(snack, await rect(page, '.workbar.idle .fab')), `menu: a message covers neither the menu nor the pen (${Math.round(snack.b)} px)`);
  await page.evaluate(() => document.querySelector('.snackbar').classList.remove('open'));
  ok(errors.length === 0, `menu: no errors: ${errors.join(' | ')}`);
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
  await page.getByRole('button', { name: 'Gebiet zeichnen' }).click();
  await page.waitForSelector('.bench');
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
  await page.getByRole('button', { name: 'Gebiet zeichnen' }).click();
  await page.waitForSelector('.bench');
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
  await page.waitForFunction(() => /Gebiet angelegt( ·|,)/.test(document.querySelector('.snackbar.open')?.textContent ?? ''), null, { timeout: 30000 });
  const said = await page.locator('.snackbar.open').textContent();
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
  await page.getByRole('button', { name: 'Gebiet zeichnen' }).first().click();
  await page.waitForSelector('.bench');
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
  const made = await page.waitForFunction(() => /Gebiet angelegt/.test(document.querySelector('.snackbar.open')?.textContent ?? ''), null, { timeout: 15000 }).then(() => true, () => false);
  ok(made, 'draw: the Gebiet beside the other is saved');
  await shot(page, 'bench-draw-beside');
  ok(errors.length === 0, `draw beside: no errors: ${errors.join(' | ')}`);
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
console.log(`bench flow: ${checks} checks passed`);

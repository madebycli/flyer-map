// The app in a browser against the real server on workerd (run by scripts/fm-edge-local.sh after the edge flow): sign in, choose the
// Aktion, the houses come from KV, a mark reaches a second device that joined with a code, and a device that is offline for a while
// keeps its edits and delivers them when it is back.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';

const { chromium } = createRequire(import.meta.url)('playwright');
const base = process.env.BASE;
// the browser uses the name localhost: passkeys need a domain, not an address
const pageBase = base.replace('127.0.0.1', 'localhost');
const SETUP_KEY = process.env.SETUP_KEY;
const PIECE = JSON.parse(process.env.PIECE);
const pieceBytes = readFileSync(process.env.PIECE_FILE);
let checks = 0;
const ok = (c, what) => { checks++; assert.ok(c, what); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, test, ms = 15000) {
  const end = Date.now() + ms;
  while (!(await test())) {
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await sleep(100);
  }
}

async function call(method, path, { body, raw, cookie } = {}) {
  const headers = { origin: base };
  if (cookie) headers.cookie = cookie;
  if (body !== undefined) headers['content-type'] = 'application/json';
  const res = await fetch(base + path, { method, headers, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)) });
  const text = await res.text();
  let json = null; try { json = JSON.parse(text); } catch { /* none */ }
  return { status: res.status, json, cookie: res.headers.get('set-cookie')?.split(';')[0] };
}
let cid = 0;
const command = (body) => ({ cid: `app-${Date.now().toString(36)}-${cid++}`, body });

// the Aktion, made over the API: an owner with a password, a Gruppe, a Gebiet with its map pinned, an invitation for a member
const res = await fetch(base + '/v6/organisations', { method: 'POST', headers: { origin: base, 'content-type': 'application/json', 'x-setup-key': SETUP_KEY }, body: JSON.stringify({ name: 'Verein App', owner: { handle: 'lea', display_name: 'Lea', password: 'correct horse battery' } }) });
const owner = res.headers.get('set-cookie').split(';')[0];
const org = (await res.json()).organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Frühjahr' }, cookie: owner })).json.aktion.id;
assert.equal((await call('PUT', `/v7/pieces/${PIECE.name}`, { raw: pieceBytes, cookie: owner })).status, 201);
const pushed = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } }),
  command({ t: 'gebiet', gebiet: { id: 'nordstadt', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring: PIECE.ring, base_rev: 0 } }),
  command({ t: 'map-pin', gebiet: 'nordstadt', base_rev: 1, map: { pins: [{ cell: PIECE.cell, name: PIECE.name }], engine: 'e2e', houses: 0 } }),
] } });
ok(pushed.json.answers.every((a) => a.verdict.t === 'accepted'), 'the Aktion is furnished');
const invite = await call('POST', '/v6/invites', { body: { role: 'member', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' } }, cookie: owner });

const browser = await chromium.launch();
const errors = [];
async function device(width, height) {
  const context = await browser.newContext({ viewport: { width, height } });
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  // every refused request is looked at: only "who is signed in?" before signing in may answer 401
  page.on('console', (m) => { if (m.text().includes('panicked')) errors.push(m.text()); });
  page.on('response', (r) => { if (r.status() >= 400 && !(r.status() === 401 && r.url().endsWith('/v6/me')) && !r.url().includes('passkey-options') && !r.url().includes('/api/interpreter')) errors.push(`${r.status()} ${new URL(r.url()).pathname}`); });
  await page.goto(pageBase + '/?debug');
  await page.waitForSelector('#splash', { state: 'detached' });
  return { context, page };
}
const houseState = (page, key) => page.evaluate((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s ?? 0, key);

// 1. Lea on a desktop: sign in, choose the Aktion, work in the Nordstadt
const lea = await device(1440, 900);
await lea.page.getByLabel('Name').fill('lea');
await lea.page.getByLabel('Passwort').fill('correct horse battery');
await lea.page.locator('.start-card .btn.filled').first().click();
// a new Aktion, from the start page (Plan 064 P3): for who may make one
await lea.page.locator('.start').getByRole('button', { name: 'Neue Aktion' }).click();
await lea.page.locator('.dialog.open input').fill('Sommer');
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Anlegen' }).click();
const made = await lea.page.waitForFunction(() => [...document.querySelectorAll('.start .list-item')].some((r) => r.textContent.includes('Sommer')), null, { timeout: 10000 }).then(() => true, () => false);
ok(made, 'a new Aktion is made from the start page');
await lea.page.locator('.start .list-item:has-text("Frühjahr")').click();
await lea.page.waitForSelector('.shell.desktop');
ok(true, 'signed in and in the Aktion');
await lea.page.locator('.panel .list-item:has-text("Nordstadt")').click();
await lea.page.getByText('Hier verteilen').click();
await lea.page.waitForFunction(() => window.__fmMap?.querySourceFeatures('fm-houses').length > 20, null, { timeout: 15000 }).catch(async (e) => {
  console.log('  state:', JSON.stringify(await lea.page.evaluate(() => ({ houses: window.__fmMap?.querySourceFeatures('fm-houses').length, dots: window.__fmMap?.querySourceFeatures('fm-dots').length, zoom: window.__fmMap?.getZoom(), sheet: document.querySelector('.sheet.open h2')?.textContent, bar: !!document.querySelector('.workbar[role=region]') }))));
  throw e;
});
ok(true, 'the houses came from KV');
await lea.page.evaluate(() => window.__fmMap.jumpTo({ zoom: 17.3, center: window.__fmMap.getCenter() }));
await sleep(800);
const target = await lea.page.evaluate(() => {
  const m = window.__fmMap; const c = m.getContainer().getBoundingClientRect();
  for (const f of m.querySourceFeatures('fm-houses')) {
    const r = f.geometry.coordinates[0]; const p = m.project([(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2]);
    if (p.x > 520 && p.x < c.width - 120 && p.y > 160 && p.y < c.height - 220 && !(m.getFeatureState({ source: 'fm-houses', id: f.properties.key }).s)) return { key: f.properties.key, x: c.x + p.x, y: c.y + p.y };
  }
  return null;
});
ok(target, 'an open house on screen');
await lea.page.mouse.click(target.x, target.y);
await lea.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, target.key);
ok(true, 'marked at once on her device');
// her list of people stays open beside the map while somebody joins (Plan 064 B9)
await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
await lea.page.waitForSelector('.panel .list-item');
ok(!(await lea.page.locator('.panel .list-headline').allTextContents()).some((h) => h.startsWith('Mio')), 'Mio is not in the list yet');

// 2. Mio on a phone: joins with the code, sees what Lea marked
const mio = await device(390, 844);
await mio.page.getByLabel('Einladungscode').fill(invite.json.code);
await mio.page.getByLabel('Dein Name').fill('Mio');
await mio.page.locator('.start-card .btn.filled:has-text("Beitreten")').click();
await mio.page.locator('.start .list-item:has-text("Frühjahr")').click();
await mio.page.waitForSelector('.shell.phone');
// once Mio is in the Aktion, Lea's open list shows him without a reload (B9: someone who joined by invitation was missing)
const joined = await lea.page.waitForFunction(() => [...document.querySelectorAll('.panel .list-headline')].some((h) => h.textContent.startsWith('Mio')), null, { timeout: 30000 }).then(() => true, () => false);
ok(joined, `who joins by invitation shows in the open list of people (${(await lea.page.locator('.panel .list-headline').allTextContents()).join(', ')})`);
await mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click(); await mio.page.getByRole('button', { name: 'Gebiete', exact: true }).click();
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction((k) => window.__fmMap?.getFeatureState({ source: 'fm-houses', id: k }).s === 1, target.key, { timeout: 15000 }).catch(async (e) => {
  console.log('  phone:', JSON.stringify(await mio.page.evaluate((k) => ({ houses: window.__fmMap?.querySourceFeatures('fm-houses').length, state: window.__fmMap?.getFeatureState({ source: 'fm-houses', id: k }), sw: !!navigator.serviceWorker.controller, snack: document.querySelector('.snackbar')?.textContent }), target.key)));
  console.log('  errors:', errors.slice(0, 5));
  throw e;
});
ok(true, 'the member sees the mark of the other device');

// 3. Mio offline: marks are kept on the phone and go out when it is back
await mio.context.setOffline(true);
// a house both devices have loaded (the desktop shows more of the map than the phone; a house only the desktop has is no test of the phone)
const onPhone = await mio.page.evaluate(() => window.__fmMap.querySourceFeatures('fm-houses').map((x) => x.properties.key));
const second = await lea.page.evaluate(([skip, phone]) => {
  const m = window.__fmMap;
  const f = m.querySourceFeatures('fm-houses').find((x) => x.properties.key !== skip && phone.includes(x.properties.key) && !(m.getFeatureState({ source: 'fm-houses', id: x.properties.key }).s));
  if (!f) return { none: true, phone: phone.length, desk: m.querySourceFeatures('fm-houses').length, free: m.querySourceFeatures('fm-houses').filter((x) => !m.getFeatureState({ source: 'fm-houses', id: x.properties.key }).s).length, both: m.querySourceFeatures('fm-houses').filter((x) => phone.includes(x.properties.key)).length };
  return f.properties.key;
}, [target.key, onPhone]);
if (typeof second !== 'string') console.log('  no house on both:', JSON.stringify(second));
const where = await mio.page.evaluate((k) => {
  const m = window.__fmMap; const f = m.querySourceFeatures('fm-houses').find((x) => x.properties.key === k); const r = f.geometry.coordinates[0];
  m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 17.5 }); return true;
}, second);
ok(where, 'the phone looks at the second house');
await sleep(600);
const vp = mio.page.viewportSize();
await mio.page.mouse.click(vp.width / 2, vp.height / 2);
await mio.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, second);
const kept = await mio.page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith('fm7/out/')).map((k) => JSON.parse(localStorage.getItem(k))));
ok(kept.some((o) => Object.values(o.marks ?? {}).some((m) => Object.keys(m).length > 0) || (o.inflight ?? []).length > 0), 'the edit is kept on the phone while offline');
await sleep(6000);
ok((await houseState(lea.page, second)) !== 1, 'and has not reached the other device');
await mio.context.setOffline(false);
await lea.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, second, { timeout: 90000 });
ok(true, 'back online, the edit arrives');

// 4. what a start without network rests on: the service worker holds the page, the app's files and the pieces of map seen
await mio.page.reload();
await mio.page.waitForSelector('#splash', { state: 'detached' });
await mio.page.waitForFunction(() => !!navigator.serviceWorker.controller, null, { timeout: 15000 });
// the copy of the Aktion lives in IndexedDB, the outbox beside it in localStorage has the room to itself
const where2 = await mio.page.evaluate(async () => {
  const db = await new Promise((res, rej) => { const r = indexedDB.open('fm7'); r.onsuccess = () => res(r.result); r.onerror = () => rej(r.error); });
  const keys = await new Promise((res) => { const r = db.transaction('kept').objectStore('kept').getAllKeys(); r.onsuccess = () => res(r.result); });
  db.close();
  return { idb: keys.filter((k) => k.startsWith('fm7/base/')).length, local: Object.keys(localStorage).filter((k) => k.startsWith('fm7/base/')).length };
});
ok(where2.idb === 1 && where2.local === 0, `the copy of the Aktion is kept in IndexedDB, not beside the outbox (${JSON.stringify(where2)})`);
// opened without network: the device starts from its copy and shows what it saw
await mio.page.locator('.start .list-item:has-text("Frühjahr")').waitFor();
await mio.context.setOffline(true);
await mio.page.locator('.start .list-item:has-text("Frühjahr")').click();
await mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click(); await mio.page.getByRole('button', { name: 'Gebiete', exact: true }).click();
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction(() => window.__fmMap?.querySourceFeatures('fm-houses').length > 20, null, { timeout: 15000 });
await mio.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, second, { timeout: 15000 });
ok(true, 'without network the phone opens the Aktion from its copy, with the status it saw');
await mio.context.setOffline(false);
const cached = await mio.page.evaluate(async (name) => {
  const keys = await caches.keys();
  const app = keys.find((k) => k.startsWith('fm-app-'));
  const files = app ? (await (await caches.open(app)).keys()).map((r) => new URL(r.url).pathname) : [];
  const piece = await (await caches.open('fm-pieces')).match(`/v7/pieces/${name}`);
  return { app: !!app, wasm: files.some((f) => f.endsWith('_bg.wasm')), index: files.some((f) => f.endsWith('index.html')), piece: !!piece };
}, PIECE.name);
ok(cached.app && cached.wasm && cached.index, `the app is kept on the device (${JSON.stringify(cached)})`);
ok(cached.piece, 'the piece of map seen is kept on the device');
const last = await mio.page.evaluate(() => JSON.parse(localStorage.getItem('fm7/last') ?? 'null'));
ok(last?.aktion?.name === 'Frühjahr', 'the device remembers the Aktion to go on in without network');
// a Lauf started elsewhere shows on the phone without a reload, and goes when it ends (Plan 064 B11: Läufe came late or after a reload)
const lauf = { id: `lauf-${Date.now().toString(36)}`, gebiet: 'nordstadt', persons: 2, join: 'team' };
const started = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'run-start', run: lauf })] } });
ok(started.json.answers?.[0]?.verdict?.t === 'accepted', 'a Lauf is started on another device');
const shown = await mio.page.waitForFunction(() => !!document.querySelector('.top .searchbar .live-pill'), null, { timeout: 20000 }).then(() => true, () => false);
ok(shown, 'the phone shows somebody out at once (the dot in the bar), without a reload');
await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'run-end', id: lauf.id })] } });
const gone = await mio.page.waitForFunction(() => !document.querySelector('.top .searchbar .live-pill'), null, { timeout: 20000 }).then(() => true, () => false);
ok(gone, 'and nobody once it has ended');
// the diagnostics of a real Aktion (Plan 064 P1): "Jetzt abgleichen" opens the live channel anew; the network part times each route as a
// template, with no id of the Aktion in it
await mio.page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
await mio.page.getByRole('button', { name: 'Jetzt abgleichen' }).click();
await mio.page.waitForTimeout(1500);
await mio.page.getByRole('button', { name: 'Diagnose' }).click();
await mio.page.locator('.diag').waitFor();
await mio.page.locator('.diag-tabs').getByRole('tab', { name: 'Sync' }).click();
const opened = Number((/sync\.live\.open(\d+)/.exec(await mio.page.locator('.diag').textContent()) || [])[1] || 0);
ok(opened >= 2, `"Jetzt abgleichen" opens the live channel anew (${opened}× open)`);
await mio.page.locator('.diag-tabs').getByRole('tab', { name: 'Netz' }).click();
const netText = await mio.page.locator('.diag').textContent();
ok(/net\.(GET|POST|PUT) \/v\d+\/[a-z]+\/:id/.test(netText) && !netText.includes(aktion), `the network part times the routes as templates, without the id of the Aktion (${netText.includes(aktion) ? 'id found' : 'no id'})`);
await mio.page.keyboard.press('Escape');
await mio.page.waitForTimeout(300);

// renaming the Aktion, from the settings (Plan 064 P3), and back
const renameTo = async (name) => {
  await lea.page.getByRole('button', { name: 'Einstellungen' }).first().click();
  await lea.page.locator('.sheet.open ul[aria-label="Aktion"]').getByRole('button').click();
  await lea.page.locator('.dialog.open input').fill(name);
  await lea.page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
  await sleep(800);
  const shown = await lea.page.locator('.sheet.open ul[aria-label="Aktion"] .list-support').textContent();
  await lea.page.keyboard.press('Escape');
  return shown;
};
ok(await renameTo('Frühling') === 'Frühling', 'the Aktion is renamed in the settings');
const listed = (await call('GET', '/v6/aktionen', { cookie: owner })).json.aktionen.find((a) => a.id === aktion)?.name;
ok(listed === 'Frühling', `and the directory has the new name (${listed})`);
await renameTo('Frühjahr');

// an invitation renamed from the team list (Plan 064 P5): the directory keeps the new name
const named = await call('POST', '/v6/invites', { body: { role: 'viewer', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' }, label: 'Flur' }, cookie: owner });
if (await lea.page.locator('.panel').count()) await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
await lea.page.getByRole('button', { name: 'Team', exact: true }).click();
const flur = lea.page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Flur' });
await flur.waitFor({ timeout: 8000 });
await flur.getByRole('button', { name: /^Einladung ändern/ }).click();
await lea.page.locator('.dialog.open').getByLabel('Name').fill('Treppenhaus');
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Speichern' }).click();
await sleep(1200);
const renamed = (await call('GET', `/v6/invites?aktion=${aktion}`, { cookie: owner })).json.invites.find((i) => i.id === named.json.invite.id)?.label;
ok(renamed === 'Treppenhaus', `an invitation renamed from the team list, kept by the directory (${renamed})`);
ok(await lea.page.locator('ul[aria-label="Offene Einladungen"] .list-item', { hasText: 'Treppenhaus' }).count() === 1, 'and the list shows it');

// the street map of a new Gebiet, made on this device (as v5; on the owner's phone, 2026-11-30, the one Overpass server answered 502, no
// map was made and nothing was said): the first server answers 502, the next one gives the data; under the search bar the Gebiet is named
// as one without a map, "Kartendaten laden" makes it and the step shows meanwhile; then its houses are there
const asked = [];
await lea.context.route(/\/api\/interpreter/, async (route) => {
  const host = new URL(route.request().url()).hostname;
  asked.push(host);
  const cors = { 'access-control-allow-origin': '*' };
  if (host === 'overpass-api.de') return route.fulfill({ status: 502, body: 'Bad Gateway', headers: cors });
  const query = decodeURIComponent((route.request().postData() || '').replace(/^data=/, ''));
  const box = /\((-?[\d.]+),(-?[\d.]+),(-?[\d.]+),(-?[\d.]+)\)/.exec(query);
  await sleep(1500);
  return route.fulfill({ status: 200, body: execFileSync(process.env.OVERPASS_BIN, box.slice(1, 5), { maxBuffer: 256 * 1024 * 1024 }), headers: { ...cors, 'content-type': 'application/json' } });
});
const added = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gebiet', gebiet: { id: 'neubau', art: 'austeilen', gruppe: 'nord', name: 'Neubau', ring: PIECE.beside, base_rev: 0 } }),
] } });
ok(added.json.answers.every((a) => a.verdict.t === 'accepted'), 'a Gebiet without a map');
const mapStatus = lea.page.locator('.map-status');
await mapStatus.locator('.map-job', { hasText: 'Ohne Karte' }).waitFor({ timeout: 15000 });
ok(/Neubau/.test(await mapStatus.textContent()), 'it is named under the search bar as one without a map');
await mapStatus.getByRole('button', { name: 'Kartendaten laden' }).click();
await mapStatus.locator('.map-job .progress').waitFor({ timeout: 5000 });
const step = await mapStatus.textContent();
ok(/Neubau/.test(step) && /Kartendaten laden · lz4\.overpass-api\.de|Straßen berechnen|Hochladen|Häuser zählen/.test(step), `the step shows while it is made (${step})`);
let ready = '';
await until('the map of the Neubau', async () => {
  ready = await lea.page.evaluate(() => [...document.querySelectorAll('.note.open, .bench-flash.quiet')].map((n) => n.textContent).join(' ')) || ready;
  return /Karte bereit · Neubau · \d+ Häuser/.test(ready) && (await mapStatus.locator('.map-job').count()) === 0;
}, 30000);
ok(Number(/(\d+) Häuser/.exec(ready)[1]) > 0, `made, with its houses (${ready})`);
ok(asked[0] === 'overpass-api.de' && asked[1] === 'lz4.overpass-api.de', `the next server is asked when one fails (${asked.join(', ')})`);
await lea.context.unroute(/\/api\/interpreter/);
// and what pinned it is at the server: nothing of hers waits in this Aktion
const waitingOf = () => lea.page.evaluate((a) => {
  const k = Object.keys(localStorage).find((x) => x.startsWith('fm7/out/') && x.endsWith(`/${a}`));
  const o = k ? JSON.parse(localStorage.getItem(k)) : {};
  const marks = Object.values(o.marks ?? {}).reduce((n, m) => n + Object.keys(m).length, 0);
  return { marks, notes: Object.keys(o.notes ?? {}).length, queue: (o.queue ?? []).map((c) => c.body?.t), inflight: (o.inflight ?? []).map((c) => c.body?.t), settling: (o.settling ?? []).length, what: (o.settling ?? []).map(([at, c]) => `${c.body?.t}@${at}`) };
}, aktion);
let waits = await waitingOf();
for (let i = 0; i < 100 && (waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling) > 0; i++) { await sleep(150); waits = await waitingOf(); }
if (waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling > 0) {
  const told = JSON.parse(await lea.page.evaluate(() => window.__fmDiag()));
  console.log('her log:', JSON.stringify(told.events.filter((e) => ['sync', 'net', 'map', 'page'].includes(e.area)).slice(-30)));
  console.log('her sync:', JSON.stringify(told.probes?.sync), JSON.stringify(waits.what));
}
ok(waits.marks + waits.notes + waits.queue.length + waits.inflight.length + waits.settling === 0, `the map pinned is at the server, nothing of hers waits (${JSON.stringify(waits)})`);

// 5. a passkey: added on the desktop, then signing in without a password
const cdp = await lea.context.newCDPSession(lea.page);
await cdp.send('WebAuthn.enable');
await cdp.send('WebAuthn.addVirtualAuthenticator', { options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
await lea.page.getByRole('button', { name: 'Konto und Einstellungen' }).click();
await lea.page.getByText('Passkey für dieses Gerät anlegen').click();
await lea.page.waitForFunction(() => document.querySelector('.note.open, .bench-flash.quiet')?.textContent.includes('Passkey angelegt'), null, { timeout: 15000 });
ok(true, 'a passkey is added');
await lea.page.getByText('Andere Aktion wählen').click();
// signing out on a shared device: an edit that is not at the server yet is asked about, then everything of hers leaves the device
const leaId = await lea.page.evaluate(() => Object.keys(localStorage).find((k) => k.startsWith('fm7/out/')).split('/')[2]);
// gathered or already sent and not answered: both count as unsent (fm-app core/store.rs `unsent`); which one it was depends on whether a
// beat passed before the outbox was read, so take either
const unsent = kept.find((o) => Object.values(o.marks ?? {}).some((m) => Object.keys(m).length > 0) || (o.inflight ?? []).length > 0);
ok(unsent, 'an outbox with an unsent edit to sign out with');
await lea.page.evaluate(([id, out]) => localStorage.setItem(`fm7/out/${id}/a_other`, JSON.stringify(out)), [leaId, unsent]);
await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).click();
await lea.page.locator('.dialog.open').getByText('Noch nicht gesendet').waitFor();
const asks = await lea.page.locator('.dialog.open').textContent();
ok(/Eine Änderung ist noch nicht beim Server/.test(asks), `signing out with an unsent edit asks first (${asks})`);
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Abbrechen' }).click();
ok(await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).isVisible() && await lea.page.evaluate((id) => !!localStorage.getItem(`fm7/out/${id}/a_other`), leaId), 'cancelled: still signed in, nothing deleted');
await lea.page.getByRole('button', { name: 'Abmelden', exact: true }).click();
await lea.page.locator('.dialog.open').getByRole('button', { name: 'Trotzdem abmelden' }).click();
await lea.page.getByText('Mit Passkey anmelden').waitFor();
const left = await lea.page.evaluate(async (id) => {
  const db = await new Promise((res) => { const r = indexedDB.open('fm7'); r.onsuccess = () => res(r.result); });
  const keys = await new Promise((res) => { const r = db.transaction('kept').objectStore('kept').getAllKeys(); r.onsuccess = () => res(r.result); });
  db.close();
  return { local: Object.keys(localStorage).filter((k) => k.includes(`/${id}/`)), idb: keys.filter((k) => k.includes(`/${id}/`)), last: localStorage.getItem('fm7/last') };
}, leaId);
ok(left.local.length === 0 && left.idb.length === 0 && left.last === null, `signed out: nothing of hers is left on the device (${JSON.stringify(left)})`);
await lea.page.getByText('Mit Passkey anmelden').click();
await lea.page.locator('.start .list-item:has-text("Frühjahr")').waitFor({ timeout: 15000 });
ok(true, 'signed in again with the passkey, no password');

ok(errors.length === 0, `no errors in the pages: ${errors.slice(0, 3).join(' | ')}`);

// 6. a real start without network: the server is gone (not an emulation), the phone reloads, the service worker brings the app, the
// device goes on in its Aktion from its copy, shows what it saw and keeps a new edit
process.kill(-Number(process.env.SERVER_PGID), 'SIGTERM');
await until('the server is gone', async () => { try { await fetch(base + '/'); return false; } catch { return true; } });
const before = errors.length;
await mio.page.reload();
await mio.page.waitForSelector('#splash', { state: 'detached', timeout: 20000 });
await mio.page.getByRole('button', { name: /Weiter in Frühjahr/ }).click({ timeout: 20000 });
ok(true, 'without a server the app starts from the device and offers to go on in the last Aktion');
await mio.page.getByRole('searchbox', { name: 'Suchen oder Befehl' }).click(); await mio.page.getByRole('button', { name: 'Gebiete', exact: true }).click();
await mio.page.locator('.page .list-item:has-text("Nordstadt")').click();
await mio.page.getByText('Hier verteilen').click();
await mio.page.waitForFunction(() => window.__fmMap?.querySourceFeatures('fm-houses').length > 20, null, { timeout: 20000 });
await mio.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, second, { timeout: 15000 });
ok(true, 'the houses come from the device, with the status it saw');
const third = await mio.page.evaluate(([a, b]) => {
  const m = window.__fmMap;
  const f = m.querySourceFeatures('fm-houses').find((x) => ![a, b].includes(x.properties.key) && !(m.getFeatureState({ source: 'fm-houses', id: x.properties.key }).s));
  const r = f.geometry.coordinates[0];
  m.jumpTo({ center: [(r[0][0] + r[2][0]) / 2, (r[0][1] + r[2][1]) / 2], zoom: 17.5 });
  return f.properties.key;
}, [target.key, second]);
await sleep(600);
const vp2 = mio.page.viewportSize();
await mio.page.mouse.click(vp2.width / 2, vp2.height / 2);
await mio.page.waitForFunction((k) => window.__fmMap.getFeatureState({ source: 'fm-houses', id: k }).s === 1, third);
const waiting = await mio.page.evaluate((k) => Object.keys(localStorage).filter((x) => x.startsWith('fm7/out/')).some((x) => localStorage.getItem(x).includes(k)), third);
ok(waiting, 'a mark made without a server is shown and kept in the outbox');
ok(errors.slice(before).filter((e) => !/^\d{3} /.test(e)).length === 0, `no faults without a server: ${errors.slice(before).join(' | ')}`);
await browser.close();
console.log(`app flow: ${checks} checks passed`);

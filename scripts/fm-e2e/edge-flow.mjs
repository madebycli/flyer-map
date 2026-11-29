// Flyer Map 7 on workerd (scripts/fm-edge-local.sh): the directory of 6 in front, the Aktion of 7 in a real Durable Object with SQLite,
// sockets, the beat as an alarm, pieces of map in Workers KV. Everything over real HTTP and WebSockets.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import WebSocket from 'ws';

const base = process.env.BASE ?? 'http://127.0.0.1:8797';
const SETUP_KEY = process.env.SETUP_KEY ?? 'local-setup-key';
const PASSWORD = 'correct horse battery';
let checks = 0;
const ok = (cond, what) => { checks++; assert.ok(cond, what); };
const is = (actual, expected, what) => { checks++; assert.deepEqual(actual, expected, `${what}: got ${JSON.stringify(actual)}`); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function call(method, path, { body, raw, cookie, headers = {} } = {}) {
  const h = { ...headers };
  if (cookie) h.cookie = cookie;
  if (method !== 'GET' && !h.origin) h.origin = base;
  if (body !== undefined) h['content-type'] = 'application/json';
  const res = await fetch(base + path, { method, headers: h, body: raw ?? (body === undefined ? undefined : JSON.stringify(body)) });
  const bytes = Buffer.from(await res.arrayBuffer());
  let json = null; try { json = JSON.parse(bytes.toString()); } catch { /* not JSON */ }
  const set = res.headers.get('set-cookie');
  return { status: res.status, json, bytes, cookie: set ? set.split(';')[0] : null, headers: res.headers };
}

// the stamp of a device (fm_domain::clock): wall in base 36, counter, node
let counter = 0;
const stamp = (node) => `${Date.now().toString(36).padStart(11, '0')}-${(counter++ % 1000).toString(36).padStart(4, '0')}-${node}`;
let cid = 0;
const command = (body) => ({ cid: `e2e-${Date.now().toString(36)}-${cid++}`, body });

function socket(aktion, cookie) {
  const ws = new WebSocket(`${base.replace('http', 'ws')}/v6/aktionen/${aktion}/live`, { headers: { cookie, origin: base } });
  const inbox = [];
  ws.on('message', (data) => inbox.push(JSON.parse(String(data))));
  const closed = new Promise((resolve) => ws.on('close', (code) => resolve(code)));
  const opened = new Promise((resolve, reject) => {
    ws.on('open', resolve);
    ws.on('unexpected-response', (_q, res) => reject(new Error(`handshake answered ${res.statusCode}`)));
    ws.on('error', reject);
  });
  const send = (msg) => ws.send(JSON.stringify({ v: 7, msg }));
  return { ws, inbox, closed, opened, send };
}
async function until(what, test, ms = 12000) {
  const end = Date.now() + ms;
  for (;;) {
    const got = test();
    if (got) return got;
    if (Date.now() > end) assert.fail(`timed out waiting for ${what}`);
    await sleep(25);
  }
}
const of = (inbox, t) => inbox.filter((f) => f.msg.t === t).map((f) => f.msg);
const entries = (inbox) => of(inbox, 'entries').flatMap((m) => m.entries);

// 1. the directory of 6: an Organisation, an Aktion, a member of the Gruppe "nord" by invitation
// a name of its own on every run: against a real instance (not a fresh local one) the flow runs again
const KIM = `kim-${Date.now().toString(36)}`;
const made = await call('POST', '/v6/organisations', { body: { name: 'Verein (Test)', owner: { handle: KIM, display_name: 'Kim', password: PASSWORD } }, headers: { 'x-setup-key': SETUP_KEY } });
is(made.status, 201, 'organisation');
const owner = made.cookie, org = made.json.organisation.id;
const aktion = (await call('POST', '/v6/aktionen', { body: { org_id: org, name: 'Herbst' }, cookie: owner })).json.aktion.id;
const invite = await call('POST', '/v6/invites', { body: { role: 'member', scope: { kind: 'gruppe', org, aktion, gruppe: 'nord' }, label: 'Nord' }, cookie: owner });
const member = (await call('POST', '/v6/invites/redeem', { body: { code: invite.json.code, display_name: 'Mio' } })).cookie;
ok(member, 'the member joined');

// 2. the Aktion: commands over HTTP are answered once stored
const ring = [[13.005, 51.205], [13.008, 51.205], [13.008, 51.207], [13.005, 51.207], [13.005, 51.205]];
const furnish = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [
  command({ t: 'gruppe', gruppe: { id: 'nord', name: 'Nord', color: 0, base_rev: 0 } }),
  command({ t: 'gebiet', gebiet: { id: 'a1', art: 'austeilen', gruppe: 'nord', name: 'Nordstadt', ring, base_rev: 0 } }),
] } });
is(furnish.status, 200, 'push answered');
is(furnish.json.answers.map((a) => a.verdict.t), ['accepted', 'accepted'], 'both commands accepted');
is((await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: member, body: { commands: [command({ t: 'gruppe', gruppe: { id: 'x', name: 'X', color: 0, base_rev: 0 } })] } })).json.answers[0].verdict.reason.code, 'forbidden', 'a member makes no Gruppe');
const snap = await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: member });
ok(snap.json.world.gebiete.a1, 'the member sees the Gebiet');

// 3. two devices on sockets: the beat gathers what they send and stores it as one
const kim = socket(aktion, owner), mio = socket(aktion, member);
await Promise.all([kim.opened, mio.opened]);
const hello = await until('hello', () => of(mio.inbox, 'hello')[0]);
is([hello.pace_ms, hello.you.access.grants[0].role], [4000, 'member'], 'hello with the beat and the rights');
kim.send({ t: 'subscribe' });
mio.send({ t: 'subscribe' });
await until('both subscribed', () => of(kim.inbox, 'presence').some((p) => p.online.length === 2));
const sent = Date.now();
mio.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:1', status: 'completed', op: stamp('mio') }, { key: 'h:2', status: 'later', op: stamp('mio') }] })] });
kim.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:3', status: 'not-deliverable', op: stamp('kim') }] })] });
const answered = await until('answers with the beat', () => of(mio.inbox, 'answers')[0]);
const waited = Date.now() - sent;
is(answered.answers[0].verdict.t, 'accepted', 'marks accepted');
await until('kim hears mio', () => entries(kim.inbox).some((e) => e.event.t === 'mark-set' && e.event.key === 'h:1'));
const heads = new Set([...of(kim.inbox, 'answers'), answered].map((a) => a.head));
is(heads.size, 1, 'both devices answered with the same position: one beat, one row');
ok(waited <= 4600, `answered within one beat (${waited} ms)`);
console.log(`  answer after ${waited} ms (beat 4000 ms)`);
const progress = await until('progress after the beat', () => of(kim.inbox, 'progress').find((p) => p.tallies.a1 && p.tallies.a1.houses.some((n) => n > 0)));
is(progress.tallies.a1.houses, [0, 1, 1, 1], 'how far the Gebiet is, told to who may read it');

// 4. pieces of map in Workers KV: named by their bytes, written by who may draw, read by anyone who can name them. The edge checks the name
//    and the head of a piece, not the whole of it (10 ms of CPU); a device reads a piece whole when it loads it.
const piece = Buffer.from(JSON.stringify({ v: 1, cell: { x: 433, y: 2560 }, engine: 'e2e', streets: [], houses: [] }));
const name = createHash('sha256').update(piece).digest('hex');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: member })).status, 403, 'a member uploads no map');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece })).status, 401, 'nor does nobody');
is((await call('PUT', `/v7/pieces/${'0'.repeat(64)}`, { raw: piece, cookie: owner })).status, 422, 'bytes that are not their name');
const headless = Buffer.from(JSON.stringify({ cell: { x: 433, y: 2560 }, v: 1, engine: 'e2e', streets: [], houses: [] }));
is((await call('PUT', `/v7/pieces/${createHash('sha256').update(headless).digest('hex')}`, { raw: headless, cookie: owner })).status, 422, 'bytes of their name without the head of a piece');
const notPiece = Buffer.from('{"x":1}');
const notPieceName = (await import('node:crypto')).createHash('sha256').update(notPiece).digest('hex');
is((await call('PUT', `/v7/pieces/${notPieceName}`, { raw: notPiece, cookie: owner })).status, 422, 'bytes of the right name that are no piece');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: owner })).status, 201, 'uploaded');
is((await call('PUT', `/v7/pieces/${name}`, { raw: piece, cookie: owner })).status, 200, 'the same again writes nothing');
const got = await call('GET', `/v7/pieces/${name}`);
ok(got.status === 200 && got.bytes.equals(piece), 'read back without signing in, byte for byte');
ok(got.headers.get('cache-control').includes('immutable'), 'and kept for good');
is((await call('GET', '/v7/pieces/abc')).status, 404, 'what is not a name');

// 5. the map pinned: the rules of the Aktion take exactly the cells of the outline
const pinned = await call('POST', `/v6/aktionen/${aktion}/push`, { cookie: owner, body: { commands: [command({ t: 'map-pin', gebiet: 'a1', base_rev: 1, map: { pins: [{ cell: { x: 433, y: 2560 }, name }], engine: 'e2e', houses: 0 } })] } });
is(pinned.json.answers[0].verdict.t, 'accepted', 'map pinned');
await until('the pin reaches the member', () => entries(mio.inbox).some((e) => e.event.t === 'gebiet-set' && e.event.gebiet.map?.pins?.[0]?.name === name));

// 6. the object sleeps with the devices connected, and wakes for the next frame
console.log('  waiting for the Durable Object to sleep (12 s)');
await sleep(12_000);
mio.inbox.splice(0);
mio.send({ t: 'commands', commands: [command({ t: 'marks', gebiet: 'a1', marks: [{ key: 'h:4', status: 'completed', op: stamp('mio') }] })] });
await until('answer after the sleep', () => of(mio.inbox, 'answers')[0]);
await until('news after the sleep (the sockets kept who they are)', () => entries(kim.inbox).some((e) => e.event.key === 'h:4'));

// 7. rights that end close the connections they let in
const people = (await call('GET', `/v6/aktionen/${aktion}/people`, { cookie: owner })).json.people;
const grant = people.find((p) => p.display_name === 'Mio').grant_id;
is((await call('DELETE', `/v6/grants/${grant}`, { cookie: owner })).status, 200, 'the grant ends');
const closed = await Promise.race([mio.closed, sleep(5000).then(() => 'still open')]);
ok(closed !== 'still open', 'the member is disconnected');
ok(of(mio.inbox, 'error').length > 0, 'and told why');
ok(kim.ws.readyState === WebSocket.OPEN, 'the owner stays');
is((await call('GET', `/v6/aktionen/${aktion}/snapshot`, { cookie: member })).status, 404, 'and the way in is gone');

// signing one device out ends that device's connection and no other (the directory's kick rule, in the Durable Object)
const again = await call('POST', '/v6/session/password', { body: { handle: KIM, password: PASSWORD, label: 'Tablet' } });
is(again.status, 200, 'the owner signs in on a second device');
const tablet = socket(aktion, again.cookie);
await tablet.opened;
is((await call('POST', '/v6/session/logout', { body: {}, cookie: again.cookie })).status, 200, 'and signs that device out');
// ended by the server: its close frame arrived (CLOSING or CLOSED; the local proxy may hold the TCP end back), after the reason
await until('the server closes the tablet', () => tablet.ws.readyState >= WebSocket.CLOSING, 5000);
ok(of(tablet.inbox, 'error').length > 0, 'its connection ends, told why');
await sleep(500);
ok(kim.ws.readyState === WebSocket.OPEN, 'the first device stays connected');

// the map routes of 6 are gone from the edge: maps are pieces in KV (/v7/pieces)
for (const path of [`/v6/aktionen/${aktion}/gebiete/g1/map`, `/v6/maps/${'a'.repeat(32)}`]) {
  is((await call('GET', path, { cookie: owner })).status, 404, `${path} is gone`);
  is((await call('POST', path, { body: {}, cookie: owner })).status, 404, `POST ${path} is gone`);
}

kim.ws.close();
console.log(`edge flow: ${checks} checks passed`);

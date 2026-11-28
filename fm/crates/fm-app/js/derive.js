// The main thread's side of the background thread (web/derive-worker.js): one worker, started when first needed, jobs by number.
let worker = null;
let next = 0;
const waiting = new Map();

function start() {
  if (worker) return worker;
  worker = new Worker(new URL('/derive-worker.js', location.href), { type: 'module' });
  worker.onmessage = (e) => {
    const job = waiting.get(e.data.id);
    if (!job) return;
    waiting.delete(e.data.id);
    if (e.data.error) job.reject(new Error(e.data.error));
    else if (e.data.ground !== undefined) job.resolve(e.data.ground);
    else job.resolve({ bytes: new Uint8Array(e.data.bytes), name: e.data.name });
  };
  // a worker that cannot start or dies fails every job it holds; the next job starts a new one
  worker.onerror = (e) => {
    e.preventDefault();
    for (const job of waiting.values()) job.reject(new Error('worker'));
    waiting.clear();
    worker.terminate();
    worker = null;
  };
  return worker;
}

export function supported() {
  return typeof Worker === 'function';
}

// answer: the bytes of the source's answer, or null for the made-up source. Resolves to { bytes, name }.
export function derive(answer, x, y) {
  return new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    if (answer) {
      const copy = answer.slice();
      start().postMessage({ id, x, y, answer: copy.buffer }, [copy.buffer]);
    } else {
      start().postMessage({ id, x, y });
    }
  });
}

// The pieces of a Gebiet (Uint8Arrays, a view into the app's memory: copied here), their names and the outline (JSON). Resolves to the
// Gebiet as JSON text: its houses and streets, and the derivation that made them.
export function ground(names, ring, pieces) {
  return new Promise((resolve, reject) => {
    const id = next++;
    waiting.set(id, { resolve, reject });
    const copies = pieces.map((p) => p.slice());
    start().postMessage({ id, kind: 'ground', names, ring, pieces: copies.map((c) => c.buffer) }, copies.map((c) => c.buffer));
  });
}

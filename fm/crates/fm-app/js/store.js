// The device's large store: IndexedDB, one object store of texts by key. What the app keeps of an Aktion (its copy of the server's state)
// can be many megabytes, more than localStorage holds; the outbox stays in localStorage, which is written at once.
let opened = null;

function db() {
  if (!opened) {
    opened = new Promise((resolve, reject) => {
      const req = indexedDB.open('fm7', 1);
      req.onupgradeneeded = () => req.result.createObjectStore('kept');
      req.onsuccess = () => {
        const d = req.result;
        // another tab with a newer app: let it upgrade, open again next time
        d.onversionchange = () => { d.close(); opened = null; };
        resolve(d);
      };
      req.onerror = () => { opened = null; reject(req.error); };
      req.onblocked = () => { opened = null; reject(new Error('blocked')); };
    });
  }
  return opened;
}

function ask(mode, act) {
  return db().then((d) => new Promise((resolve, reject) => {
    const tx = d.transaction('kept', mode);
    const req = act(tx.objectStore('kept'));
    // a write counts once its transaction is committed, not when the request succeeds
    tx.oncomplete = () => resolve(req.result ?? null);
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error ?? new Error('abort'));
  }));
}

export function supported() {
  return typeof indexedDB === 'object' && indexedDB !== null;
}

export function put(key, text) {
  return ask('readwrite', (s) => s.put(text, key));
}

export function get(key) {
  return ask('readonly', (s) => s.get(key)).then((v) => (typeof v === 'string' ? v : null));
}

export function remove(key) {
  return ask('readwrite', (s) => s.delete(key));
}

// Every key that starts with `prefix` (what one person kept on this device).
export function removePrefix(prefix) {
  return ask('readwrite', (s) => s.delete(IDBKeyRange.bound(prefix, prefix + '￿')));
}

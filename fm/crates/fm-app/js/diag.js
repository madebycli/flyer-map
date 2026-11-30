// What the browser can tell about itself, for the diagnostics (Rust decides what is kept and shown). Nothing here leaves the device.

// the device: browser and version (not the full user agent), screen, cores, memory, network kind, graphics, storage
export function device() {
  const ua = navigator.userAgent;
  const m = /(Firefox|Edg|OPR|SamsungBrowser|Chrome|CriOS|Version)\/(\d+)/.exec(ua);
  const browser = m ? `${m[1] === 'Version' ? 'Safari' : m[1] === 'CriOS' ? 'Chrome iOS' : m[1] === 'Edg' ? 'Edge' : m[1]} ${m[2]}` : 'unbekannt';
  const os = /Android/.test(ua) ? 'Android' : /iPhone|iPad|iPod/.test(ua) ? 'iOS' : /Mac OS X/.test(ua) ? 'macOS' : /Windows/.test(ua) ? 'Windows' : /Linux/.test(ua) ? 'Linux' : 'unbekannt';
  let gpu = '';
  try {
    const gl = document.createElement('canvas').getContext('webgl');
    const ext = gl && gl.getExtension('WEBGL_debug_renderer_info');
    gpu = ext ? String(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL)).slice(0, 60) : gl ? 'WebGL' : 'kein WebGL';
  } catch { gpu = 'unbekannt'; }
  const c = navigator.connection;
  return {
    browser, os, gpu,
    viewport: `${innerWidth}×${innerHeight}`, dpr: devicePixelRatio,
    cores: navigator.hardwareConcurrency || 0, memory_gb: navigator.deviceMemory || 0,
    connection: c ? `${c.effectiveType || ''}${c.saveData ? ' sparen' : ''}` : '',
    online: navigator.onLine, standalone: matchMedia('(display-mode: standalone)').matches,
  };
}

export async function storage() {
  try { const e = await navigator.storage.estimate(); return [e.usage || 0, e.quota || 0]; } catch { return [0, 0]; }
}

export function heap() {
  const m = performance.memory;
  return m ? [m.usedJSHeapSize, m.jsHeapSizeLimit] : [0, 0];
}

// long tasks (over 50 ms of blocked main thread), counted from the start; `onLong(ms)` hears each
export function watchLongTasks(onLong) {
  try { new PerformanceObserver((l) => { for (const e of l.getEntries()) onLong(e.duration); }).observe({ type: 'longtask', buffered: true }); return true; } catch { return false; }
}

// frames: while on, every frame's gap goes to `onFrame(ms)`; `stop()` ends it
let raf = 0;
export function frames(on, onFrame) {
  cancelAnimationFrame(raf); raf = 0;
  if (!on) return;
  let last = performance.now();
  const tick = (t) => { onFrame(t - last); last = t; raf = requestAnimationFrame(tick); };
  raf = requestAnimationFrame(tick);
}

// script errors and refused promises the app did not catch: only their kind and where (Rust redacts again)
export function watchErrors(onError) {
  addEventListener('error', (e) => onError('error', String(e.message || ''), `${String(e.filename || '').split('/').pop()}:${e.lineno || 0}`));
  addEventListener('unhandledrejection', (e) => onError('rejection', String((e.reason && e.reason.message) || e.reason || ''), ''));
}

export function now() { return performance.now(); }

// a file to keep: the report as JSON
export function download(name, text) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
  a.download = name; a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

// the life of the page: hidden or shown (an app in the background stops its timers and its connections), the network gone or back, the
// kind of network changed, the page frozen or put back; `onState(kind, detail)` hears each
export function watchPage(onState) {
  const net = () => { const c = navigator.connection; return c ? `${c.effectiveType || ''}${c.saveData ? ' sparen' : ''}` : ''; };
  document.addEventListener('visibilitychange', () => onState(document.visibilityState === 'hidden' ? 'hidden' : 'visible', ''));
  addEventListener('online', () => onState('online', net()));
  addEventListener('offline', () => onState('offline', ''));
  addEventListener('pagehide', (e) => onState('pagehide', e.persisted ? 'bfcache' : ''));
  addEventListener('pageshow', (e) => { if (e.persisted) onState('pageshow', 'bfcache'); });
  document.addEventListener('freeze', () => onState('freeze', ''));
  document.addEventListener('resume', () => onState('resume', ''));
  if (navigator.connection) navigator.connection.addEventListener('change', () => onState('network', net()));
}

// what the page is now: shown, and with a network
export function pageNow() {
  return [document.visibilityState !== 'hidden', navigator.onLine];
}

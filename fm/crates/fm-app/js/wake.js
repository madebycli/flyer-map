// Keep the screen on while marking (the street is no place for a phone that goes dark). The browser lets go when the page is hidden; it is
// asked again when the page comes back, as long as it is wanted.
let lock = null;
let wanted = false;
export function supported() { return 'wakeLock' in navigator; }
export async function keepOn(on) {
  wanted = on;
  try {
    if (on && !lock) { lock = await navigator.wakeLock.request('screen'); lock.addEventListener('release', () => { lock = null; }); }
    if (!on && lock) { await lock.release(); lock = null; }
  } catch { lock = null; }
  return !!lock;
}
document.addEventListener('visibilitychange', () => { if (wanted && document.visibilityState === 'visible') keepOn(true); });

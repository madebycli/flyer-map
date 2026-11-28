// Where the device is: the browser's position, watched while the person wants it shown. Errors come as the numbers of the Geolocation API
// (1 not allowed, 2 not available, 3 too slow), 0 when the browser has none.
export function watch(onFix, onFail) {
  if (!('geolocation' in navigator)) {
    queueMicrotask(() => onFail(0));
    return -1;
  }
  return navigator.geolocation.watchPosition(
    (p) => onFix(p.coords.longitude, p.coords.latitude, p.coords.accuracy ?? 0),
    (e) => onFail(e.code ?? 2),
    { enableHighAccuracy: true, maximumAge: 5000, timeout: 20000 },
  );
}

export function clear(id) {
  if (id >= 0 && 'geolocation' in navigator) navigator.geolocation.clearWatch(id);
}

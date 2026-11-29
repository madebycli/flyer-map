// The thin bridge between the app (Rust, src/map/bridge.rs) and MapLibre GL JS, which is used as it is. No app logic here: styles, layers and
// data come from Rust as JSON; this file calls MapLibre and hands back plain numbers. MapLibre is loaded on first use from vendor/.
let ml = null;

export async function load() {
  if (!ml) ml = await import(new URL('vendor/maplibre-gl.mjs', document.baseURI).href);
  return ml.getVersion ? ml.getVersion() : '';
}

export function create(container, style, lng, lat, zoom) {
  const map = new ml.Map({
    container, style: asStyle(style), center: [lng, lat], zoom, attributionControl: false, fadeDuration: 0, pitchWithRotate: false,
    maxPitch: 0, clickTolerance: 6, pixelRatio: Math.min(devicePixelRatio || 1, 2),
  });
  // marking is made of taps and strokes: tap-then-drag zoom is off (pinch and rotate stay)
  map.touchZoomRotate?._tapDragZoom?.disable?.();
  map.on('styleimagemissing', (e) => { if (!map.hasImage(e.id)) map.addImage(e.id, { width: 1, height: 1, data: new Uint8Array(4) }); });
  if (location.search.includes('debug')) window.__fmMap = map;
  return map;
}

/** `style.load`, `idle`, `moveend`, `movestart`: cb(); `click`: cb(x, y). */
export function on(map, name, cb) {
  if (name === 'click') map.on('click', (e) => cb(e.point.x, e.point.y));
  else map.on(name, () => cb());
}

export function setStyle(map, style) { map.setStyle(asStyle(style)); }
/** A style comes as JSON, or as the address of one (the base map). */
function asStyle(style) { return style.startsWith('http') ? style : JSON.parse(style); }
export function ready(map) { return !!map.isStyleLoaded() && !!map.getSource('fm-areas'); }
export function addSource(map, id, json) { if (!map.getSource(id)) map.addSource(id, JSON.parse(json)); }
export function addLayer(map, json) { const l = JSON.parse(json); if (!map.getLayer(l.id)) map.addLayer(l); }
export function setData(map, id, json) { map.getSource(id)?.setData(JSON.parse(json)); }

/** Feature-state `name = value` for many keys (joined by "\n") of a source. */
export function setState(map, source, keys, name, value) {
  if (!map.getSource(source)) return;
  for (const id of keys.split('\n')) if (id) map.setFeatureState({ source, id }, { [name]: value });
}
export function clearState(map, source) { if (map.getSource(source)) map.removeFeatureState({ source }); }

export function unproject(map, x, y) { const l = map.unproject([x, y]); return new Float64Array([l.lng, l.lat]); }
export function project(map, lng, lat) { const p = map.project([lng, lat]); return new Float64Array([p.x, p.y]); }
/** `[lng, lat, zoom, bearing]`. */
export function view(map) { const c = map.getCenter(); return new Float64Array([c.lng, c.lat, map.getZoom(), map.getBearing()]); }
/** Does the mouse move the map? Off while a stroke tool is in the hand (the mouse draws then). */
export function dragPan(map, on) {
  map.dragPan.enable();
  if (on) map.dragPan._mousePan.enable(); else map.dragPan._mousePan.disable();
}

/**
 * Do fingers move the map? Off only while a finger draws (taken by a stroke tool after resting); a second finger ends the drawing and turns
 * it back on (`strokes.rs`), so two fingers always move the map. MapLibre's touch pan asks `_shouldBePrevented` (its rule for cooperative
 * gestures) on every move.
 */
export function fingerPan(map, on) {
  const touch = map.dragPan._touchPan;
  if (on) delete touch._shouldBePrevented; else touch._shouldBePrevented = () => true;
}

export function zoomBy(map, delta) { map.zoomTo(map.getZoom() + delta, { duration: 200 }); }
export function resetNorth(map) { map.resetNorth({ duration: 300 }); }
export function fit(map, w, s, e, n, top, right, bottom, left, animate) {
  map.fitBounds([[w, s], [e, n]], { padding: { top, right, bottom, left }, duration: animate ? 600 : 0, maxZoom: 17.5 });
}
export function flyTo(map, lng, lat, zoom) { map.easeTo({ center: [lng, lat], zoom, duration: 500 }); }
export function resize(map) { map.resize(); }
export function canvas(map) { return map.getCanvasContainer(); }
/** `[width, height]` of the map on screen (CSS pixels). */
export function size(map) { const c = map.getContainer(); return new Float64Array([c.clientWidth, c.clientHeight]); }

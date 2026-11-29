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
export function dragPan(map, on) { if (on) map.dragPan.enable(); else map.dragPan.disable(); }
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

/**
 * The lasso as it is drawn, filled (as in v5): on a canvas of its own in screen pixels over the map, not in a map layer, because a map fill
 * cannot draw a loop that crosses itself (it came out torn and in layers, Plan 064 B2). Even-odd fill, the rule the houses are chosen by;
 * the accent colour of the app (U10). `lnglat`: [lng, lat, lng, lat, ...]; empty clears it.
 */
export function lassoInk(map, lnglat) {
  const box = map.getContainer();
  let el = box.querySelector(':scope > canvas.fm-ink');
  if (!lnglat.length && !el) return;
  if (!el) {
    el = document.createElement('canvas');
    el.className = 'fm-ink';
    el.setAttribute('aria-hidden', 'true');
    el.style.cssText = 'position:absolute;left:0;top:0;pointer-events:none;z-index:1';
    box.appendChild(el);
  }
  const w = box.clientWidth, h = box.clientHeight, dpr = Math.min(devicePixelRatio || 1, 3);
  if (el.width !== Math.round(w * dpr) || el.height !== Math.round(h * dpr)) { el.width = Math.round(w * dpr); el.height = Math.round(h * dpr); el.style.width = `${w}px`; el.style.height = `${h}px`; }
  const g = el.getContext('2d');
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.clearRect(0, 0, w, h);
  if (lnglat.length < 4) return;
  const pts = [];
  for (let i = 0; i + 1 < lnglat.length; i += 2) pts.push(map.project([lnglat[i], lnglat[i + 1]]));
  const color = getComputedStyle(box).getPropertyValue('--primary').trim() || '#006b56';
  const path = () => { g.beginPath(); pts.forEach((p, i) => (i ? g.lineTo(p.x, p.y) : g.moveTo(p.x, p.y))); };
  g.lineJoin = 'round'; g.lineCap = 'round';
  if (pts.length >= 3) { path(); g.closePath(); g.globalAlpha = 0.2; g.fillStyle = color; g.fill('evenodd'); g.globalAlpha = 1; }
  g.strokeStyle = color; g.lineWidth = 3;
  path(); g.stroke();
}

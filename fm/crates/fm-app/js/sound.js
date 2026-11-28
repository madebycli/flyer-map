// A short, quiet tone that says what was set (for phones that cannot vibrate, such as iPhones). Web Audio, made on first use: a tap is
// a user gesture, so the browser lets it play.
let audio = null;

const TONES = {
  done: [[880, 0.06]],
  later: [[660, 0.05], [660, 0.05]],
  nope: [[220, 0.12]],
  open: [[520, 0.03]],
};

export function play(kind) {
  const Ctx = window.AudioContext || window.webkitAudioContext;
  if (!Ctx) return;
  audio ??= new Ctx();
  if (audio.state === 'suspended') audio.resume();
  let at = audio.currentTime;
  for (const [hz, s] of TONES[kind] ?? TONES.done) {
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    osc.frequency.value = hz;
    gain.gain.setValueAtTime(0.0001, at);
    gain.gain.exponentialRampToValueAtTime(0.08, at + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + s);
    osc.connect(gain).connect(audio.destination);
    osc.start(at);
    osc.stop(at + s + 0.02);
    at += s + 0.05;
  }
  if (location.search.includes('debug')) window.__fmSounds = (window.__fmSounds ?? 0) + 1;
}

export function canVibrate() {
  return typeof navigator.vibrate === 'function';
}

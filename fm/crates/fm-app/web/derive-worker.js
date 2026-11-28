// The background thread: derives the piece of a cell with fm-derive (its own small WebAssembly), so the map never waits for it.
// In: { id, x, y, answer? } (answer: the bytes of the source's answer; none for the made-up source). Out: { id, bytes, name } or { id, error }.
import init, { derive, made_up, name_of } from './fm_derive.js';

const ready = init();
self.onmessage = async (e) => {
  const { id, x, y, answer } = e.data;
  try {
    await ready;
    const bytes = answer ? derive(new Uint8Array(answer), x, y) : made_up(x, y);
    const name = name_of(bytes);
    self.postMessage({ id, bytes: bytes.buffer, name }, [bytes.buffer]);
  } catch (err) {
    self.postMessage({ id, error: String(err?.message ?? err) });
  }
};

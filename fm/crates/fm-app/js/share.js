// Handing a link on: the phone's share sheet where there is one, else the clipboard. Answers "shared", "copied" or "" (nothing happened).
export async function shareLink(url, title) {
  if (navigator.share) {
    try { await navigator.share({ url, title }); return 'shared'; } catch (e) { if (e && e.name === 'AbortError') return ''; }
  }
  try { await navigator.clipboard.writeText(url); return 'copied'; } catch { return ''; }
}

// The code a link brought along (`#code=ABCDE-FGHJK`), taken out of the address so that it is not kept in the history.
export function codeFromLink() {
  const m = /(?:^|[#&])code=([A-Za-z0-9-]{10,12})/.exec(location.hash);
  if (!m) return '';
  history.replaceState(null, '', location.pathname + location.search);
  return m[1];
}

// Copy text (the diagnostics report): true when it worked.
export async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}

// Let the person pick a file (a template) and read it as text. Answers null when nothing was picked, and "\0" for a file far too large to be
// what is asked for (it is not read). The input is put into the page for the moment it is needed (a browser opens its picker only for one
// that is there) and taken out again.
export function pickFile(accept, maxBytes) {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    input.hidden = true;
    const done = (value) => { input.remove(); resolve(value); };
    input.addEventListener('cancel', () => done(null));
    input.addEventListener('change', () => {
      const file = input.files && input.files[0];
      if (!file) return done(null);
      if (file.size > maxBytes) return done('\0');
      file.text().then(done, () => done(null));
    });
    document.body.append(input);
    input.click();
  });
}

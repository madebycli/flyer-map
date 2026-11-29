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

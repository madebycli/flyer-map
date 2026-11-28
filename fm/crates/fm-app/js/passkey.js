// The thin bridge between the app (Rust, src/core/passkey.rs) and the browser's passkeys (WebAuthn). No decision here: the server makes
// the options and checks the answer; this file only turns base64url into bytes and back, as the browser API wants them.
const bytes = (b64) => Uint8Array.from(atob(b64.replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((b64.length + 3) % 4)), (c) => c.charCodeAt(0));
const b64 = (buf) => btoa(String.fromCharCode(...new Uint8Array(buf))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

export function supported() { return !!(window.PublicKeyCredential && navigator.credentials); }

/** Make a passkey with the server's options; answers the JSON the server's `register` takes. */
export async function create(options) {
  const o = JSON.parse(options);
  o.challenge = bytes(o.challenge);
  o.user.id = bytes(o.user.id);
  o.excludeCredentials = (o.excludeCredentials || []).map((c) => ({ ...c, id: bytes(c.id) }));
  const cred = await navigator.credentials.create({ publicKey: o });
  return JSON.stringify({ client_data_json: b64(cred.response.clientDataJSON), attestation_object: b64(cred.response.attestationObject) });
}

/** Sign in with a passkey; answers the JSON the server's `session/passkey` takes. */
export async function get(options) {
  const o = JSON.parse(options);
  o.challenge = bytes(o.challenge);
  const cred = await navigator.credentials.get({ publicKey: o });
  return JSON.stringify({
    credential_id: b64(cred.rawId), client_data_json: b64(cred.response.clientDataJSON),
    authenticator_data: b64(cred.response.authenticatorData), signature: b64(cred.response.signature),
  });
}

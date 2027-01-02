// `?view=X,Y,scale` in the address bar (#41): the live URL state and share links.
//
// X, Y: view centre in pyramid px at the deepest level (x right, y down), rounded to whole px;
// scale: world px per CSS px, at most 3 decimals. `src/platform.rs` reads the same format on
// load. The query string is edited raw, one param at a time (as the language switch does), so
// the other params stay as they are and the commas are not encoded to %2C.

/** `x,y,scale` for the `view` param. */
export function formatView(x, y, scale) {
  const r = (v) => String(Math.round(v) || 0); // no "-0"
  return `${r(x)},${r(y)},${Number(scale.toFixed(3))}`;
}

/** `[x, y, scale]` from a `view` param, or null (three finite numbers, scale > 0). */
export function parseView(v) {
  const raw = String(v ?? '');
  if (raw.length > 256) return null;
  const parts = raw.split(',', 4);
  if (parts.length !== 3) return null;
  const f = parts.map((s) => (s.trim() === '' ? NaN : Number(s)));
  return f.every(Number.isFinite) && f[2] > 0 ? f : null;
}

/** The raw value of `key` in a query string, or null. */
export function getParam(search, key) {
  for (const p of search.replace(/^\?/, '').split('&')) {
    const i = p.indexOf('=');
    if ((i < 0 ? p : p.slice(0, i)) === key) return i < 0 ? '' : p.slice(i + 1);
  }
  return null;
}

/**
 * `search` with `key=value` set (in place if it was there, else appended) or removed when
 * `value` is null. Returns `?...` or `''`.
 */
export function withParam(search, key, value) {
  const parts = search.replace(/^\?/, '').split('&').filter(Boolean);
  const at = parts.findIndex((p) => p === key || p.startsWith(`${key}=`));
  const kept = parts.filter((p) => !(p === key || p.startsWith(`${key}=`)));
  if (value != null) kept.splice(at < 0 ? kept.length : at, 0, `${key}=${value}`);
  return kept.length ? `?${kept.join('&')}` : '';
}

// Device tier detection (#70): detects constrained mobile devices so the viewer can cap DPR,
// tile cache size, and per-frame GPU texture uploads automatically without changing desktop or
// mid-range behaviour.

export const LOW_END_GPU_RE = /\b(?:mali-g(?:3\d|5\d)|powervr|adreno\s*(?:[1-5]\d\d|60\d|61\d))\b/i;

export function detectDeviceTier({
  search = '',
  coarse = false,
  viewportMin = 0,
  deviceMemory,
  hardwareConcurrency,
  renderer = '',
} = {}) {
  const tier = new URLSearchParams(String(search).replace(/^\?/, '')).get('tier');
  if (tier === 'low' || tier === 'standard') return tier;

  const mobile = Boolean(coarse) || (Number.isFinite(viewportMin) && viewportMin > 0 && viewportMin < 600);
  if (!mobile) return 'standard';

  const lowMem = typeof deviceMemory === 'number' && Number.isFinite(deviceMemory) && deviceMemory > 0 && deviceMemory <= 4;
  const lowCpu = typeof hardwareConcurrency === 'number' && Number.isFinite(hardwareConcurrency) && hardwareConcurrency > 0 && hardwareConcurrency <= 4;
  const lowGpu = typeof renderer === 'string' && LOW_END_GPU_RE.test(renderer);
  return (lowMem || lowCpu || lowGpu) ? 'low' : 'standard';
}

let cachedWebGL2 = null;

function probeGlRenderer() {
  let gl = null;
  try {
    const c = document.createElement('canvas');
    gl = c.getContext('webgl2');
    cachedWebGL2 = Boolean(gl);
    if (!gl) gl = c.getContext('webgl');
    if (!gl) return '';
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    return ext ? String(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) || '') : '';
  } catch {
    if (cachedWebGL2 === null) cachedWebGL2 = false;
    return '';
  } finally {
    try { gl?.getExtension('WEBGL_lose_context')?.loseContext(); } catch { /* ignore */ }
  }
}

export function hasWebGL2Support() {
  if (cachedWebGL2 !== null) return cachedWebGL2;
  let gl = null;
  try {
    gl = document.createElement('canvas').getContext('webgl2');
    cachedWebGL2 = Boolean(gl);
  } catch {
    cachedWebGL2 = false;
  } finally {
    try { gl?.getExtension('WEBGL_lose_context')?.loseContext(); } catch { /* ignore */ }
  }
  return cachedWebGL2;
}

export function detectBrowserTier() {
  const explicit = new URLSearchParams(location.search).get('tier');
  if (explicit === 'low' || explicit === 'standard') return explicit;
  let coarse = false;
  try { coarse = matchMedia('(pointer: coarse)').matches; } catch { /* ignore */ }
  const viewportMin = Math.min(window.innerWidth || 0, window.innerHeight || 0);
  const mobile = coarse || (viewportMin > 0 && viewportMin < 600);
  if (!mobile) return 'standard';
  const deviceMemory = navigator.deviceMemory;
  const hardwareConcurrency = navigator.hardwareConcurrency;
  const lowMem = typeof deviceMemory === 'number' && Number.isFinite(deviceMemory) && deviceMemory > 0 && deviceMemory <= 4;
  const lowCpu = typeof hardwareConcurrency === 'number' && Number.isFinite(hardwareConcurrency) && hardwareConcurrency > 0 && hardwareConcurrency <= 4;
  if (lowMem || lowCpu) return 'low';
  return detectDeviceTier({
    search: location.search,
    coarse,
    viewportMin,
    deviceMemory,
    hardwareConcurrency,
    renderer: probeGlRenderer(),
  });
}

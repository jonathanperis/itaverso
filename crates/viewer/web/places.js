// Clickable buildings (#42): the places data, the hit test, the highlight and the info panel.
//
// * Data: `assets/places/` from tools/places/build_places.py. `index.json` lists the 2048 px
//   regions of the pyramid that have features; a region file (`c/<cx>_<cy>.json`) is fetched
//   the first time the view comes near it. `ids.json` (OSM id -> region) is only read for a
//   `?b=` link whose building is not in view.
// * Coordinates are pyramid px at the deepest level (x right, y down), like `?view=`. A
//   building is its ground footprint `g` (h = 0, docs/grid.md) and `h`, the px its roof sits
//   up the screen: the drawn building is the footprint swept up by `h`, and that is what a tap
//   hits.
// * The wasm reports a single tap with `itaverso.tap(x, y, scale)` after the double-tap window
//   (src/camera.rs), so a double tap never opens the panel. A tap on a building selects it, a
//   tap on empty map (or Esc) closes the panel.
// * The highlight is an SVG over the canvas that follows `itaverso.view()`; nothing is drawn
//   until something is selected.

const REACH_CSS = 14; // how far from a POI point a finger may land, CSS px
const SVG = 'http://www.w3.org/2000/svg';

// ---------------------------------------------------------------- pure helpers (tested in smoke.mjs)

/** Even-odd point in polygon over all rings (`[[x, y], ...]`, outer rings and holes). */
export function inRings(x, y, rings) {
  let inside = false;
  for (const r of rings) {
    for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
      const [xi, yi] = r[i];
      const [xj, yj] = r[j];
      if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
    }
  }
  return inside;
}

/**
 * Whether (x, y) lies on the drawn building: its footprint swept `h` px up the screen. True
 * when the vertical segment from (x, y) down to (x, y + h) meets the footprint.
 */
export function inSwept(x, y, rings, h) {
  if (inRings(x, y, rings)) return true;
  if (!(h > 0)) return false;
  if (inRings(x, y + h, rings)) return true;
  for (const r of rings) {
    for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
      const [ax, ay] = r[j];
      const [bx, by] = r[i];
      if ((ax > x) === (bx > x)) continue;
      const yi = ay + ((x - ax) * (by - ay)) / (bx - ax);
      if (yi >= y && yi <= y + h) return true;
    }
  }
  return false;
}

/** Adds the derived fields the hit test uses (bounding box with the roof, area, depth). */
export function prepare(f) {
  if (f.bb) return f;
  if (f.g) {
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    let area = 0;
    let cy = 0;
    for (const r of f.g) {
      for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
        const [x, y] = r[i];
        x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
        area += r[j][0] * y - x * r[j][1];
        cy += y;
      }
    }
    f.bb = [x0, y0 - (f.h || 0), x1, y1];
    f.area = Math.abs(area / 2);
    f.cy = cy / f.g.reduce((n, r) => n + r.length, 0);
  } else {
    f.bb = [f.p[0], f.p[1], f.p[0], f.p[1]];
    f.area = 0;
    f.cy = f.p[1];
  }
  return f;
}

/**
 * The feature under pyramid point (x, y) at `scale` (world px per CSS px), or null:
 * a POI point within a finger's reach first, then the frontmost building whose drawn shape
 * holds the point (lowest on screen, so nearest the camera), then the smallest open area.
 */
export function hitTest(features, x, y, scale, reachCss = REACH_CSS) {
  const reach = reachCss * scale;
  let point = null;
  let pd = Infinity;
  let bldg = null;
  let area = null;
  for (const f of features) {
    prepare(f);
    const [x0, y0, x1, y1] = f.bb;
    if (f.p) {
      const d = Math.hypot(f.p[0] - x, f.p[1] - y);
      if (d <= reach && d < pd) { point = f; pd = d; }
      continue;
    }
    if (x < x0 || x > x1 || y < y0 || y > y1) continue;
    if (f.b) {
      if (inSwept(x, y, f.g, f.h || 0) && (!bldg || f.cy > bldg.cy || (f.cy === bldg.cy && f.area < bldg.area))) bldg = f;
    } else if (inRings(x, y, f.g) && (!area || f.area < area.area)) {
      area = f;
    }
  }
  return point ?? bldg ?? area;
}

/** Region keys (`cx_cy`) a rectangle of pyramid px touches. */
export function regionKeys(x0, y0, x1, y1, size) {
  const out = [];
  for (let cy = Math.max(0, Math.floor(y0 / size)); cy <= Math.floor(y1 / size); cy++) {
    for (let cx = Math.max(0, Math.floor(x0 / size)); cx <= Math.floor(x1 / size); cx++) out.push(`${cx}_${cy}`);
  }
  return out;
}

/** `w123` -> https://www.openstreetmap.org/way/123 (null for anything else). */
export function osmUrl(id) {
  const m = /^([nwr])(\d+)$/.exec(String(id));
  return m ? `https://www.openstreetmap.org/${{ n: 'node', w: 'way', r: 'relation' }[m[1]]}/${m[2]}` : null;
}

/** Whether `id` looks like an OSM id the data uses (`?b=` is checked with this). */
export const validId = (id) => /^[nwr]\d{1,12}$/.test(String(id ?? ''));

// ---------------------------------------------------------------- words
// [pt, en]. Values not listed fall back to their key's word ("Comércio" for any shop).
const TYPES = {
  building: {
    yes: ['Edificação', 'Building'], house: ['Casa', 'House'], apartments: ['Prédio de apartamentos', 'Apartment building'],
    residential: ['Residência', 'Residential building'], commercial: ['Prédio comercial', 'Commercial building'],
    retail: ['Comércio', 'Shop'], industrial: ['Galpão', 'Industrial building'], office: ['Prédio de escritórios', 'Office building'],
    school: ['Escola', 'School'], church: ['Igreja', 'Church'], chapel: ['Capela', 'Chapel'], cathedral: ['Catedral', 'Cathedral'],
    hut: ['Cabana', 'Hut'], terrace: ['Casas geminadas', 'Terraced houses'], semidetached_house: ['Casa geminada', 'Semi-detached house'],
    detached: ['Casa', 'House'], roof: ['Cobertura', 'Roof'], supermarket: ['Supermercado', 'Supermarket'], garage: ['Garagem', 'Garage'],
    garages: ['Garagens', 'Garages'], hotel: ['Hotel', 'Hotel'], public: ['Edifício público', 'Public building'], kiosk: ['Quiosque', 'Kiosk'],
    hospital: ['Hospital', 'Hospital'], warehouse: ['Galpão', 'Warehouse'], civic: ['Edifício público', 'Civic building'],
    construction: ['Em construção', 'Under construction'], shed: ['Galpão', 'Shed'],
    _: ['Edificação', 'Building'],
  },
  amenity: {
    place_of_worship: ['Templo religioso', 'Place of worship'], fast_food: ['Lanchonete', 'Fast food'], restaurant: ['Restaurante', 'Restaurant'],
    cafe: ['Café', 'Café'], bar: ['Bar', 'Bar'], pub: ['Bar', 'Pub'], ice_cream: ['Sorveteria', 'Ice cream'], school: ['Escola', 'School'],
    kindergarten: ['Creche', 'Kindergarten'], college: ['Faculdade', 'College'], university: ['Universidade', 'University'],
    police: ['Polícia', 'Police'], fire_station: ['Bombeiros', 'Fire station'], fuel: ['Posto de combustível', 'Fuel station'],
    parking: ['Estacionamento', 'Car park'], bank: ['Banco', 'Bank'], pharmacy: ['Farmácia', 'Pharmacy'], hospital: ['Hospital', 'Hospital'],
    clinic: ['Clínica', 'Clinic'], doctors: ['Consultório', "Doctor's office"], dentist: ['Dentista', 'Dentist'],
    marketplace: ['Mercado', 'Market'], townhall: ['Prefeitura', 'Town hall'], courthouse: ['Fórum', 'Courthouse'],
    cinema: ['Cinema', 'Cinema'], theatre: ['Teatro', 'Theatre'], library: ['Biblioteca', 'Library'], post_office: ['Correios', 'Post office'],
    bus_station: ['Rodoviária', 'Bus station'], community_centre: ['Centro comunitário', 'Community centre'],
    arts_centre: ['Centro cultural', 'Arts centre'], social_facility: ['Assistência social', 'Social facility'],
    _: ['Serviço', 'Amenity'],
  },
  shop: {
    supermarket: ['Supermercado', 'Supermarket'], convenience: ['Loja de conveniência', 'Convenience store'], bakery: ['Padaria', 'Bakery'],
    pastry: ['Confeitaria', 'Pastry shop'], butcher: ['Açougue', 'Butcher'], clothes: ['Loja de roupas', 'Clothes shop'],
    shoes: ['Loja de calçados', 'Shoe shop'], beauty: ['Salão de beleza', 'Beauty salon'], hairdresser: ['Cabeleireiro', 'Hairdresser'],
    hardware: ['Loja de materiais', 'Hardware store'], kiosk: ['Banca', 'Kiosk'], department_store: ['Loja de departamentos', 'Department store'],
    optician: ['Ótica', 'Optician'], mobile_phone: ['Loja de celulares', 'Phone shop'], florist: ['Floricultura', 'Florist'],
    pet: ['Pet shop', 'Pet shop'], chocolate: ['Chocolateria', 'Chocolate shop'], beverages: ['Distribuidora de bebidas', 'Drinks shop'],
    newsagent: ['Banca de jornal', 'Newsagent'], wholesale: ['Atacado', 'Wholesale'], car_repair: ['Oficina mecânica', 'Car repair'],
    _: ['Comércio', 'Shop'],
  },
  tourism: {
    hotel: ['Hotel', 'Hotel'], guest_house: ['Pousada', 'Guest house'], hostel: ['Albergue', 'Hostel'], attraction: ['Atração turística', 'Attraction'],
    museum: ['Museu', 'Museum'], viewpoint: ['Mirante', 'Viewpoint'], information: ['Informações turísticas', 'Tourist information'],
    _: ['Turismo', 'Tourism'],
  },
  leisure: {
    park: ['Praça', 'Park'], garden: ['Jardim', 'Garden'], pitch: ['Quadra', 'Sports pitch'], swimming_pool: ['Piscina', 'Swimming pool'],
    sports_centre: ['Centro esportivo', 'Sports centre'], fitness_centre: ['Academia', 'Gym'], fitness_station: ['Academia ao ar livre', 'Outdoor gym'],
    playground: ['Parquinho', 'Playground'], stadium: ['Estádio', 'Stadium'], marina: ['Marina', 'Marina'], dance: ['Salão de dança', 'Dance hall'],
    _: ['Lazer', 'Leisure'],
  },
  office: { government: ['Órgão público', 'Government office'], estate_agent: ['Imobiliária', 'Estate agent'], _: ['Escritório', 'Office'] },
  historic: { _: ['Patrimônio histórico', 'Historic site'] },
  healthcare: { _: ['Saúde', 'Healthcare'] },
  craft: { _: ['Oficina', 'Workshop'] },
};

const WORSHIP_BUILDINGS = new Set(['church', 'chapel', 'cathedral', 'temple', 'mosque', 'synagogue', 'shrine', 'religious']);

/** The feature's type in words: its POI tag, else its building tag. */
export function typeLabel(f, en) {
  const pick = (k, v) => {
    const t = TYPES[k];
    return t ? (t[v] ?? t._)[en ? 1 : 0] : null;
  };
  if (f.t) {
    const [k, v] = f.t.split('=');
    // a church building says "Igreja", not the generic "place of worship"; a plain building=yes
    // (or any non-worship building word) keeps "Templo religioso"
    if (k === 'amenity' && v === 'place_of_worship' && WORSHIP_BUILDINGS.has(f.b) && TYPES.building[f.b]) {
      return pick('building', f.b);
    }
    const w = pick(k, v);
    if (w) return w;
  }
  return pick('building', f.b ?? 'yes');
}

const WORDS = {
  pt: {
    close: 'Fechar', share: 'Compartilhar', address: 'Endereço', area: 'Bairro', levels: 'Andares', osm: 'OpenStreetMap',
    'osm-link': 'Ver ou editar', wiki: 'Ler na Wikipédia', 'wiki-other': 'Ler na Wikipédia (em inglês)',
    photo: 'Foto', illustration: 'Ilustração', 'art-credit': 'Ilustração · Itaverso (Gemini)',
    'osm-credit': '© colaboradores do OpenStreetMap', 'wiki-credit': 'Wikipédia, CC BY-SA', panel: 'Sobre este lugar',
    her: { IPHAN: 'Tombado pelo IPHAN', CONDEPHAAT: 'Tombado pelo CONDEPHAAT' },
    // live aircraft (#58)
    plane: 'Aeronave', 'plane-type': 'Modelo', altitude: 'Altitude', 'on-ground': 'No solo', 'no-alt': 'Desconhecida',
    'plane-credit': 'Aviões: adsb.fi',
    groups: {
      narrow: 'Jato de corredor único', wide: 'Jato de fuselagem larga', turboprop: 'Turboélice',
      light: 'Avião leve', heli: 'Helicóptero', unknown: 'Aeronave',
    },
    // live vessels (#57) & simulated boats (#79)
    ship: 'Embarcação', 'ship-type': 'Tipo', 'ship-data': 'Fonte',
    'ship-ais': (hm) => `dados AIS de ${hm}`,
    'ship-credit': 'Navios: aisstream.io',
    'ship-sim': 'Barco simulado · retorno matinal pela Barra',
    'ship-sim-credit': 'Itaverso · simulação local',
    'ship-status': 'Situação', 'ship-anchored': 'Fundeado', 'ship-moored': 'Atracado',
    ships: {
      fishing: 'Barco pesqueiro', sailing: 'Veleiro / lazer', tug: 'Rebocador / serviço',
      passenger: 'Passageiros', cargo: 'Navio cargueiro', tanker: 'Navio-tanque', other: 'Embarcação',
    },
  },
  en: {
    close: 'Close', share: 'Share', address: 'Address', area: 'Neighbourhood', levels: 'Floors', osm: 'OpenStreetMap',
    'osm-link': 'View or edit', wiki: 'Read on Wikipedia', 'wiki-other': 'Read on Wikipedia (in Portuguese)',
    photo: 'Photo', illustration: 'Illustration', 'art-credit': 'Illustration · Itaverso (Gemini)',
    'osm-credit': '© OpenStreetMap contributors', 'wiki-credit': 'Wikipedia, CC BY-SA', panel: 'About this place',
    her: { IPHAN: 'Listed by IPHAN', CONDEPHAAT: 'Listed by CONDEPHAAT' },
    plane: 'Aircraft', 'plane-type': 'Type', altitude: 'Altitude', 'on-ground': 'On the ground', 'no-alt': 'Unknown',
    'plane-credit': 'Aircraft: adsb.fi',
    groups: {
      narrow: 'Narrow-body jet', wide: 'Wide-body jet', turboprop: 'Turboprop',
      light: 'Light aircraft', heli: 'Helicopter', unknown: 'Aircraft',
    },
    ship: 'Vessel', 'ship-type': 'Type', 'ship-data': 'Data',
    'ship-ais': (hm) => `AIS data from ${hm}`,
    'ship-credit': 'Ships: aisstream.io',
    'ship-sim': 'Simulated vessel · early-morning return via Boca da Barra',
    'ship-sim-credit': 'Itaverso · local simulation',
    'ship-status': 'Status', 'ship-anchored': 'At anchor', 'ship-moored': 'Moored',
    ships: {
      fishing: 'Fishing vessel', sailing: 'Sailing / pleasure', tug: 'Tug / service',
      passenger: 'Passenger vessel', cargo: 'Cargo ship', tanker: 'Tanker', other: 'Vessel',
    },
  },
};
const HERITAGE_TITLE = {
  IPHAN: 'Instituto do Patrimônio Histórico e Artístico Nacional',
  CONDEPHAAT: 'Conselho de Defesa do Patrimônio Histórico, Arqueológico, Artístico e Turístico do Estado de São Paulo',
};

/** The feature's display name: the landmark label in this language, its OSM name, else its type. */
export function placeName(f, en) {
  const lm = f.lm?.n;
  return (lm && (en ? lm.en ?? lm.pt : lm.pt ?? lm.en)) || f.n || typeLabel(f, en);
}

// ---------------------------------------------------------------- runtime

/**
 * Cama de Anchieta legend (#79; sourced from Wikipedia / Wikidata Q317126 while #98 adds upstream
 * Wikidata links to OSM node 4371192397).
 */
const CAMA_ANCHIETA = {
  id: 'n4371192397',
  t: 'tourism=attraction',
  s: 'Praia dos Sonhos',
  n: 'Cama de Anchieta',
  p: [49751, 17593],
  lm: {
    q: 'Q317126',
    n: { pt: 'Cama de Anchieta', en: 'Cama de Anchieta' },
    wp: {
      pt: {
        url: 'https://pt.wikipedia.org/wiki/Jos%C3%A9_de_Anchieta',
        x: 'Formação rochosa natural no costão da Praia dos Sonhos. Segundo a tradição local, era o refúgio onde o padre jesuíta José de Anchieta descansava, meditava e escrevia seus versos durante suas missões pelo litoral no século XVI.',
      },
      en: {
        url: 'https://en.wikipedia.org/wiki/Joseph_of_Anchieta',
        x: 'Natural rock ledge on the Praia dos Sonhos headland. According to local tradition, Jesuit priest José de Anchieta rested, meditated, and composed verses here during his 16th-century coastal missions.',
      },
    },
  },
};
const withLandmarkDefaults = (f) => (f?.id === CAMA_ANCHIETA.id && !f.lm ? { ...CAMA_ANCHIETA, ...f, lm: CAMA_ANCHIETA.lm } : f);

/**
 * opts: { base, en, isDrawn(x, y), goTo(x, y, scale), onSelect(id | null), share(), focusMap(), panel, wrap }
 * Returns { view(x, y, scale), tap(x, y, scale), aircraft(info), ship(info), landmark(info), open(id, { center, region }), close(), selected() }.
 */
export function initPlaces(opts) {
  const w = WORDS[opts.en ? 'en' : 'pt'];
  const aisFmt = new Intl.DateTimeFormat(opts.en ? 'en-GB' : 'pt-BR', {
    timeZone: 'America/Sao_Paulo', hour: '2-digit', minute: '2-digit', hour12: false,
  });
  const base = opts.base;
  const panel = opts.panel;
  const MAX_REGIONS = 48;
  const MAX_PREFETCH_CONCURRENCY = 3;
  const WANT_DEBOUNCE_MS = 180;
  const regions = new Map(); // key -> { promise, ids, ac, demand }
  const idRefCount = new Map(); // id -> number of cached regions referencing it
  const byId = new Map();
  const prefetchInflight = new Map(); // key -> entry
  let prefetchQueue = [];
  let prefetchWant = new Set();
  let idsP = null;
  let index = null;
  let view = null; // [x, y, scale]
  let sel = null;
  let gen = 0; // bumped by every tap, open and close (see tap())

  const indexP = fetch(`${base}index.json`)
    .then((r) => (r.ok ? r.json() : null))
    .then((j) => {
      index = j && j.v === 1 && Array.isArray(j.regions)
        ? {
            size: j.region,
            have: new Set(j.regions),
            art: j.art && typeof j.art === 'object' ? j.art : {},
            cutouts: new Set(Array.isArray(j.cutouts) ? j.cutouts : []),
          }
        : { size: 2048, have: new Set(), art: {}, cutouts: new Set() };
      if (view) want(...view);
      return index;
    })
    .catch(() => { index = { size: 2048, have: new Set(), art: {}, cutouts: new Set() }; return index; });

  function evictRegions() {
    while (regions.size > MAX_REGIONS) {
      let oldKey = null;
      let oldEntry = null;
      for (const [k, v] of regions) {
        // Never evict an in-flight on-demand fetch requested by open()/tap().
        if (v?.demand && v.ids === null) continue;
        oldKey = k;
        oldEntry = v;
        break;
      }
      if (oldKey === null) break;
      regions.delete(oldKey);
      if (oldEntry?.ac && !oldEntry.demand) {
        oldEntry.ac.abort();
        prefetchInflight.delete(oldKey);
      }
      if (oldEntry?.ids) {
        for (const id of oldEntry.ids) {
          const c = (idRefCount.get(id) || 0) - 1;
          if (c <= 0) {
            idRefCount.delete(id);
            byId.delete(id);
          } else {
            idRefCount.set(id, c);
          }
        }
      }
    }
  }

  function region(key, { demand = false } = {}) {
    if (!index?.have.has(key)) return Promise.resolve([]);
    let entry = regions.get(key);
    if (entry) {
      // Touch LRU order
      regions.delete(key);
      regions.set(key, entry);
      if (demand) entry.demand = true;
      return entry.promise;
    }
    const ac = demand ? null : new AbortController();
    entry = { promise: null, ids: null, ac, demand };
    if (!demand) prefetchInflight.set(key, entry);
    entry.promise = fetch(`${base}c/${key}.json`, ac ? { signal: ac.signal } : undefined)
      .then((r) => (r.ok ? r.json() : { f: [] }))
      .then((j) => {
        if (regions.get(key) !== entry) return [];
        entry.ac = null;
        const ids = new Set();
        const list = (j.f || []).map((f) => {
          // a feature in several regions is the same object everywhere
          let obj = byId.get(f.id);
          if (!obj) {
            obj = f;
            byId.set(f.id, obj);
          }
          ids.add(obj.id);
          for (const m of f.m || []) {
            byId.set(m, obj);
            ids.add(m);
          }
          return obj;
        });
        entry.ids = ids;
        for (const id of ids) idRefCount.set(id, (idRefCount.get(id) || 0) + 1);
        return list;
      })
      .catch(() => {
        if (regions.get(key) === entry) regions.delete(key);
        return [];
      })
      .finally(() => {
        if (prefetchInflight.get(key) === entry) {
          prefetchInflight.delete(key);
          pumpPrefetch();
        }
      });
    regions.set(key, entry);
    evictRegions();
    return entry.promise;
  }

  function loadIds() {
    if (!idsP) {
      idsP = fetch(`${base}ids.json`)
        .then((r) => (r.ok ? r.json() : {}))
        .catch(() => { idsP = null; return {}; });
    }
    return idsP;
  }

  function pumpPrefetch() {
    while (prefetchInflight.size < MAX_PREFETCH_CONCURRENCY && prefetchQueue.length) {
      const key = prefetchQueue.shift();
      if (!prefetchWant.has(key) || regions.has(key)) continue;
      region(key, { demand: false });
    }
  }

  function syncPrefetch(cx0, cy0, cx1, cy1) {
    prefetchWant = new Set();
    prefetchQueue = [];
    for (let cy = cy0; cy <= cy1; cy++) {
      for (let cx = cx0; cx <= cx1; cx++) {
        const key = `${cx}_${cy}`;
        if (!index?.have.has(key)) continue;
        prefetchWant.add(key);
        const existing = regions.get(key);
        if (existing) {
          regions.delete(key);
          regions.set(key, existing);
        } else {
          prefetchQueue.push(key);
        }
      }
    }
    for (const [key, entry] of prefetchInflight) {
      if (!prefetchWant.has(key) && !entry.demand) {
        entry.ac?.abort();
        prefetchInflight.delete(key);
        if (regions.get(key) === entry) regions.delete(key);
      }
    }
    pumpPrefetch();
  }

  const near = (x0, y0, x1, y1) => Promise.all(
    regionKeys(x0, y0, x1, y1, index.size).map((k) => region(k, { demand: true })),
  ).then((a) => a.flat());

  let lastCx0 = -1;
  let lastCy0 = -1;
  let lastCx1 = -1;
  let lastCy1 = -1;
  let wantTimer = 0;
  // regions around the view, a quarter screen beyond it, load ahead of a tap (debounced + capped)
  function want(x, y, scale) {
    if (!index) return;
    const size = index.size;
    const vhw = innerWidth * scale * 0.5;
    const vhh = innerHeight * scale * 0.5;
    const vx0 = Math.max(0, Math.floor((x - vhw) / size));
    const vx1 = Math.floor((x + vhw) / size);
    const vy0 = Math.max(0, Math.floor((y - vhh) / size));
    const vy1 = Math.floor((y + vhh) / size);
    // At high zoom-out scales (>16 regions in viewport), skip eager prefetching; tap() still loads on demand.
    if (vx1 >= vx0 && vy1 >= vy0 && (vx1 - vx0 + 1) * (vy1 - vy0 + 1) > 16) return;
    const hw = vhw * 1.5;
    const hh = vhh * 1.5;
    const cx0 = Math.max(0, Math.floor((x - hw) / size));
    const cx1 = Math.floor((x + hw) / size);
    const cy0 = Math.max(0, Math.floor((y - hh) / size));
    const cy1 = Math.floor((y + hh) / size);
    if (cx0 === lastCx0 && cy0 === lastCy0 && cx1 === lastCx1 && cy1 === lastCy1) return;
    lastCx0 = cx0;
    lastCy0 = cy0;
    lastCx1 = cx1;
    lastCy1 = cy1;
    clearTimeout(wantTimer);
    wantTimer = setTimeout(() => {
      wantTimer = 0;
      syncPrefetch(cx0, cy0, cx1, cy1);
    }, WANT_DEBOUNCE_MS);
  }

  // ---- highlight
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('class', 'hl');
  svg.setAttribute('aria-hidden', 'true');
  svg.innerHTML = '<defs><mask id="hl-out" maskUnits="userSpaceOnUse" x="-1e6" y="-1e6" width="2e6" height="2e6">'
    + '<rect x="-1e6" y="-1e6" width="2e6" height="2e6" fill="#fff"/><g fill="#000"></g></mask></defs>'
    + '<g class="t"><g class="fill"></g><g class="line" mask="url(#hl-out)"></g></g>';
  opts.wrap.appendChild(svg);
  const tg = svg.querySelector('.t');
  const layers = [svg.querySelector('mask g'), tg.querySelector('.fill'), tg.querySelector('.line')];

  function shapes(f) {
    if (!f.g) return [];
    const h = f.h || 0;
    const ring = (dy) => f.g.map((r) => `M${r.map(([x, y]) => `${x} ${y - dy}`).join('L')}Z`).join('');
    const d = [ring(0)];
    if (h > 0) {
      d.push(ring(h));
      for (const r of f.g) {
        for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
          const [ax, ay] = r[j];
          const [bx, by] = r[i];
          d.push(`M${ax} ${ay}L${bx} ${by}L${bx} ${by - h}L${ax} ${ay - h}Z`);
        }
      }
    }
    return d;
  }
  let hlCircles = [];
  let lastHlScale = NaN;

  function drawHighlight(f) {
    hlCircles = [];
    lastHlScale = NaN;
    for (const l of layers) l.replaceChildren();
    if (!f) { svg.classList.remove('on'); return; }
    const d = shapes(f);
    for (const l of layers) {
      if (f.p) {
        const c = document.createElementNS(SVG, 'circle');
        c.setAttribute('cx', f.p[0]);
        c.setAttribute('cy', f.p[1]);
        c.setAttribute('vector-effect', 'non-scaling-stroke');
        l.appendChild(c);
        hlCircles.push(c);
        continue;
      }
      for (const s of d) {
        const p = document.createElementNS(SVG, 'path');
        p.setAttribute('d', s);
        p.setAttribute('fill-rule', 'evenodd');
        p.setAttribute('vector-effect', 'non-scaling-stroke');
        l.appendChild(p);
      }
    }
    placeHighlight();
    svg.classList.add('on');
  }
  function placeHighlight() {
    if (!view || !sel) return;
    const [x, y, s] = view;
    tg.setAttribute('transform', `matrix(${1 / s} 0 0 ${1 / s} ${innerWidth / 2 - x / s} ${innerHeight / 2 - y / s})`);
    // a POI point keeps a fixed size on screen
    if (hlCircles.length && s !== lastHlScale) {
      lastHlScale = s;
      const r = 7 * s;
      for (const c of hlCircles) c.setAttribute('r', r);
    }
  }

  // ---- panel
  const $ = (sel_) => panel.querySelector(sel_);
  const el = (tag, attrs = {}, text) => {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
    if (text != null) e.textContent = text;
    return e;
  };
  const ext = (href, text) => el('a', { href, target: '_blank', rel: 'noopener' }, text);
  const HERITAGE_SVG = '<svg class="her-ico" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 21h18"/><path d="M5 21v-8a2 2 0 0 1 2-2h2"/><path d="M19 21v-8a2 2 0 0 0-2-2h-2"/><path d="M9 12V8a3 3 0 0 1 6 0v4"/><path d="M12 2v3"/><path d="M10.5 3.5h3"/></svg>';
  const reduceMotion = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : { matches: false };
  const stageEl = $('#place-stage');
  const stageLayers = [$('#place-l0'), $('#place-l1'), $('#place-l2')];
  const tabsEl = $('#place-photo-tabs');
  const tabArt = $('#tab-art');
  const tabPhoto = $('#tab-photo');
  if (tabArt) tabArt.textContent = w.illustration;
  if (tabPhoto) tabPhoto.textContent = w.photo;

  let currentMedia = { art: null, cutout: null, photo: null, name: '' };
  let stageRect = null;
  let parallaxRaf = 0;
  let parallaxX = 0;
  let parallaxY = 0;
  const PARALLAX_SHIFTS = [[3, 2, 1.03], [7, 5, 1.04], [12, 8, 1.05]];

  function invalidateStageRect() { stageRect = null; }
  if (typeof window !== 'undefined') window.addEventListener('resize', invalidateStageRect, { passive: true });
  panel.querySelector('.scroll')?.addEventListener('scroll', invalidateStageRect, { passive: true });

  function resetParallax() {
    if (parallaxRaf) { cancelAnimationFrame(parallaxRaf); parallaxRaf = 0; }
    stageRect = null;
    for (const layer of stageLayers) if (layer) layer.style.transform = '';
  }

  function applyParallax() {
    parallaxRaf = 0;
    if (reduceMotion.matches || !stageEl || stageEl.hidden || stageEl.classList.contains('is-cutout')) return;
    if (!stageRect) stageRect = stageEl.getBoundingClientRect();
    if (!stageRect.width || !stageRect.height) return;
    const dx = ((parallaxX - stageRect.left) / stageRect.width - 0.5) * 2;
    const dy = ((parallaxY - stageRect.top) / stageRect.height - 0.5) * 2;
    for (let i = 0; i < stageLayers.length; i++) {
      const layer = stageLayers[i];
      if (!layer || layer.hidden) continue;
      const [sx, sy, sc] = PARALLAX_SHIFTS[i];
      layer.style.transform = `translate3d(${(-dx * sx).toFixed(1)}px, ${(-dy * sy).toFixed(1)}px, 0) scale(${sc})`;
    }
  }

  stageEl?.addEventListener('pointerenter', () => {
    if (!stageEl.hidden && !stageEl.classList.contains('is-cutout')) {
      stageRect = stageEl.getBoundingClientRect();
    }
  }, { passive: true });
  stageEl?.addEventListener('pointermove', (e) => {
    if (reduceMotion.matches || stageEl.hidden || stageEl.classList.contains('is-cutout')) return;
    parallaxX = e.clientX;
    parallaxY = e.clientY;
    if (!parallaxRaf) parallaxRaf = requestAnimationFrame(applyParallax);
  }, { passive: true });
  stageEl?.addEventListener('pointerleave', resetParallax);
  stageEl?.addEventListener('pointercancel', resetParallax);
  stageEl?.addEventListener('pointerup', (e) => {
    if (e.pointerType !== 'mouse') resetParallax();
  });

  function setPhotoCredit(photo) {
    const cap = $('#place-photo-credit');
    if (!cap) return;
    cap.replaceChildren(`${w.photo}: `);
    cap.append(photo.page ? ext(photo.page, photo.by || 'Wikimedia Commons') : (photo.by || ''));
    if (photo.lic) cap.append(' · ', photo.licUrl ? ext(photo.licUrl, photo.lic) : photo.lic);
    cap.append(' · Wikimedia Commons');
  }

  function setMediaMode(mode) {
    const fig = $('#place-photo');
    const img = $('#place-img');
    const cap = $('#place-photo-credit');
    const hasArt = !!(currentMedia.art || currentMedia.cutout);
    const hasPhoto = !!currentMedia.photo?.src;
    if (!hasArt && !hasPhoto) {
      if (stageEl) stageEl.hidden = true;
      if (tabsEl) tabsEl.hidden = true;
      img.onerror = null;
      img.hidden = true;
      img.removeAttribute('src');
      for (const layer of stageLayers) {
        if (layer) {
          layer.onerror = null;
          layer.removeAttribute('src');
          layer.hidden = true;
        }
      }
      fig.hidden = true;
      return;
    }
    const useArt = hasArt && !!stageEl && (mode !== 'photo' || !hasPhoto);
    if (tabsEl) {
      tabsEl.hidden = !(hasArt && hasPhoto && !!stageEl);
      tabArt?.setAttribute('aria-selected', useArt ? 'true' : 'false');
      tabPhoto?.setAttribute('aria-selected', useArt ? 'false' : 'true');
    }
    if (useArt) {
      const media = currentMedia;
      resetParallax();
      if (currentMedia.cutout) {
        stageEl.classList.add('is-cutout');
        stageLayers.forEach((layer, i) => {
          if (!layer) return;
          if (i === 2) {
            layer.onload = null;
            layer.onerror = () => {
              if (currentMedia !== media) return;
              media.cutout = null;
              setMediaMode('photo');
            };
            layer.src = `${base}art/cutouts/${currentMedia.cutout}.webp`;
            layer.alt = currentMedia.name;
            layer.hidden = false;
          } else {
            layer.onload = null;
            layer.onerror = null;
            layer.removeAttribute('src');
            layer.hidden = true;
          }
        });
      } else {
        stageEl.classList.remove('is-cutout');
        const have = new Set(currentMedia.art.l || ['L0', 'L1', 'L2']);
        let pending = have.size;
        let loaded = 0;
        const onArtFail = (isHero) => {
          if (currentMedia !== media) return;
          pending--;
          if (isHero || (pending <= 0 && loaded === 0)) {
            media.art = null;
            setMediaMode('photo');
          }
        };
        if (pending === 0) {
          media.art = null;
          setMediaMode('photo');
          return;
        }
        ['L0', 'L1', 'L2'].forEach((name, i) => {
          const layer = stageLayers[i];
          if (!layer) {
            if (have.has(name)) pending--;
            return;
          }
          if (have.has(name)) {
            layer.onload = () => {
              if (currentMedia !== media) return;
              pending--;
              loaded++;
            };
            layer.onerror = () => {
              layer.hidden = true;
              onArtFail(i === 2);
            };
            layer.src = `${base}art/landmarks/${currentMedia.art.s}/${name}.webp`;
            layer.alt = i === 2 ? currentMedia.name : '';
            layer.hidden = false;
          } else {
            layer.onload = null;
            layer.onerror = null;
            layer.removeAttribute('src');
            layer.hidden = true;
          }
        });
      }
      stageEl.hidden = false;
      img.onerror = null;
      img.hidden = true;
      img.removeAttribute('src');
      if (cap) cap.textContent = w['art-credit'];
    } else {
      if (stageEl) stageEl.hidden = true;
      for (const layer of stageLayers) {
        if (layer) {
          layer.onload = null;
          layer.onerror = null;
          layer.removeAttribute('src');
          layer.hidden = true;
        }
      }
      const media = currentMedia;
      const p = currentMedia.photo;
      img.onerror = () => {
        if (currentMedia !== media) return;
        media.photo = null;
        if (media.art || media.cutout) setMediaMode('art');
        else setMediaMode('photo');
      };
      img.alt = currentMedia.name;
      if (p.w && p.h) { img.width = p.w; img.height = p.h; }
      img.src = p.src;
      img.hidden = false;
      setPhotoCredit(p);
    }
    fig.hidden = false;
  }

  tabArt?.addEventListener('click', () => setMediaMode('art'));
  tabPhoto?.addEventListener('click', () => setMediaMode('photo'));

  function renderMedia({ art = null, cutout = null, photo = null, name = '' }) {
    if (art && art.k === 'cutout') {
      cutout = art.s;
      art = null;
    }
    currentMedia = { art, cutout, photo, name };
    setMediaMode((art || cutout) ? 'art' : 'photo');
  }

  function whenIndexReady(myGen, fn) {
    if (index) return;
    indexP.then(() => {
      if (gen === myGen && panel.open) fn();
    });
  }

  function resolveCutout(prefix, group, fallback) {
    const slug = `${prefix}-${group || fallback}`;
    const fb = `${prefix}-${fallback}`;
    return index?.cutouts?.has(slug) ? slug : (index?.cutouts?.has(fb) ? fb : null);
  }

  function fill(f) {
    const myGen = gen;
    const lang = opts.en ? 'en' : 'pt';
    const lm = f.lm;
    const name = placeName(f, opts.en);
    const type = typeLabel(f, opts.en);
    $('#place-title').textContent = name;
    $('#place-kind').textContent = name === type ? (f.s ?? '') : type;
    $('#place-kind').hidden = !$('#place-kind').textContent;

    const art = lm?.art ?? index?.art?.[f.id] ?? null;
    renderMedia({ art, photo: lm?.img ?? null, name });
    if (!lm?.art) {
      whenIndexReady(myGen, () => {
        const loadedArt = index?.art?.[f.id] ?? null;
        if (loadedArt) renderMedia({ art: loadedArt, photo: lm?.img ?? null, name });
      });
    }

    const badges = $('#place-badges');
    badges.replaceChildren(...(lm?.her ?? []).map((h) => {
      const li = el('li', { title: HERITAGE_TITLE[h] ?? h });
      li.innerHTML = HERITAGE_SVG;
      li.append(document.createTextNode(w.her[h] ?? h));
      return li;
    }));
    badges.hidden = !badges.children.length;

    const wp = lm?.wp?.[lang];
    const other = lm?.wp?.[lang === 'pt' ? 'en' : 'pt'];
    $('#place-summary').textContent = wp?.x ?? '';
    $('#place-summary').hidden = !wp?.x;
    const wl = $('#place-wiki');
    if (wp || other) {
      wl.href = (wp ?? other).url;
      wl.lastChild.textContent = wp ? w.wiki : w['wiki-other'];
      wl.hidden = false;
    } else {
      wl.hidden = true;
    }

    const rows = [];
    if (f.a) rows.push([w.address, f.a]);
    if (f.s && name !== type) rows.push([w.area, f.s]);
    if (f.l != null) rows.push([w.levels, String(f.l)]);
    const u = osmUrl(f.id);
    if (u) rows.push([w.osm, ext(u, w['osm-link'])]);
    $('#place-facts').replaceChildren(...rows.map(([k, v]) => {
      const li = el('li');
      li.append(el('span', {}, k), typeof v === 'string' ? el('span', {}, v) : (() => { const s = el('span'); s.append(v); return s; })());
      return li;
    }));

    const src = $('#place-src');
    src.replaceChildren(ext('https://www.openstreetmap.org/copyright', w['osm-credit']));
    if (lm?.q) src.append(' · ', ext(`https://www.wikidata.org/wiki/${lm.q}`, 'Wikidata'));
    if (lm?.img?.src) src.append(' · Wikimedia Commons');
    if (wp?.x) src.append(' · ', ext('https://creativecommons.org/licenses/by-sa/4.0/', w['wiki-credit']));
  }

  // keep the building in sight above a bottom sheet / beside the card
  function reveal(f, center) {
    if (!view) return;
    const [x, y, s] = view;
    const [x0, y0, x1, y1] = f.bb;
    const fx = (x0 + x1) / 2;
    const fy = (y0 + y1) / 2;
    const sx = (fx - x) / s + innerWidth / 2;
    const sy = (fy - y) / s + innerHeight / 2;
    const r = panel.getBoundingClientRect();
    const sheet = r.width >= innerWidth - 1;
    // free area: above the sheet on phones, right of the card on desktop
    const free = sheet ? [0, 0, innerWidth, r.top] : [r.right, 0, innerWidth, innerHeight];
    const pad = 24;
    const inside = sx >= free[0] + pad && sx <= free[2] - pad && sy >= free[1] + 72 && sy <= free[3] - pad;
    if (inside && !center) return;
    // a shared link (`?b=` without `?view=`) or a search pick also zooms in to street level.
    // An absolute move, so it lands right even if the camera is still easing somewhere else.
    const ns = center && s > 1.2 ? 1 : s;
    opts.goTo(fx - ((free[0] + free[2]) / 2 - innerWidth / 2) * ns, fy - ((free[1] + free[3]) / 2 - innerHeight / 2) * ns, ns);
  }

  function select(f, { center = false } = {}) {
    f = withLandmarkDefaults(f);
    sel = f;
    $('#place-share').hidden = false;
    drawHighlight(f);
    fill(f);
    if (!panel.open) panel.show();
    panel.querySelector('.scroll').scrollTop = 0;
    opts.onSelect(f.id);
    requestAnimationFrame(() => reveal(f, center));
  }
  function close() {
    gen++; // a pending tap or open must not reopen the panel
    if (!sel && !panel.open) {
      // nothing shown, but a cancelled `?b=` open may have left the place in the URL
      opts.onSelect(null);
      return;
    }
    sel = null;
    drawHighlight(null);
    if (panel.open) panel.close();
    opts.onSelect(null);
  }
  // a live aircraft (#58): the same panel with its callsign, type and altitude, no highlight and
  // no share link (it moves on). `info` comes from the wasm (src/planes.rs): callsign, type
  // (ICAO designator), group, alt_m (metres or null), ground. No external flight lookup.
  function showAircraft(info) {
    const myGen = ++gen; // a pending building tap must not replace it
    sel = null;
    drawHighlight(null);
    opts.onSelect(null);
    const nf = new Intl.NumberFormat(opts.en ? 'en' : 'pt-BR', { maximumFractionDigits: 0 });
    const group = w.groups[info.group] ?? w.groups.unknown;
    $('#place-title').textContent = info.callsign || info.type || w.plane;
    $('#place-kind').textContent = group;
    $('#place-kind').hidden = false;
    renderMedia({ cutout: resolveCutout('plane', info.group, 'unknown'), name: group });
    whenIndexReady(myGen, () => {
      const cutout = resolveCutout('plane', info.group, 'unknown');
      if (cutout) renderMedia({ cutout, name: group });
    });
    $('#place-badges').hidden = true;
    $('#place-summary').hidden = true;
    $('#place-wiki').hidden = true;
    let alt;
    if (info.ground) alt = w['on-ground'];
    else if (typeof info.alt_m === 'number') alt = `${nf.format(info.alt_m)} m · ${nf.format(info.alt_m / 0.3048)} ft`;
    else alt = w['no-alt'];
    const rows = [];
    if (info.type) rows.push([w['plane-type'], info.type]);
    rows.push([w.altitude, alt]);
    $('#place-facts').replaceChildren(...rows.map(([k, v]) => {
      const li = el('li');
      li.append(el('span', {}, k), el('span', {}, v));
      return li;
    }));
    $('#place-src').replaceChildren(ext('https://adsb.fi/', w['plane-credit']), ' · ', ext('https://www.adsb.lol/', 'adsb.lol'));
    $('#place-share').hidden = true;
    if (!panel.open) panel.show();
    panel.querySelector('.scroll').scrollTop = 0;
  }
  // a live vessel (#57): same place-panel pattern with name, type and "dados AIS de HH:MM"; no MMSI lookup.
  function showShip(info) {
    const myGen = ++gen; // a pending building tap must not replace it
    sel = null;
    drawHighlight(null);
    opts.onSelect(null);
    const group = w.ships[info.group] ?? w.ships.other;
    $('#place-title').textContent = info.name || group;
    $('#place-kind').textContent = info.name ? group : '';
    $('#place-kind').hidden = !$('#place-kind').textContent;
    renderMedia({ cutout: resolveCutout('ship', info.group, 'other'), name: info.name || group });
    whenIndexReady(myGen, () => {
      const cutout = resolveCutout('ship', info.group, 'other');
      if (cutout) renderMedia({ cutout, name: info.name || group });
    });
    $('#place-badges').hidden = true;
    $('#place-summary').hidden = true;
    $('#place-wiki').hidden = true;
    const rows = [[w['ship-type'], group]];
    if (info.nav_status === 1) rows.push([w['ship-status'], w['ship-anchored']]);
    else if (info.nav_status === 5) rows.push([w['ship-status'], w['ship-moored']]);
    if (info.sim) {
      rows.push([w['ship-data'], w['ship-sim']]);
    } else if (typeof info.updated_ms === 'number' && info.updated_ms > 0) {
      rows.push([w['ship-data'], w['ship-ais'](aisFmt.format(new Date(info.updated_ms)))]);
    }
    $('#place-facts').replaceChildren(...rows.map(([k, v]) => {
      const li = el('li');
      li.append(el('span', {}, k), el('span', {}, v));
      return li;
    }));
    if (info.sim) {
      $('#place-src').textContent = w['ship-sim-credit'];
    } else {
      $('#place-src').replaceChildren(ext('https://aisstream.io/', w['ship-credit']));
    }
    $('#place-share').hidden = true;
    if (!panel.open) panel.show();
    panel.querySelector('.scroll').scrollTop = 0;
  }
  // a landmark easter egg (#79, Cama de Anchieta): uses the #42 place-panel pattern and highlight
  function showLandmark(info) {
    gen++;
    const f = prepare({
      ...CAMA_ANCHIETA,
      ...(Array.isArray(info?.p) ? { p: info.p } : {}),
    });
    sel = f;
    drawHighlight(f);
    fill(f);
    const hasRegion = byId.has(f.id);
    $('#place-share').hidden = !hasRegion;
    opts.onSelect(hasRegion ? f.id : null);
    if (!panel.open) panel.show();
    panel.querySelector('.scroll').scrollTop = 0;
    requestAnimationFrame(() => reveal(f, false));
  }

  $('#place-close').addEventListener('click', () => { close(); opts.focusMap?.(); });
  $('#place-share').addEventListener('click', () => opts.share());

  return {
    view(x, y, scale) {
      view = [x, y, scale];
      want(x, y, scale);
      placeHighlight();
    },
    // Taps and opens await region fetches; each bumps `gen` and drops its result if a newer tap,
    // open or close happened meanwhile, so a slow earlier request can't override a later one or
    // reopen a panel the visitor already closed.
    async tap(x, y, scale) {
      const g = ++gen;
      await indexP;
      const reach = REACH_CSS * scale;
      const feats = await near(x - reach, y - reach, x + reach, y + reach);
      if (g !== gen) return;
      const f = opts.isDrawn(x, y) ? hitTest(feats, x, y, scale) : null;
      if (f) select(f); else close();
    },
    // `region`: the region key of the feature when the caller knows it (search, #43), so it is
    // fetched straight away instead of the regions around the view and `ids.json`
    async open(id, { center = false, region: key = null } = {}) {
      if (!validId(id)) return false;
      const g = ++gen;
      await indexP;
      if (key) await region(String(key), { demand: true });
      if (!byId.has(id) && view) {
        const [x, y, s] = view;
        await near(x - innerWidth * s, y - innerHeight * s, x + innerWidth * s, y + innerHeight * s);
      }
      if (!byId.has(id) && index.have.size) {
        const ids = await loadIds();
        if (ids[id]) await region(ids[id], { demand: true });
      }
      if (g !== gen) return null; // superseded: not "not found", so the caller keeps the URL
      const f = byId.get(id) ?? (id === CAMA_ANCHIETA.id ? CAMA_ANCHIETA : null);
      if (!f) return false;
      select(prepare(f), { center });
      return true;
    },
    aircraft: showAircraft,
    ship: showShip,
    landmark: showLandmark,
    close,
    selected: () => sel?.id ?? null,
  };
}

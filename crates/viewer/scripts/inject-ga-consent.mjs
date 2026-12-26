#!/usr/bin/env node
// Injects Google Analytics 4 with Consent Mode v2 (PT-BR) into built viewer HTML pages.
// Usage: node scripts/inject-ga-consent.mjs <GA_ID> <htmlFile...>
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const [, , rawId = '', ...files] = process.argv;
const gaId = rawId.trim();
if (!/^G-[A-Z0-9]+$/i.test(gaId) || /^G-X+$/i.test(gaId)) {
  console.error(`invalid PUBLIC_GA_ID format: ${rawId}`);
  process.exit(1);
}
if (!files.length) {
  console.error('usage: inject-ga-consent.mjs <GA_ID> <htmlFile...>');
  process.exit(1);
}

const STYLE_BLOCK = `<style>
  .analytics-consent {
    position: fixed;
    right: max(1rem, env(safe-area-inset-right));
    bottom: max(1rem, env(safe-area-inset-bottom));
    z-index: 9999;
    box-sizing: border-box;
    width: min(23rem, calc(100vw - 2rem));
    padding: 1rem 1.1rem 1.1rem;
    border: 2px solid #f4f1ea;
    background: #16181f;
    color: #f4f1ea;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.45);
    font-family: system-ui, -apple-system, sans-serif;
  }
  .analytics-consent[hidden] { display: none; }
  .analytics-consent-title { margin: 0 0 0.35rem; font: 700 1.05rem/1.2 inherit; }
  .analytics-consent-text { margin: 0 0 0.9rem; font-size: 0.92rem; line-height: 1.45; }
  .analytics-consent-actions { display: flex; flex-wrap: wrap; gap: 0.6rem; }
  .analytics-consent-actions button {
    min-height: 44px;
    padding: 0.5rem 1rem;
    border: 2px solid #f4f1ea;
    border-radius: 4px;
    font: 700 0.95rem/1 inherit;
    cursor: pointer;
  }
  .analytics-consent-accept { background: #f5c542; color: #16181f; }
  .analytics-consent-decline { background: #16181f; color: #f4f1ea; }
</style>`;

const BODY_BLOCK = `<section id="analytics-consent" class="analytics-consent" aria-labelledby="analytics-consent-title" hidden>
  <p id="analytics-consent-title" class="analytics-consent-title">Analytics</p>
  <p class="analytics-consent-text">
    Podemos contar sua visita com o Google Analytics? Ele permanece desativado, sem cookies, a menos que você aceite.
  </p>
  <div class="analytics-consent-actions">
    <button type="button" class="analytics-consent-accept" data-consent="granted">Aceitar</button>
    <button type="button" class="analytics-consent-decline" data-consent="denied">Recusar</button>
  </div>
</section>
<script data-ga-id="${gaId}">
  (() => {
    const scriptEl = document.currentScript;
    const id = scriptEl && scriptEl.dataset ? (scriptEl.dataset.gaId || '').trim() : '';
    if (!/^G-[A-Z0-9]+$/i.test(id)) return;
    const STORAGE_KEY = 'jonathanperis.analytics-consent';
    window.dataLayer = window.dataLayer || [];
    function gtag() { window.dataLayer.push(arguments); }
    gtag('consent', 'default', {
      ad_storage: 'denied',
      ad_user_data: 'denied',
      ad_personalization: 'denied',
      analytics_storage: 'denied',
      functionality_storage: 'denied',
      personalization_storage: 'denied',
      security_storage: 'denied',
    });

    let loaded = false;
    const load = () => {
      if (loaded) return;
      loaded = true;
      window.gtag = gtag;
      gtag('js', new Date());
      gtag('config', id);
      const s = document.createElement('script');
      s.async = true;
      s.src = \`https://www.googletagmanager.com/gtag/js?id=\${encodeURIComponent(id)}\`;
      s.onload = () => { if (read() !== 'granted') clearCookies(); };
      document.head.appendChild(s);
    };
    const read = () => {
      try { return localStorage.getItem(STORAGE_KEY); } catch { return null; }
    };
    const write = (value) => {
      try { localStorage.setItem(STORAGE_KEY, value); } catch { /* Ask again next visit. */ }
    };
    const clearCookies = () => {
      for (const cookie of document.cookie.split(';')) {
        const name = cookie.split('=')[0].trim();
        if (name === '_ga' || name.startsWith('_ga_')) {
          for (const domain of ['', \`; domain=\${location.hostname}\`, \`; domain=.\${location.hostname}\`]) {
            document.cookie = \`\${name}=; max-age=0; path=/\${domain}\`;
          }
        }
      }
    };

    const banner = document.getElementById('analytics-consent');
    const apply = (choice) => {
      if (choice === 'granted') {
        window.gtag = gtag;
        gtag('consent', 'update', { analytics_storage: 'granted' });
        load();
      } else {
        if (loaded) {
          gtag('consent', 'update', { analytics_storage: 'denied' });
          delete window.gtag;
        }
        clearCookies();
      }
    };

    const saved = read();
    if (saved === 'granted' || saved === 'denied') apply(saved);
    else if (banner) banner.hidden = false;

    let opener = null;
    const closeBanner = () => {
      if (!banner) return;
      banner.hidden = true;
      if (opener instanceof HTMLElement && !opener.hidden) {
        opener.focus();
      } else if (document.activeElement instanceof HTMLElement && banner.contains(document.activeElement)) {
        document.activeElement.blur();
      }
      opener = null;
    };

    if (banner) {
      banner.addEventListener('click', (event) => {
        const target = event.target instanceof Element ? event.target.closest('[data-consent]') : null;
        const choice = target && target.getAttribute('data-consent');
        if (!choice) return;
        write(choice);
        apply(choice);
        closeBanner();
      });
      banner.addEventListener('keydown', (event) => {
        if (event.key === 'Escape') closeBanner();
      });
    }
    for (const button of document.querySelectorAll('[data-analytics-settings]')) {
      button.hidden = false;
      button.addEventListener('click', () => {
        if (!banner) return;
        opener = button;
        banner.hidden = false;
        const first = banner.querySelector('[data-consent]');
        if (first instanceof HTMLElement) first.focus();
      });
    }
  })();
</script>`;

for (const file of files) {
  if (!existsSync(file)) continue;
  let html = readFileSync(file, 'utf8');
  if (!/<\/head>/i.test(html) || !/<\/body>/i.test(html)) {
    console.error(`missing </head> or </body> in ${file}`);
    process.exit(1);
  }
  html = html.replace(/<\/head>/i, () => `${STYLE_BLOCK}\n</head>`);
  html = html.replace(/<\/body>/i, () => `${BODY_BLOCK}\n</body>`);
  writeFileSync(file, html);
  console.log(`GA4 Consent Mode v2 injected into ${file}`);
}

---
name: "my-cynexc-branding"
description: "My own copy: add the cynexc animated logo, loading screen, and \"Developed by cynexc\" footer to any web app or page Cynexc builds."
---

# cynexc branding

Use this whenever building or updating a web app, site or page for Cynexc, or when asked for the cynexc logo, loader or credit footer.

Source design: GitHub `MasterIchi/youtubetv`, file `legacy/assets/loading-screen-design.html`.

## Rules
- Loader: full-screen, background `#0B0F14`, text `#F4F6F8`, accent `--cx` (default `#22D3EE`; alternates `#A3E635`, `#F59E0B`, `#A78BFA`). Show on app start, hide with `cxReady()` once the app is ready (minimum ~0.9s).
- Footer credit reads "Developed by" + small animated logo + wordmark "cyne**x**c" (x in accent, blinking).
- Font: Space Grotesk. Load from Google Fonts (`family=Space+Grotesk:wght@400;500;600`) and use it for the whole app unless told otherwise. A SemiBold TTF is in the youtubetv repo at `app/src/main/assets/fonts/SpaceGrotesk-SemiBold.ttf` if self-hosting.
- Respect `prefers-reduced-motion` (CSS below already does).

## CSS
```css
:root{--cx:#22D3EE}
@keyframes cx-spin{to{transform:rotate(360deg)}}@keyframes cx-pulse{0%,100%{transform:scale(1);opacity:1}50%{transform:scale(.55);opacity:.55}}
@keyframes cx-glow{0%,100%{opacity:.25;transform:scale(1)}50%{opacity:0;transform:scale(2.4)}}@keyframes cx-rise{from{opacity:0;transform:translateY(12px)}to{opacity:1;transform:none}}
@keyframes cx-blink{0%,45%,100%{opacity:1}55%,90%{opacity:.35}}@keyframes cx-bar{0%{transform:translateX(-100%)}100%{transform:translateX(250%)}}
.cx-orbit{transform-origin:32px 32px;animation:cx-spin 1.6s cubic-bezier(.6,.1,.4,.9) infinite}.cx-core{transform-origin:32px 32px;animation:cx-pulse 1.6s ease-in-out infinite}
.cx-halo{transform-origin:55px 32px;animation:cx-glow 1.6s ease-out infinite}.cx-x{color:var(--cx);animation:cx-blink 1.6s steps(1) infinite}
.cx-word{font-family:'Space Grotesk',system-ui,sans-serif;font-weight:600;letter-spacing:-.03em;line-height:1}
.cx-loader{position:fixed;inset:0;z-index:100;background:#0B0F14;color:#F4F6F8;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:28px;transition:opacity .4s}
.cx-loader.done{opacity:0;pointer-events:none}.cx-big{font-size:48px;animation:cx-rise .9s ease-out both .2s}
.cx-track{width:220px;height:4px;border-radius:2px;background:rgba(244,246,248,.1);overflow:hidden}.cx-fill{width:40%;height:100%;border-radius:2px;background:var(--cx);animation:cx-bar 1.4s cubic-bezier(.5,0,.5,1) infinite}
.cx-credit{display:flex;justify-content:center;align-items:center;gap:6px;padding:24px 16px 32px;font-size:12px;opacity:.75}
.cx{display:inline-flex;align-items:center;gap:5px}.cx .cx-word{font-size:15px}
@media (prefers-reduced-motion:reduce){.cx-orbit,.cx-core,.cx-halo,.cx-x,.cx-fill{animation-duration:6s}}
```

## Markup and script
```html
<!-- Loading screen: first thing inside <body> -->
<div id="cx-loader" class="cx-loader" role="status" aria-label="Loading">
  <svg width="120" height="120" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="22" fill="none" stroke="currentColor" stroke-opacity="0.12" stroke-width="7"/><g class="cx-orbit"><path d="M48.85 17.86 A22 22 0 1 0 48.85 46.14" fill="none" stroke="currentColor" stroke-width="7" stroke-linecap="round"/><circle class="cx-halo" cx="55" cy="32" r="5" fill="var(--cx)"/><circle cx="55" cy="32" r="5" fill="var(--cx)"/></g><circle class="cx-core" cx="32" cy="32" r="4" fill="currentColor"/></svg>
  <div class="cx-word cx-big">cyne<span class="cx-x">x</span>c</div>
  <div class="cx-track"><div class="cx-fill"></div></div>
</div>

<!-- Footer credit: end of <body> -->
<footer class="cx-credit">Developed by
  <span class="cx" aria-label="cynexc"><svg width="18" height="18" viewBox="0 0 64 64" aria-hidden="true"><circle cx="32" cy="32" r="22" fill="none" stroke="currentColor" stroke-opacity="0.12" stroke-width="7"/><g class="cx-orbit"><path d="M48.85 17.86 A22 22 0 1 0 48.85 46.14" fill="none" stroke="currentColor" stroke-width="7" stroke-linecap="round"/><circle class="cx-halo" cx="55" cy="32" r="5" fill="var(--cx)"/><circle cx="55" cy="32" r="5" fill="var(--cx)"/></g><circle class="cx-core" cx="32" cy="32" r="4" fill="currentColor"/></svg><b class="cx-word">cyne<span class="cx-x">x</span>c</b></span>
</footer>

<!-- Hide the loader when the app is ready (min ~0.9s so it doesn't flash) -->
<script>
  (function(){var t0=Date.now();window.cxReady=function(){setTimeout(function(){var l=document.getElementById('cx-loader');if(!l)return;l.classList.add('done');setTimeout(function(){l.remove()},500)},Math.max(0,900-(Date.now()-t0)))};})();
  // Call cxReady() when your app has loaded, or: window.addEventListener('load', cxReady)
</script>
```
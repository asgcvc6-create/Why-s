(() => {
  'use strict';
  if (window.top !== window || window.__mbInit) return;
  try { Object.defineProperty(window, '__mbInit', { value: 1 }); } catch (e) { return; }

  const K = '__NONCE__';
  const BAR = 46;
  let S = { tabs: [], active: 0, version: 0 };
  let pick = false;
  let T = '__THEME__';
  const PAL = {
    light: { bg: '#ffffff', fg: '#1f1f1f', ln: '#dadce0', ln2: '#e3e5e8', in: '#f1f3f4', act: '#e8eaed', mut: '#5f6368', sel: '#e8f0fe', dev: '#f8f9fa', ac: '#1a73e8', onac: '#ffffff', err: '#c5221f', errbg: '#fce8e6', warn: '#8a5a00', warnbg: '#fef7e0', ok: '#137333' },
    dark: { bg: '#202124', fg: '#e8eaed', ln: '#3c4043', ln2: '#35363a', in: '#303134', act: '#3c4043', mut: '#9aa0a6', sel: '#394457', dev: '#292a2d', ac: '#8ab4f8', onac: '#202124', err: '#f28b82', errbg: '#4a2a28', warn: '#fdd663', warnbg: '#403a22', ok: '#81c995' },
  };
  const mq = matchMedia('(prefers-color-scheme: dark)');
  const isDark = () => T === 'dark' || (T !== 'light' && mq.matches);
  const applyTheme = () => {
    const dark = isDark();
    const pal = PAL[dark ? 'dark' : 'light'];
    if (host) {
      for (const k in pal) host.style.setProperty('--' + k, pal[k]);
      host.style.colorScheme = dark ? 'dark' : 'light';
    }
    // the built-in start page follows the same theme
    if (document.documentElement && (location.hostname === 'tauri.localhost' || location.protocol === 'tauri:')) {
      document.documentElement.dataset.mbTheme = dark ? 'dark' : 'light';
    }
    if (ui.themeMenu) renderTheme();
  };
  mq.addEventListener('change', () => { if (T === 'system') applyTheme(); });

  // ---------- console capture (starts immediately so early logs are kept) ----------
  const logs = [];
  let paintLog = () => {};
  const fmt = (v) => {
    if (typeof v === 'string') return v;
    if (v instanceof Error) return v.stack || String(v);
    if (typeof Element !== 'undefined' && v instanceof Element) return v.outerHTML.slice(0, 3000);
    if (typeof v === 'function' || v === undefined || typeof v === 'symbol' || typeof v === 'bigint') return String(v);
    try {
      const seen = new WeakSet();
      return JSON.stringify(v, (k, x) => {
        if (x && typeof x === 'object') { if (seen.has(x)) return '[Circular]'; seen.add(x); }
        return x;
      }, 2);
    } catch (e) { return String(v); }
  };
  const push = (cls, text) => {
    logs.push({ cls, text: String(text).slice(0, 20000) });
    if (logs.length > 500) logs.shift();
    paintLog();
  };
  for (const level of ['log', 'info', 'warn', 'error', 'debug']) {
    const orig = console[level];
    console[level] = function (...a) {
      try { push(level === 'debug' ? 'info' : level, a.map(fmt).join(' ')); } catch (e) {}
      return orig.apply(this, a);
    };
  }
  addEventListener('error', (e) => {
    if (e.target && e.target !== window) push('error', 'Failed to load: ' + (e.target.src || e.target.href || e.target.tagName));
    else push('error', e.message + (e.lineno ? ' (line ' + e.lineno + ')' : ''));
  }, true);
  addEventListener('unhandledrejection', (e) => push('error', 'Unhandled: ' + fmt(e.reason)));

  // ---------- tiny DOM helper (no innerHTML: some sites forbid it) ----------
  const h = (tag, attrs, ...kids) => {
    const el = document.createElement(tag);
    for (const k in attrs || {}) {
      const v = attrs[k];
      if (k === 'on') for (const ev in v) el.addEventListener(ev, v[ev]);
      else if (k in el) el[k] = v;
      else el.setAttribute(k, v);
    }
    el.append(...kids.flat().filter((x) => x != null));
    return el;
  };

  const CSS = `
*{box-sizing:border-box;font:14px system-ui,sans-serif;-webkit-tap-highlight-color:transparent}
[hidden]{display:none!important}
.bar{position:fixed;top:0;left:0;right:0;height:${BAR}px;display:flex;align-items:center;gap:2px;padding:0 4px;background:var(--bg);border-bottom:1px solid var(--ln);color:var(--fg);direction:ltr}
button{background:none;border:0;border-radius:50%;width:38px;height:38px;font-size:19px;color:var(--fg);padding:0;flex:none}
button:active{background:var(--act)}
.bar,.menu,.tabs,.dev,.banner,.toast{z-index:2147483647}
.f{flex:1;min-width:0;display:flex}
.u{width:100%;min-width:0;height:36px;border:0;border-radius:18px;background:var(--in);padding:0 14px;font-size:16px;color:var(--fg);outline:0}
.cnt{border:2px solid var(--mut);border-radius:6px;width:24px;height:24px;font-size:12px;font-weight:700;line-height:20px;text-align:center;display:inline-block}
.menu,.tabs{position:fixed;background:var(--bg);color:var(--fg);box-shadow:0 2px 14px #0005;direction:rtl}
.menu{top:${BAR + 2}px;right:6px;border-radius:12px;padding:6px 0;min-width:190px}
.menu div{padding:13px 18px}
.menu div:active{background:var(--in)}
.tabs{top:${BAR}px;left:0;right:0;max-height:60vh;overflow:auto}
.row{display:flex;align-items:center;gap:8px;padding:6px 14px}
.row.on{background:var(--sel)}
.row span{flex:1;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
.new{color:var(--ac);font-weight:600;padding:14px}
.banner{position:fixed;bottom:0;left:0;right:0;display:flex;align-items:center;gap:8px;padding:6px 14px;background:var(--ac);color:var(--onac);direction:rtl}
.banner span{flex:1}
.banner button{width:auto;border-radius:16px;padding:0 14px;height:32px;font-size:14px;color:var(--onac);background:var(--bg)fff33}
.toast{position:fixed;bottom:64px;left:50%;transform:translateX(-50%);max-width:90vw;background:#323232;color:var(--onac);padding:10px 18px;border-radius:22px;direction:rtl}
.dev{position:fixed;top:${BAR}px;left:0;right:0;height:46vh;display:flex;flex-direction:column;background:var(--dev);color:var(--fg);border-bottom:2px solid var(--ac);direction:ltr}
.dh{display:flex;align-items:center;border-bottom:1px solid var(--ln)}
.dh .t{width:auto;border-radius:0;padding:0 12px;font-size:13px;height:34px}
.dh .t.on{color:var(--ac);border-bottom:2px solid var(--ac)}
.dh .sp{flex:1}
.dh button.x{width:34px;height:34px;font-size:15px}
.pane{flex:1;display:flex;flex-direction:column;min-height:0}
.logs{flex:1;overflow:auto;padding:4px 6px;font:12px ui-monospace,monospace}
.log{padding:4px 2px;border-bottom:1px solid var(--ln2);white-space:pre-wrap;word-break:break-word;font:12px ui-monospace,monospace;unicode-bidi:plaintext}
.log.error{color:var(--err);background:var(--errbg)}.log.warn{color:var(--warn);background:var(--warnbg)}
.log.cmd{color:var(--ac)}.log.res{color:var(--ok)}.log.info{color:var(--mut)}
.in{display:flex;gap:6px;padding:6px}
.in input,.in textarea{flex:1;min-width:0;border:1px solid var(--ln);border-radius:8px;padding:6px 8px;font:16px ui-monospace,monospace;background:var(--bg);color:var(--fg);outline:0;direction:ltr}
.in textarea{height:44px;resize:none}
.in button,.act{width:auto;border-radius:8px;padding:0 12px;height:36px;font-size:13px;background:var(--ac);color:var(--onac)}
.code{flex:1;margin:0 6px;border:1px solid var(--ln);border-radius:8px;padding:6px;font:12px ui-monospace,monospace;background:var(--bg);color:var(--fg);resize:none;outline:0;direction:ltr}
`;

  let host, root, ui = {};

  const send = (name, params) => {
    const q = new URLSearchParams(Object.assign({ k: K, cur: location.href }, params || {}));
    const a = document.createElement('a');
    a.href = 'mb://c/' + name + '?' + q;
    a.style.display = 'none';
    root.append(a);
    a.click();
    a.remove();
  };

  const isHome = () => location.hostname === 'tauri.localhost' || location.protocol === 'tauri:';
  const showUrl = () => {
    if (!ui.url) return;
    if (root.activeElement === ui.url) return;
    ui.url.value = isHome() ? '' : location.hostname.replace(/^www\./, '') || location.href;
  };
  const hideAll = () => { ui.menu.hidden = true; ui.tabs.hidden = true; if (ui.themeMenu) ui.themeMenu.hidden = true; };

  const renderTheme = () => {
    const opts = [['light', '☀️  فاتح'], ['dark', '🌙  داكن'], ['system', '⚙️  حسب النظام']];
    ui.themeMenu.replaceChildren(...opts.map(([v, label]) => h('div', {
      textContent: (T === v ? '✓  ' : '      ') + label,
      on: { click: () => { T = v; applyTheme(); hideAll(); send('theme', { v }); } },
    })));
  };

  const renderTabs = () => {
    ui.cnt.textContent = Math.max(S.tabs.length, 1);
    ui.tabs.replaceChildren(
      ...S.tabs.map((t, i) => h('div', {
        className: 'row' + (i === S.active ? ' on' : ''),
        on: { click: () => { hideAll(); if (i !== S.active) send('tab', { i }); } },
      }, h('span', { textContent: t.title }),
        h('button', { textContent: '✕', on: { click: (e) => { e.stopPropagation(); send('close', { i }); } } }))),
      h('div', { className: 'row new', textContent: '＋ تبويب جديد', on: { click: () => { hideAll(); send('new'); } } })
    );
  };

  const runConsole = () => {
    const code = ui.cmd.value.trim();
    if (!code) return;
    ui.cmd.value = '';
    push('cmd', '> ' + code);
    try {
      const r = (0, eval)(code);
      if (r && typeof r.then === 'function') r.then((v) => push('res', '← ' + fmt(v)), (e) => push('error', fmt(e)));
      else push('res', '← ' + fmt(r));
    } catch (e) {
      const blocked = e && (e.name === 'EvalError' || /unsafe-eval|Content Security/i.test(String(e.message)));
      push('error', blocked ? 'هذا الموقع يمنع تنفيذ الأوامر (CSP). ' + fmt(e) : fmt(e));
    }
  };

  const pathOf = (el) => {
    const parts = [];
    for (let n = el; n && n.nodeType === 1; n = n.parentElement) {
      if (!n.parentElement) { parts.unshift(n.localName); break; }
      parts.unshift(n.localName + ':nth-child(' + (Array.prototype.indexOf.call(n.parentElement.children, n) + 1) + ')');
    }
    return parts.join(' > ');
  };

  const build = () => {
    host = h('div');
    host.style.cssText = 'all:initial';
    root = host.attachShadow({ mode: 'closed' });
    try { const sh = new CSSStyleSheet(); sh.replaceSync(CSS); root.adoptedStyleSheets = [sh]; }
    catch (e) { root.append(h('style', { textContent: CSS })); }

    const btn = (text, fn) => h('button', { textContent: text, on: { click: fn } });
    ui.url = h('input', {
      className: 'u', type: 'text', placeholder: 'ابحث أو اكتب رابطاً', dir: 'auto',
      autocapitalize: 'off', autocomplete: 'off', spellcheck: false, enterKeyHint: 'go',
      on: {
        focus: () => { hideAll(); ui.url.value = isHome() ? '' : location.href; setTimeout(() => ui.url.select(), 0); },
        blur: () => setTimeout(showUrl, 0),
      },
    });
    ui.form = h('form', { className: 'f', on: { submit: (e) => { e.preventDefault(); const v = ui.url.value; ui.url.blur(); send('go', { u: v }); } } }, ui.url);
    ui.cnt = h('span', { className: 'cnt', textContent: '1' });
    ui.menu = h('div', { className: 'menu', hidden: true },
      h('div', { textContent: '🏠  الصفحة الرئيسية', on: { click: () => { hideAll(); send('home'); } } }),
      h('div', { textContent: '🛠  أدوات المطوّر F12', on: { click: () => { hideAll(); ui.dev.hidden = !ui.dev.hidden; paintLog(); } } }),
      h('div', { textContent: '⬆  فحص التحديث', on: { click: () => { hideAll(); send('update'); } } }),
      h('div', { textContent: '🎨  المظهر', on: { click: () => { hideAll(); renderTheme(); ui.themeMenu.hidden = false; } } }));
    ui.themeMenu = h('div', { className: 'menu', hidden: true });
    ui.tabs = h('div', { className: 'tabs', hidden: true });
    ui.banner = h('div', { className: 'banner', hidden: true });
    ui.toast = h('div', { className: 'toast', hidden: true });

    // developer tools
    ui.logs = h('div', { className: 'logs' });
    ui.cmd = h('textarea', { placeholder: 'document.title', autocapitalize: 'off', spellcheck: false });
    ui.sel = h('input', { value: 'html', autocapitalize: 'off', spellcheck: false });
    ui.code = h('textarea', { className: 'code', readOnly: true });
    ui.pCon = h('div', { className: 'pane' }, ui.logs,
      h('div', { className: 'in' }, ui.cmd, h('button', { textContent: '▶ تنفيذ', on: { click: runConsole } })));
    ui.pEl = h('div', { className: 'pane', hidden: true },
      h('div', { className: 'in' }, ui.sel,
        h('button', { textContent: 'عرض', on: { click: () => {
          try { const n = document.querySelector(ui.sel.value); ui.code.value = n ? n.outerHTML : '(لا يوجد عنصر)'; }
          catch (e) { ui.code.value = String(e); }
        } } }),
        h('button', { textContent: '👆 اختر', on: { click: () => { pick = true; ui.dev.hidden = true; push('info', 'المس أي عنصر في الصفحة…'); } } })),
      ui.code,
      h('div', { className: 'in' },
        h('button', { textContent: '✏️ تعديل', on: { click: () => { ui.code.readOnly = false; ui.code.focus(); } } }),
        h('button', { textContent: 'تطبيق على الصفحة', on: { click: () => {
          try {
            const n = document.querySelector(ui.sel.value);
            if (!n) throw new Error('العنصر غير موجود');
            if (n === document.documentElement) throw new Error('لا يمكن استبدال عنصر html');
            n.outerHTML = ui.code.value;
            push('info', 'تم التطبيق على ' + ui.sel.value);
          } catch (e) { push('error', fmt(e)); }
          ui.code.readOnly = true;
        } } })));
    const tabBtn = (text, pane) => h('button', { className: 't', textContent: text, on: { click: () => {
      ui.pCon.hidden = pane !== 'c'; ui.pEl.hidden = pane !== 'e';
      ui.tCon.classList.toggle('on', pane === 'c'); ui.tEl.classList.toggle('on', pane === 'e');
    } } });
    ui.tCon = tabBtn('Console', 'c'); ui.tCon.classList.add('on');
    ui.tEl = tabBtn('العناصر', 'e');
    ui.dev = h('div', { className: 'dev', hidden: true },
      h('div', { className: 'dh' }, ui.tCon, ui.tEl, h('span', { className: 'sp' }),
        h('button', { className: 'x', textContent: 'مسح', on: { click: () => { logs.length = 0; paintLog(); } } }),
        h('button', { className: 'x', textContent: '✕', on: { click: () => { ui.dev.hidden = true; } } })),
      ui.pCon, ui.pEl);

    paintLog = () => {
      if (!ui.dev || ui.dev.hidden) return;
      ui.logs.replaceChildren(...logs.map((l) => h('div', { className: 'log ' + l.cls, textContent: l.text })));
      ui.logs.scrollTop = ui.logs.scrollHeight;
    };

    const bar = h('div', { className: 'bar' },
      btn('←', () => history.back()), btn('→', () => history.forward()), btn('⟳', () => location.reload()),
      ui.form,
      h('button', { on: { click: () => { ui.menu.hidden = true; ui.themeMenu.hidden = true; ui.tabs.hidden = !ui.tabs.hidden; } } }, ui.cnt),
      btn('⋮', () => { ui.tabs.hidden = true; ui.themeMenu.hidden = true; ui.menu.hidden = !ui.menu.hidden; }));
    root.append(bar, ui.banner, ui.tabs, ui.menu, ui.themeMenu, ui.dev, ui.toast);
    applyTheme();
    renderTabs();
    showUrl();
  };

  const attach = () => {
    const de = document.documentElement;
    if (!de) return false;
    if (!host) build();
    if (!host.isConnected) de.append(host);
    de.style.setProperty('margin-top', BAR + 'px', 'important');
    return true;
  };

  const start = () => {
    if (attach()) {
      // keep the toolbar if the page rebuilds its <html> children
      new MutationObserver(() => { if (host && !host.isConnected) attach(); })
        .observe(document.documentElement, { childList: true });
      document.addEventListener('DOMContentLoaded', attach);
    } else {
      const mo = new MutationObserver(() => { if (attach()) { mo.disconnect(); start(); } });
      mo.observe(document, { childList: true });
    }
  };

  // element picker: runs before the page's own click handlers
  document.addEventListener('click', (e) => {
    if (!pick || !host || e.composedPath().includes(host)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    pick = false;
    ui.sel.value = pathOf(e.target);
    ui.code.value = e.target.outerHTML;
    ui.tCon.classList.remove('on'); ui.tEl.classList.add('on');
    ui.pCon.hidden = true; ui.pEl.hidden = false;
    ui.dev.hidden = false;
  }, true);
  addEventListener('hashchange', () => showUrl());
  addEventListener('popstate', () => showUrl());

  // The only thing Rust calls back into.
  Object.defineProperty(window, '__mb', {
    value: {
      set: (s) => { S = s; if (s.theme && s.theme !== T) { T = s.theme; } if (host) { renderTabs(); showUrl(); applyTheme(); } },
      toast: (msg) => {
        if (!host) return;
        ui.toast.textContent = msg; ui.toast.hidden = false;
        clearTimeout(ui.tt); ui.tt = setTimeout(() => { ui.toast.hidden = true; }, 3000);
      },
      update: (v) => {
        if (!host) return;
        ui.banner.replaceChildren(
          h('span', { textContent: 'يوجد تحديث جديد (' + v + ')' }),
          h('button', { textContent: 'تحديث', on: { click: () => send('install') } }),
          h('button', { textContent: '✕', on: { click: () => { ui.banner.hidden = true; } } }));
        ui.banner.hidden = false;
      },
    },
  });

  applyTheme();
  start();
})();


(function(){
  if (window.__artherFullscreenWatch) return;
  window.__artherFullscreenWatch = true;
  var last = null;
  function report(){
    var active = !!(document.fullscreenElement || document.webkitFullscreenElement || document.mozFullScreenElement || document.msFullscreenElement);
    if (active !== last) {
      last = active;
      try {
        if (window.ipc && window.ipc.postMessage) {
          window.ipc.postMessage(JSON.stringify({action:'page-fullscreen',active:active}));
        }
      } catch(e) {}
    }
  }
  ['fullscreenchange','webkitfullscreenchange','mozfullscreenchange','MSFullscreenChange'].forEach(function(e){
    document.addEventListener(e, report, false);
  });
  report();
})();
(function(){
  if (window.top !== window || window.__artherExtras) return;
  window.__artherExtras = true;
  var DARK_ID = '__arther_dark', READ_ID = '__arther_reader', WARN_ID = '__arther_warn';
  function darkOn(on){
    var el = document.getElementById(DARK_ID);
    if (!on) { if (el) el.remove(); return; }
    if (el) return;
    el = document.createElement('style'); el.id = DARK_ID;
    el.textContent = 'html{filter:invert(1) hue-rotate(180deg)!important;background:#fff}img,video,picture,canvas,svg image,iframe{filter:invert(1) hue-rotate(180deg)!important}';
    (document.head || document.documentElement).appendChild(el);
  }
  function toggleDark(){
    var on = !document.getElementById(DARK_ID);
    darkOn(on);
    try { localStorage.setItem('__arther_dark', on ? '1' : '0'); } catch(e) {}
  }
  function bestRoot(){
    var c = document.querySelector('article') || document.querySelector('main') || document.querySelector('[role=main]');
    if (c) return c;
    var best = document.body, score = 0;
    document.querySelectorAll('div,section').forEach(function(d){
      var n = 0;
      for (var i = 0; i < d.children.length; i++) if (d.children[i].tagName === 'P') n += d.children[i].textContent.length;
      if (n > score) { score = n; best = d; }
    });
    return best;
  }
  function toggleReader(){
    var old = document.getElementById(READ_ID);
    if (old) { old.remove(); document.documentElement.style.overflow = ''; return; }
    var root = bestRoot(), box = document.createElement('div');
    box.id = READ_ID;
    box.style.cssText = 'position:fixed;inset:0;z-index:2147483647;overflow:auto;background:#f6f1e7;color:#222;font:20px/1.7 Georgia,serif;padding:6vh 0';
    var col = document.createElement('div');
    col.style.cssText = 'max-width:680px;margin:0 auto;padding:0 22px';
    var h = document.createElement('h1');
    h.textContent = document.title;
    h.style.cssText = 'font:700 34px/1.25 Georgia,serif;margin:0 0 26px';
    col.appendChild(h);
    var n = 0;
    root.querySelectorAll('h2,h3,p,li,blockquote,pre').forEach(function(e){
      var t = (e.textContent || '').trim();
      if (t.length < 25 && e.tagName !== 'H2' && e.tagName !== 'H3') return;
      var o = document.createElement(e.tagName === 'LI' ? 'p' : (e.tagName === 'PRE' ? 'pre' : e.tagName.toLowerCase()));
      o.textContent = t; o.style.margin = '0 0 18px';
      if (o.tagName === 'PRE') o.style.cssText += ';white-space:pre-wrap;font:15px/1.5 monospace';
      col.appendChild(o); n++;
    });
    if (!n) { var m = document.createElement('p'); m.textContent = 'No readable article text found on this page.'; col.appendChild(m); }
    var hint = document.createElement('p');
    hint.textContent = 'Reader mode. Press Esc or Alt+R to close.';
    hint.style.cssText = 'font:12px sans-serif;color:#888;margin-top:40px';
    col.appendChild(hint);
    box.appendChild(col); document.documentElement.appendChild(box);
    document.documentElement.style.overflow = 'hidden';
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.metaKey) {
      var k = (e.key || '').toLowerCase();
      if (k === 'r') { e.preventDefault(); toggleReader(); }
      else if (k === 'd') { e.preventDefault(); toggleDark(); }
    } else if (e.key === 'Escape' && document.getElementById(READ_ID)) { toggleReader(); }
  }, true);
  function init(){
    try { if (localStorage.getItem('__arther_dark') === '1') darkOn(true); } catch(e) {}
    if (location.protocol === 'http:' && document.querySelector('input[type=password]') && !document.getElementById(WARN_ID)) {
      var w = document.createElement('div'); w.id = WARN_ID;
      w.textContent = 'Not secure: this page asks for a password over plain HTTP. Anyone on the network can read it.';
      w.style.cssText = 'position:fixed;top:0;left:0;right:0;z-index:2147483646;background:#b91c1c;color:#fff;font:600 13px sans-serif;padding:8px 14px;text-align:center';
      var x = document.createElement('span'); x.textContent = '  [dismiss]'; x.style.cursor = 'pointer';
      x.onclick = function(){ w.remove(); }; w.appendChild(x);
      document.documentElement.appendChild(w);
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init); else init();
})();

(function(){
  if (window.top !== window || window.__arProg) return;
  window.__arProg = true;
  var bar, top, tick = false;
  function mk(){
    if (bar || !document.body) return;
    bar = document.createElement('div');
    bar.style.cssText = 'position:fixed;left:0;top:0;height:3px;width:0;z-index:2147483646;pointer-events:none;background:linear-gradient(90deg,#7c6bff,#3ed9e8);transition:width .08s linear;display:none';
    top = document.createElement('div');
    top.textContent = '\u2191';
    top.style.cssText = 'position:fixed;right:18px;bottom:18px;width:38px;height:38px;border-radius:50%;z-index:2147483646;display:none;place-items:center;font:700 18px sans-serif;color:#fff;background:linear-gradient(135deg,#7c6bff,#3ed9e8);box-shadow:0 6px 18px rgba(0,0,0,.35);cursor:pointer;opacity:.9';
    top.onclick = function(){ window.scrollTo({top:0,behavior:'smooth'}); };
    document.documentElement.appendChild(bar); document.documentElement.appendChild(top);
  }
  function upd(){
    tick = false; mk(); if (!bar) return;
    var h = document.documentElement.scrollHeight - window.innerHeight, y = window.scrollY;
    if (h < window.innerHeight * 0.6) { bar.style.display = 'none'; top.style.display = 'none'; return; }
    bar.style.display = 'block'; bar.style.width = Math.min(100, y / h * 100) + '%';
    top.style.display = y > window.innerHeight ? 'grid' : 'none';
  }
  window.addEventListener('scroll', function(){ if (!tick) { tick = true; requestAnimationFrame(upd); } }, {passive:true});
})();

(function(){
  if (window.top !== window || window.__arSel) return;
  window.__arSel = true;
  var box = null, t = null;
  function hide(){ if (box) { box.remove(); box = null; } }
  function show(){
    var s = window.getSelection(), txt = s ? s.toString().trim() : '';
    if (txt.length < 20 || s.rangeCount === 0) { hide(); return; }
    var r = s.getRangeAt(0).getBoundingClientRect();
    if (!r || (!r.width && !r.height)) { hide(); return; }
    var w = txt.split(/\s+/).length, mins = Math.max(1, Math.round(w / 220));
    if (!box) {
      box = document.createElement('div');
      box.style.cssText = 'position:fixed;z-index:2147483646;display:flex;gap:8px;align-items:center;padding:6px 10px;border-radius:12px;font:600 12px system-ui,sans-serif;color:#fff;background:#12141c;border:1px solid #7c6bff;box-shadow:0 8px 24px rgba(0,0,0,.4)';
      document.documentElement.appendChild(box);
    }
    box.innerHTML = '<span style="opacity:.8"></span><button style="border:0;border-radius:8px;padding:4px 9px;font:inherit;color:#fff;cursor:pointer;background:linear-gradient(135deg,#7c6bff,#3ed9e8)">Copy</button>';
    box.firstChild.textContent = w + ' words \u00b7 ' + mins + ' min read';
    box.lastChild.onmousedown = function(e){ e.preventDefault(); try { navigator.clipboard.writeText(txt); box.lastChild.textContent = 'Copied'; } catch(x) {} };
    var top = r.top - 44; if (top < 6) top = r.bottom + 8;
    box.style.top = top + 'px'; box.style.left = Math.max(6, Math.min(window.innerWidth - 220, r.left)) + 'px';
  }
  document.addEventListener('selectionchange', function(){ clearTimeout(t); t = setTimeout(show, 250); });
  document.addEventListener('mousedown', function(e){ if (box && !box.contains(e.target)) hide(); }, true);
  window.addEventListener('scroll', hide, {passive:true});
})();

(function(){
  if (window.top !== window || window.__arLb) return;
  window.__arLb = true;
  function close(){ var o = document.getElementById('__ar_lb'); if (o) o.remove(); }
  document.addEventListener('click', function(e){
    if (!e.altKey) return;
    var img = e.target && e.target.closest ? e.target.closest('img') : null;
    if (!img) return;
    var src = img.currentSrc || img.src; if (!src) return;
    e.preventDefault(); e.stopPropagation(); close();
    var o = document.createElement('div'); o.id = '__ar_lb';
    o.style.cssText = 'position:fixed;inset:0;z-index:2147483647;background:rgba(5,7,16,.88);display:grid;place-items:center;cursor:zoom-out';
    var i = document.createElement('img'); i.src = src;
    i.style.cssText = 'max-width:94vw;max-height:92vh;border-radius:10px;box-shadow:0 20px 70px rgba(0,0,0,.6);object-fit:contain';
    o.appendChild(i); o.onclick = close;
    document.documentElement.appendChild(o);
  }, true);
  document.addEventListener('keydown', function(e){ if (e.key === 'Escape') close(); });
})();

(function(){
  if (window.top !== window || window.__arOutline) return;
  window.__arOutline = true;
  function toggle(){
    var old = document.getElementById('__ar_outline');
    if (old) { old.remove(); return; }
    var hs = Array.prototype.slice.call(document.querySelectorAll('h1,h2,h3')).filter(function(h){ return h.textContent.trim() && h.offsetParent !== null; }).slice(0, 80);
    var p = document.createElement('div'); p.id = '__ar_outline';
    p.style.cssText = 'position:fixed;top:14px;right:14px;width:280px;max-height:72vh;overflow:auto;z-index:2147483646;background:#12141c;color:#e8eaf2;border:1px solid #7c6bff;border-radius:14px;padding:10px;font:13px system-ui,sans-serif;box-shadow:0 14px 40px rgba(0,0,0,.5)';
    var t = document.createElement('div'); t.textContent = hs.length ? 'On this page' : 'No headings found';
    t.style.cssText = 'font-weight:700;margin:2px 6px 8px;opacity:.8'; p.appendChild(t);
    hs.forEach(function(h){
      var d = document.createElement('div'), lv = +h.tagName.charAt(1);
      d.textContent = h.textContent.trim().slice(0, 80);
      d.style.cssText = 'padding:6px 8px;border-radius:8px;cursor:pointer;margin-left:' + ((lv - 1) * 12) + 'px;' + (lv === 1 ? 'font-weight:700' : '');
      d.onmouseenter = function(){ d.style.background = 'rgba(255,255,255,.08)'; };
      d.onmouseleave = function(){ d.style.background = ''; };
      d.onclick = function(){ h.scrollIntoView({behavior:'smooth', block:'start'}); };
      p.appendChild(d);
    });
    document.documentElement.appendChild(p);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'o' || e.key === 'O')) { e.preventDefault(); toggle(); }
    else if (e.key === 'Escape') { var o = document.getElementById('__ar_outline'); if (o) o.remove(); }
  });
})();

(function(){
  if (window.top !== window || window.__arHl) return;
  window.__arHl = true;
  var K = '__ar_hl:' + location.origin + location.pathname;
  function load(){ try { return JSON.parse(localStorage.getItem(K) || '[]'); } catch(e) { return []; } }
  function save(a){ try { localStorage.setItem(K, JSON.stringify(a.slice(0, 50))); } catch(e) {} }
  function mark(range){
    var m = document.createElement('mark');
    m.style.cssText = 'background:#fde047;color:#111;border-radius:3px;padding:0 1px';
    m.setAttribute('data-ar-hl', '1');
    try { range.surroundContents(m); return true; } catch(e) { return false; }
  }
  function apply(txt){
    var w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, null), n;
    while ((n = w.nextNode())) {
      if (n.parentNode && /^(SCRIPT|STYLE|MARK|TEXTAREA)$/.test(n.parentNode.nodeName)) continue;
      var i = n.nodeValue.indexOf(txt);
      if (i >= 0) { var r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + txt.length); return mark(r); }
    }
    return false;
  }
  function init(){ if (document.body) load().forEach(apply); }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'h' || e.key === 'H'))) return;
    var s = window.getSelection(); if (!s || s.rangeCount === 0 || s.isCollapsed) return;
    var txt = s.toString(); if (txt.length < 3 || txt.length > 400 || txt.indexOf('\n') >= 0) return;
    e.preventDefault();
    if (mark(s.getRangeAt(0))) { var a = load(); a.push(txt); save(a); s.removeAllRanges(); }
  });
  document.addEventListener('dblclick', function(e){
    var m = e.target && e.target.closest ? e.target.closest('mark[data-ar-hl]') : null;
    if (!m || !e.altKey) return;
    var t = m.textContent, a = load(), i = a.indexOf(t); if (i >= 0) { a.splice(i, 1); save(a); }
    m.replaceWith(document.createTextNode(t));
  });
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', function(){ setTimeout(init, 400); }); else setTimeout(init, 400);
})();

(function(){
  if (window.top !== window || window.__arRuler) return;
  window.__arRuler = true;
  var el = null, y = 200, tick = false;
  function paint(){
    tick = false; if (!el) return;
    var a = Math.max(0, y - 36), b = y + 36;
    el.style.background = 'linear-gradient(to bottom,rgba(0,0,0,.62) 0,rgba(0,0,0,.62) ' + a + 'px,transparent ' + a + 'px,transparent ' + b + 'px,rgba(0,0,0,.62) ' + b + 'px,rgba(0,0,0,.62) 100%)';
  }
  function move(e){ y = e.clientY; if (!tick) { tick = true; requestAnimationFrame(paint); } }
  function toggle(){
    if (el) { el.remove(); el = null; document.removeEventListener('mousemove', move, true); return; }
    el = document.createElement('div');
    el.style.cssText = 'position:fixed;inset:0;z-index:2147483645;pointer-events:none';
    document.documentElement.appendChild(el);
    document.addEventListener('mousemove', move, true); paint();
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'l' || e.key === 'L')) { e.preventDefault(); toggle(); }
    else if (e.key === 'Escape' && el) toggle();
  });
})();

(function(){
  if (window.top !== window || window.__arAuto) return;
  window.__arAuto = true;
  var on = false, speed = 1, acc = 0, hud = null, raf = 0;
  function show(){
    if (!hud) { hud = document.createElement('div'); hud.style.cssText = 'position:fixed;right:14px;bottom:14px;z-index:2147483646;background:rgba(20,20,28,.9);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 12px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(hud); }
    hud.textContent = 'Auto-scroll ' + speed + 'x  (Alt+Up/Down speed, Esc stop)';
  }
  function step(){
    if (!on) return;
    acc += speed * 0.6; var d = Math.floor(acc); if (d) { acc -= d; window.scrollBy(0, d); }
    if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2) { stop(); return; }
    raf = requestAnimationFrame(step);
  }
  function stop(){ on = false; cancelAnimationFrame(raf); if (hud) { hud.remove(); hud = null; } }
  function start(){ on = true; show(); raf = requestAnimationFrame(step); }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'j' || e.key === 'J')) { e.preventDefault(); on ? stop() : start(); return; }
    if (!on) return;
    if (e.key === 'Escape') stop();
    else if (e.key === 'ArrowUp' && e.altKey) { e.preventDefault(); speed = Math.min(10, speed + 1); show(); }
    else if (e.key === 'ArrowDown' && e.altKey) { e.preventDefault(); speed = Math.max(1, speed - 1); show(); }
  });
  window.addEventListener('wheel', function(){ if (on) stop(); }, { passive: true });
})();

(function(){
  if (window.top !== window || window.__arHints) return;
  window.__arHints = true;
  var box = null, map = {}, typed = '';
  var AL = 'asdfghjklqwertyuiopzxcvbnm';
  function label(i, n){ var l = n > AL.length ? 2 : 1; if (l === 1) return AL[i]; return AL[Math.floor(i / AL.length)] + AL[i % AL.length]; }
  function off(){ if (box) { box.remove(); box = null; } map = {}; typed = ''; document.removeEventListener('keydown', onKey, true); }
  function onKey(e){
    if (e.key === 'Escape') { e.preventDefault(); off(); return; }
    if (e.ctrlKey || e.altKey || e.metaKey || e.key.length !== 1) return;
    e.preventDefault(); e.stopPropagation();
    typed += e.key.toLowerCase();
    var hit = map[typed];
    if (hit) { off(); hit.focus && hit.focus(); hit.click(); return; }
    var any = Object.keys(map).some(function(k){ return k.indexOf(typed) === 0; });
    if (!any) { off(); return; }
    [].forEach.call(box.children, function(c){ c.style.display = c.dataset.k.indexOf(typed) === 0 ? '' : 'none'; });
  }
  function on(){
    var els = [].filter.call(document.querySelectorAll('a[href],button,input:not([type=hidden]),select,textarea,[role=button]'), function(el){
      var r = el.getBoundingClientRect();
      return r.width > 4 && r.height > 4 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
    }).slice(0, 200);
    if (!els.length) return;
    box = document.createElement('div');
    box.style.cssText = 'position:fixed;inset:0;z-index:2147483646;pointer-events:none';
    els.forEach(function(el, i){
      var k = label(i, els.length), r = el.getBoundingClientRect(), t = document.createElement('span');
      map[k] = el; t.dataset.k = k; t.textContent = k.toUpperCase();
      t.style.cssText = 'position:absolute;left:' + Math.max(0, r.left) + 'px;top:' + Math.max(0, r.top) + 'px;background:#ffd84d;color:#111;font:700 11px/1 system-ui,sans-serif;padding:2px 4px;border-radius:4px;box-shadow:0 1px 4px rgba(0,0,0,.4)';
      box.appendChild(t);
    });
    document.documentElement.appendChild(box);
    document.addEventListener('keydown', onKey, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'k' || e.key === 'K')) { e.preventDefault(); box ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arCalm) return;
  window.__arCalm = true;
  var st = null, pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483646;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1800);
  }
  function toggle(){
    if (st) { st.remove(); st = null; toast('Animations back on'); return; }
    st = document.createElement('style');
    st.textContent = '*,*::before,*::after{animation:none!important;transition:none!important;scroll-behavior:auto!important}';
    (document.head || document.documentElement).appendChild(st);
    [].forEach.call(document.querySelectorAll('video'), function(v){ try { v.pause(); } catch (x) {} });
    [].forEach.call(document.querySelectorAll('img[src$=".gif"]'), function(i){
      try { var c = document.createElement('canvas'); c.width = i.naturalWidth; c.height = i.naturalHeight; c.getContext('2d').drawImage(i, 0, 0); i.dataset.arSrc = i.src; i.src = c.toDataURL(); } catch (x) {}
    });
    toast('Calm mode: animations and videos paused (Alt+G)');
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'g' || e.key === 'G')) { e.preventDefault(); toggle(); }
  });
})();

(function(){
  if (window.top !== window || window.__arGal) return;
  window.__arGal = true;
  var ov = null;
  function off(){ if (ov) { ov.remove(); ov = null; document.removeEventListener('keydown', esc, true); } }
  function esc(e){ if (e.key === 'Escape') { e.preventDefault(); off(); } }
  function on(){
    var seen = {}, list = [].filter.call(document.images, function(i){
      var u = i.currentSrc || i.src;
      if (!u || seen[u] || i.naturalWidth < 80 || i.naturalHeight < 80) return false;
      seen[u] = 1; return true;
    }).slice(0, 120);
    ov = document.createElement('div');
    ov.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:rgba(12,12,18,.96);overflow:auto;padding:24px;font:13px system-ui,sans-serif;color:#ddd';
    var h = document.createElement('div');
    h.textContent = list.length + ' images on this page. Click one to open it. Esc closes.';
    h.style.cssText = 'margin-bottom:16px;font-weight:600';
    var g = document.createElement('div');
    g.style.cssText = 'display:grid;grid-template-columns:repeat(auto-fill,minmax(180px,1fr));gap:12px';
    list.forEach(function(i){
      var u = i.currentSrc || i.src, c = document.createElement('a');
      c.href = u; c.target = '_blank'; c.style.cssText = 'display:block;background:#1d1d28;border-radius:10px;overflow:hidden;text-decoration:none;color:#aaa';
      var m = document.createElement('img'); m.src = u; m.style.cssText = 'width:100%;height:130px;object-fit:cover;display:block';
      var t = document.createElement('div'); t.textContent = i.naturalWidth + ' x ' + i.naturalHeight; t.style.cssText = 'padding:6px 8px;font-size:11px';
      c.appendChild(m); c.appendChild(t); g.appendChild(c);
    });
    ov.appendChild(h); ov.appendChild(g); document.documentElement.appendChild(ov);
    document.addEventListener('keydown', esc, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'i' || e.key === 'I')) { e.preventDefault(); ov ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arLinks) return;
  window.__arLinks = true;
  var ov = null;
  function off(){ if (ov) { ov.remove(); ov = null; document.removeEventListener('keydown', esc, true); } }
  function esc(e){ if (e.key === 'Escape') { e.preventDefault(); off(); } }
  function on(){
    var seen = {}, all = [];
    [].forEach.call(document.querySelectorAll('a[href]'), function(a){
      var u = a.href; if (!/^https?:/.test(u) || seen[u]) return; seen[u] = 1;
      all.push({ u: u, t: (a.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 90) || u });
    });
    all = all.slice(0, 500);
    ov = document.createElement('div');
    ov.style.cssText = 'position:fixed;top:0;right:0;bottom:0;width:min(440px,100vw);z-index:2147483646;background:#14141c;color:#e6e6ee;font:13px system-ui,sans-serif;display:flex;flex-direction:column;box-shadow:-8px 0 30px rgba(0,0,0,.5)';
    var q = document.createElement('input');
    q.placeholder = all.length + ' links. Type to filter, Esc closes';
    q.style.cssText = 'margin:14px;padding:10px 12px;border-radius:10px;border:1px solid #333;background:#1d1d28;color:#fff;font:14px system-ui,sans-serif;outline:none';
    var box = document.createElement('div'); box.style.cssText = 'overflow:auto;flex:1;padding:0 14px 14px';
    function draw(){
      var f = q.value.toLowerCase(); box.textContent = '';
      all.filter(function(x){ return !f || x.t.toLowerCase().indexOf(f) >= 0 || x.u.toLowerCase().indexOf(f) >= 0; }).slice(0, 200).forEach(function(x){
        var a = document.createElement('a'); a.href = x.u; a.target = '_blank';
        a.style.cssText = 'display:block;padding:7px 9px;border-radius:8px;text-decoration:none;color:#e6e6ee;margin-bottom:2px';
        var t = document.createElement('div'); t.textContent = x.t; t.style.fontWeight = '600';
        var s = document.createElement('div'); s.textContent = x.u.slice(0, 80); s.style.cssText = 'font-size:11px;color:#8b8ba0';
        a.appendChild(t); a.appendChild(s); box.appendChild(a);
      });
    }
    q.addEventListener('input', draw); draw();
    ov.appendChild(q); ov.appendChild(box); document.documentElement.appendChild(ov);
    document.addEventListener('keydown', esc, true); q.focus();
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'a' || e.key === 'A')) { e.preventDefault(); ov ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arCol) return;
  window.__arCol = true;
  var K = 'arther.col.' + location.hostname, st = null;
  function set(v){
    if (v && !st) {
      st = document.createElement('style');
      st.textContent = 'body{max-width:760px!important;margin-left:auto!important;margin-right:auto!important;padding-left:16px!important;padding-right:16px!important;box-sizing:border-box!important}';
      (document.head || document.documentElement).appendChild(st);
    } else if (!v && st) { st.remove(); st = null; }
    try { v ? localStorage.setItem(K, '1') : localStorage.removeItem(K); } catch (x) {}
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'w' || e.key === 'W')) { e.preventDefault(); set(!st); }
  });
  try { if (localStorage.getItem(K)) set(true); } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arZoom) return;
  window.__arZoom = true;
  var K = 'arther.zoom.' + location.hostname, steps = [1, 1.15, 1.3, 1.5], i = 0, st = null, pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483646;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1500);
  }
  function apply(){
    if (!st) { st = document.createElement('style'); (document.head || document.documentElement).appendChild(st); }
    st.textContent = i ? 'body{zoom:' + steps[i] + '!important}' : '';
    try { i ? localStorage.setItem(K, String(i)) : localStorage.removeItem(K); } catch (x) {}
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'z' || e.key === 'Z')) {
      e.preventDefault(); i = (i + 1) % steps.length; apply(); toast('Text size ' + Math.round(steps[i] * 100) + '% for this site');
    }
  });
  try { var s = parseInt(localStorage.getItem(K), 10); if (s > 0 && s < steps.length) { i = s; apply(); } } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arSpeak) return;
  window.__arSpeak = true;
  var pill = null;
  function say(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483646;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t;
  }
  function hide(){ if (pill) { pill.remove(); pill = null; } }
  function stop(){ try { speechSynthesis.cancel(); } catch (x) {} hide(); }
  function start(){
    var s = window.getSelection(), txt = s ? s.toString().trim() : '';
    if (!txt) { var m = document.querySelector('article,main,[role=main]') || document.body; txt = (m.innerText || '').trim(); }
    txt = txt.replace(/\s+/g, ' ').slice(0, 30000);
    if (!txt || !window.speechSynthesis) return;
    var chunks = txt.match(/[^.!?\u061f]+[.!?\u061f]*\s*/g) || [txt], i = 0;
    speechSynthesis.cancel();
    say('Reading aloud (Alt+V or Esc to stop)');
    (function next(){
      if (i >= chunks.length) { hide(); return; }
      var u = new SpeechSynthesisUtterance(chunks[i++]);
      u.lang = document.documentElement.lang || navigator.language;
      u.onend = next; u.onerror = hide;
      speechSynthesis.speak(u);
    })();
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'v' || e.key === 'V')) {
      e.preventDefault(); (pill ? stop : start)();
    } else if (e.key === 'Escape' && pill) stop();
  });
})();

(function(){
  if (window.top !== window || window.__arZap) return;
  window.__arZap = true;
  var K = 'arther.zap.' + location.hostname, mode = false, cur = null, hideSt = null, pill = null;
  function load(){ try { return JSON.parse(localStorage.getItem(K) || '[]'); } catch (x) { return []; } }
  function save(a){ try { a.length ? localStorage.setItem(K, JSON.stringify(a)) : localStorage.removeItem(K); } catch (x) {} }
  function css(){
    if (!hideSt) { hideSt = document.createElement('style'); (document.head || document.documentElement).appendChild(hideSt); }
    hideSt.textContent = load().map(function(s){ return s + '{display:none!important}'; }).join('');
  }
  function sel(el){
    var p = [];
    while (el && el.nodeType === 1 && el !== document.body && el !== document.documentElement) {
      var n = el.tagName.toLowerCase();
      if (el.id && /^[A-Za-z][\w-]*$/.test(el.id)) { p.unshift(n + '#' + el.id); break; }
      var i = 1, s = el; while ((s = s.previousElementSibling)) if (s.tagName === el.tagName) i++;
      p.unshift(n + ':nth-of-type(' + i + ')'); el = el.parentElement;
    }
    return 'body>' + p.join('>');
  }
  function note(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t;
  }
  function mark(el){ if (cur) cur.style.outline = cur.__o || ''; cur = el; if (el) { el.__o = el.style.outline; el.style.outline = '2px solid #ff4d6d'; } }
  function over(e){ mark(e.target); }
  function click(e){
    e.preventDefault(); e.stopPropagation();
    var el = e.target, a = load(); a.push(sel(el)); mark(null); save(a); css();
    note('Hidden. Click another, or Esc to finish.');
  }
  function key(e){ if (e.key === 'Escape') { e.preventDefault(); end(); } }
  function end(){
    mode = false; mark(null);
    document.removeEventListener('mouseover', over, true); document.removeEventListener('click', click, true); document.removeEventListener('keydown', key, true);
    if (pill) { pill.remove(); pill = null; }
  }
  function begin(){
    mode = true; note('Click anything to hide it on this site. Esc to finish.');
    document.addEventListener('mouseover', over, true); document.addEventListener('click', click, true); document.addEventListener('keydown', key, true);
  }
  document.addEventListener('keydown', function(e){
    if (!e.altKey || e.ctrlKey || (e.key !== 'x' && e.key !== 'X')) return;
    e.preventDefault();
    if (e.shiftKey) { save([]); css(); note('Hidden items restored'); setTimeout(function(){ if (!mode && pill) { pill.remove(); pill = null; } }, 1500); return; }
    mode ? end() : begin();
  });
  if (load().length) { css(); }
})();

(function(){
  if (window.top !== window || window.__arTbl) return;
  window.__arTbl = true;
  var pill = null;
  function note(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483646;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2200);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 't' || e.key === 'T'))) return;
    e.preventDefault();
    var hov = document.querySelectorAll(':hover'), el = hov.length ? hov[hov.length - 1] : null;
    var t = el && el.closest ? el.closest('table') : null;
    if (!t) { var all = document.querySelectorAll('table'); t = all.length === 1 ? all[0] : null; }
    if (!t) { note('Point the mouse at a table, then press Alt+T'); return; }
    var rows = [].map.call(t.rows, function(r){
      return [].map.call(r.cells, function(c){ return (c.innerText || '').trim().replace(/\s+/g, ' ').replace(/\t/g, ' '); }).join('\t');
    }).join('\n');
    function ok(){ note('Table copied (' + t.rows.length + ' rows). Paste it into a spreadsheet.'); }
    if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(rows).then(ok, function(){ note('Copy was blocked on this page'); });
    else note('Copy is not available here');
  });
})();

(function(){
  if (window.top !== window || window.__arWarm) return;
  window.__arWarm = true;
  var K = 'arther.warm.' + location.hostname, lv = [0, 'rgba(255,190,110,.20)', 'rgba(255,160,70,.34)', 'rgba(255,130,40,.46)'], i = 0, el = null, pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1500);
  }
  function apply(){
    if (!i) { if (el) { el.remove(); el = null; } try { localStorage.removeItem(K); } catch (x) {} return; }
    if (!el) { el = document.createElement('div'); el.style.cssText = 'position:fixed;inset:0;z-index:2147483644;pointer-events:none;mix-blend-mode:multiply'; document.documentElement.appendChild(el); }
    el.style.background = lv[i];
    try { localStorage.setItem(K, String(i)); } catch (x) {}
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'n' || e.key === 'N')) {
      e.preventDefault(); i = (i + 1) % lv.length; apply();
      toast(['Warm tint off', 'Warm tint: light', 'Warm tint: medium', 'Warm tint: strong'][i]);
    }
  });
  try { var s = parseInt(localStorage.getItem(K), 10); if (s > 0 && s < lv.length) { i = s; apply(); } } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arPip) return;
  window.__arPip = true;
  var pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2000);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'p' || e.key === 'P'))) return;
    e.preventDefault();
    if (document.pictureInPictureElement) { document.exitPictureInPicture().catch(function(){}); return; }
    var best = null, area = 0;
    [].forEach.call(document.querySelectorAll('video'), function(v){
      var r = v.getBoundingClientRect(), a = r.width * r.height;
      if (a > area && v.readyState > 0 && !v.disablePictureInPicture) { area = a; best = v; }
    });
    if (!best) { toast('No video found on this page'); return; }
    if (!best.requestPictureInPicture) { toast('Floating video is not available here'); return; }
    best.requestPictureInPicture().then(function(){ toast('Floating video on. Alt+P to put it back'); }, function(){ toast('This video cannot float'); });
  });
})();

(function(){
  if (window.top !== window || window.__arRate) return;
  window.__arRate = true;
  var pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;top:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:700 15px system-ui,sans-serif;padding:7px 16px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1200);
  }
  function pick(){
    var best = null, area = 0;
    [].forEach.call(document.querySelectorAll('video,audio'), function(v){
      var r = v.getBoundingClientRect(), a = r.width * r.height + (v.paused ? 0 : 1e6);
      if (a >= area) { area = a; best = v; }
    });
    return best;
  }
  document.addEventListener('keydown', function(e){
    if (!e.altKey || e.ctrlKey || e.shiftKey) return;
    var k = e.key; if (k !== ']' && k !== '[' && k !== '\\') return;
    var v = pick(); if (!v) return;
    e.preventDefault();
    var r = k === '\\' ? 1 : v.playbackRate + (k === ']' ? 0.25 : -0.25);
    r = Math.min(4, Math.max(0.25, Math.round(r * 100) / 100));
    v.playbackRate = r; toast('Speed ' + r + 'x');
  });
})();

(function(){
  if (window.top !== window || window.__arInfo) return;
  window.__arInfo = true;
  var ov = null;
  function off(){ if (ov) { ov.remove(); ov = null; document.removeEventListener('keydown', esc, true); } }
  function esc(e){ if (e.key === 'Escape') { e.preventDefault(); off(); } }
  function kb(n){ return n > 1048576 ? (n / 1048576).toFixed(1) + ' MB' : Math.round(n / 1024) + ' KB'; }
  function on(){
    var nav = performance.getEntriesByType('navigation')[0], res = performance.getEntriesByType('resource');
    var bytes = res.reduce(function(a, r){ return a + (r.transferSize || 0); }, 0) + (nav ? nav.transferSize || 0 : 0);
    var hosts = {}; res.forEach(function(r){ try { hosts[new URL(r.name).hostname] = 1; } catch (x) {} });
    var txt = (document.body && document.body.innerText || '').trim(), words = txt ? txt.split(/\s+/).length : 0;
    var rows = [
      ['Address', location.hostname + (location.protocol === 'https:' ? '  (secure)' : '  (NOT secure)')],
      ['Loaded in', nav ? Math.round(nav.loadEventEnd > 0 ? nav.loadEventEnd : nav.domContentLoadedEventEnd) + ' ms' : 'unknown'],
      ['Downloaded', kb(bytes) + ' in ' + (res.length + 1) + ' requests'],
      ['Other sites contacted', String(Object.keys(hosts).filter(function(h){ return h !== location.hostname; }).length)],
      ['Words', String(words)], ['Links', String(document.links.length)], ['Images', String(document.images.length)],
      ['Scripts', String(document.scripts.length)], ['Cookies set (visible)', String(document.cookie ? document.cookie.split(';').length : 0)]
    ];
    ov = document.createElement('div');
    ov.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:rgba(0,0,0,.5);display:flex;align-items:center;justify-content:center;font:14px system-ui,sans-serif';
    var card = document.createElement('div');
    card.style.cssText = 'background:#14141c;color:#e6e6ee;border-radius:16px;padding:20px 24px;min-width:340px;box-shadow:0 20px 60px rgba(0,0,0,.6)';
    var h = document.createElement('div'); h.textContent = 'Page info'; h.style.cssText = 'font-weight:700;font-size:16px;margin-bottom:12px'; card.appendChild(h);
    rows.forEach(function(r){
      var d = document.createElement('div'); d.style.cssText = 'display:flex;justify-content:space-between;gap:24px;padding:5px 0;border-top:1px solid #262634';
      var a = document.createElement('span'); a.textContent = r[0]; a.style.color = '#8b8ba0';
      var b = document.createElement('span'); b.textContent = r[1]; b.style.fontWeight = '600';
      d.appendChild(a); d.appendChild(b); card.appendChild(d);
    });
    ov.appendChild(card); ov.addEventListener('click', function(e){ if (e.target === ov) off(); });
    document.documentElement.appendChild(ov); document.addEventListener('keydown', esc, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'y' || e.key === 'Y')) { e.preventDefault(); ov ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arPlace) return;
  window.__arPlace = true;
  var K = 'arther.place.v1', id = location.hostname + location.pathname + location.search;
  function load(){ try { return JSON.parse(localStorage.getItem(K) || '{}'); } catch (x) { return {}; } }
  function save(){
    var m = load(), y = Math.round(window.scrollY), max = document.documentElement.scrollHeight - innerHeight;
    if (y > 400 && max > 0 && y < max - 50) { m[id] = [y, Date.now()]; } else { delete m[id]; }
    var ks = Object.keys(m); if (ks.length > 150) { ks.sort(function(a, b){ return m[a][1] - m[b][1]; }); ks.slice(0, ks.length - 150).forEach(function(k){ delete m[k]; }); }
    try { localStorage.setItem(K, JSON.stringify(m)); } catch (x) {}
  }
  window.addEventListener('pagehide', save);
  function restore(){
    if (location.hash || window.scrollY > 50) return;
    var r = load()[id]; if (!r) return;
    window.scrollTo(0, r[0]);
    var p = document.createElement('div');
    p.textContent = 'Back where you left off';
    p.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none';
    document.documentElement.appendChild(p); setTimeout(function(){ p.remove(); }, 2500);
  }
  if (document.readyState === 'complete') setTimeout(restore, 300); else window.addEventListener('load', function(){ setTimeout(restore, 300); });
})();

(function(){
  if (window.top !== window || window.__arHelp) return;
  window.__arHelp = true;
  var ov = null, L = [
    ['Ctrl+K', 'Quick bar: search, commands, calculator'], ['Alt+H', 'Highlight selected text'], ['Alt+L', 'Reading line'],
    ['Alt+O', 'Page outline'], ['Alt+R', 'Reader mode'], ['Alt+K', 'Keyboard link hints'], ['Alt+A', 'List all links'],
    ['Alt+I', 'Image gallery'], ['Alt+J', 'Auto-scroll'], ['Alt+G', 'Calm mode (stop animations)'], ['Alt+W', 'Narrow reading column'],
    ['Alt+Z', 'Text size for this site'], ['Alt+N', 'Warm tint for night'], ['Alt+V', 'Read aloud'], ['Alt+X', 'Hide anything on this site'],
    ['Alt+T', 'Copy a table'], ['Alt+P', 'Floating video'], ['Alt+] / [', 'Video speed up / down'], ['Alt+Y', 'Page info'], ['Alt+E', 'Save page text as a file'], ['Alt+C', 'Emails and phone numbers on page'], ['Alt+U', 'Vim keys: j k d u gg G'], ['Alt+B', 'Bionic reading'], ['Alt+M', 'Pixel ruler'], ['Alt+Q', 'Colour picker (any pixel)'], ['Alt+S', 'Copy link to selected text'], ['Alt+1', 'Focus mode (hide menus, sidebars)'], ['Alt+2', 'Easy reading: spacing and clear font'], ['Alt+3', 'Copy page as a Markdown link'], ['Alt+4', 'Scroll progress bar (per site)'], ['Alt+5', 'Word count and reading time (selection or page)'], ['Alt+6', 'Mark links that leave this site'], ['Alt+7', 'Open links in the same tab (per site)'], ['Alt+8 / Alt+Shift+8', 'Jump to next / previous heading'], ['Alt+/', 'This list']
  ];
  function off(){ if (ov) { ov.remove(); ov = null; document.removeEventListener('keydown', esc, true); } }
  function esc(e){
    if (e.key === 'Escape') { e.preventDefault(); off(); return; }
    var c = window.__arHelpC, m = { ArrowDown: 40, ArrowUp: -40, PageDown: 'p', PageUp: '-p', ' ': 'p', Home: 'h', End: 'e' }[e.key];
    if (!c || m === undefined) return;
    e.preventDefault(); e.stopPropagation();
    c.scrollTop = m === 'p' ? c.scrollTop + c.clientHeight * .85 : m === '-p' ? c.scrollTop - c.clientHeight * .85 : m === 'h' ? 0 : m === 'e' ? c.scrollHeight : c.scrollTop + m;
  }
  function on(){
    ov = document.createElement('div');
    ov.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:rgba(0,0,0,.55);display:flex;align-items:center;justify-content:center;font:13px system-ui,sans-serif';
    var c = document.createElement('div');
    c.style.cssText = 'background:#14141c;color:#e6e6ee;border-radius:16px;padding:18px 22px;box-shadow:0 20px 60px rgba(0,0,0,.6);max-width:620px;max-height:calc(100vh - 40px);overflow-y:auto;overscroll-behavior:contain;box-sizing:border-box';c.tabIndex = -1;window.__arHelpC = c;
    var h = document.createElement('div'); h.textContent = 'Keyboard shortcuts'; h.style.cssText = 'font-weight:700;font-size:16px;margin-bottom:10px'; c.appendChild(h);
    var g = document.createElement('div'); g.style.cssText = 'display:grid;grid-template-columns:1fr 1fr;gap:4px 28px';
    L.forEach(function(r){
      var d = document.createElement('div'); d.style.cssText = 'display:flex;gap:10px;align-items:center;padding:3px 0';
      var k = document.createElement('span'); k.textContent = r[0]; k.style.cssText = 'background:#262634;border-radius:6px;padding:2px 7px;font-weight:700;min-width:62px;text-align:center';
      var t = document.createElement('span'); t.textContent = r[1]; t.style.color = '#b8b8c8';
      d.appendChild(k); d.appendChild(t); g.appendChild(d);
    });
    c.appendChild(g); ov.appendChild(c); ov.addEventListener('click', function(e){ if (e.target === ov) off(); });
    document.documentElement.appendChild(ov); document.addEventListener('keydown', esc, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '/') { e.preventDefault(); ov ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arSaveTxt) return;
  window.__arSaveTxt = true;
  var pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2500);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'e' || e.key === 'E'))) return;
    e.preventDefault();
    var s = window.getSelection(), body = s && !s.isCollapsed ? s.toString() : ((document.querySelector('article,main,[role=main]') || document.body).innerText || '');
    body = body.replace(/\n{3,}/g, '\n\n').trim();
    if (!body) { toast('Nothing to save on this page'); return; }
    var text = (document.title || location.hostname) + '\n' + location.href + '\n\n' + body + '\n';
    var name = (document.title || location.hostname).replace(/[\\/:*?"<>|]+/g, ' ').trim().slice(0, 60) || 'page';
    var a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'text/plain;charset=utf-8' }));
    a.download = name + '.txt'; a.style.display = 'none'; document.documentElement.appendChild(a); a.click();
    setTimeout(function(){ URL.revokeObjectURL(a.href); a.remove(); }, 4000);
    toast('Saved as text: ' + name + '.txt (' + Math.round(text.length / 1024 * 10) / 10 + ' KB)');
  });
})();

(function(){
  if (window.top !== window || window.__arCont) return;
  window.__arCont = true;
  var ov = null;
  function off(){ if (ov) { ov.remove(); ov = null; document.removeEventListener('keydown', esc, true); } }
  function esc(e){ if (e.key === 'Escape') { e.preventDefault(); off(); } }
  function uniq(a){ var s = {}; return a.filter(function(x){ x = x.trim(); if (s[x]) return false; s[x] = 1; return true; }); }
  function on(){
    var t = (document.body.innerText || '') + ' ' + [].map.call(document.querySelectorAll('a[href^="mailto:"],a[href^="tel:"]'), function(a){ return a.getAttribute('href').replace(/^(mailto|tel):/, '').split('?')[0]; }).join(' ');
    var mails = uniq(t.match(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g) || []).slice(0, 40);
    var phones = uniq((t.match(/\+?\d[\d\s().-]{7,17}\d/g) || []).filter(function(p){ var d = p.replace(/\D/g, ''); return d.length >= 8 && d.length <= 15 && !/^(19|20)\d\d[-.\s]/.test(p); })).slice(0, 40);
    ov = document.createElement('div');
    ov.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:rgba(0,0,0,.5);display:flex;align-items:center;justify-content:center;font:14px system-ui,sans-serif';
    var c = document.createElement('div');
    c.style.cssText = 'background:#14141c;color:#e6e6ee;border-radius:16px;padding:18px 22px;min-width:340px;max-width:520px;max-height:80vh;overflow:auto;box-shadow:0 20px 60px rgba(0,0,0,.6)';
    var h = document.createElement('div'); h.textContent = 'Contacts on this page (click to copy)'; h.style.cssText = 'font-weight:700;font-size:16px;margin-bottom:10px'; c.appendChild(h);
    function sec(name, arr){
      var s = document.createElement('div'); s.textContent = name + ' (' + arr.length + ')'; s.style.cssText = 'color:#8b8ba0;margin:10px 0 4px;font-size:12px'; c.appendChild(s);
      if (!arr.length) { var n = document.createElement('div'); n.textContent = 'None found'; n.style.color = '#666'; c.appendChild(n); }
      arr.forEach(function(v){
        var r = document.createElement('div'); r.textContent = v; r.style.cssText = 'padding:6px 10px;border-radius:8px;background:#1d1d28;margin-bottom:3px;cursor:pointer;font-weight:600';
        r.addEventListener('click', function(){
          var done = function(){ r.textContent = 'Copied'; setTimeout(function(){ r.textContent = v; }, 900); };
          if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(v).then(done, function(){ r.textContent = 'Copy blocked'; });
        });
        c.appendChild(r);
      });
    }
    sec('Email addresses', mails); sec('Phone numbers', phones);
    ov.appendChild(c); ov.addEventListener('click', function(e){ if (e.target === ov) off(); });
    document.documentElement.appendChild(ov); document.addEventListener('keydown', esc, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'c' || e.key === 'C')) { e.preventDefault(); ov ? off() : on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arVim) return;
  window.__arVim = true;
  var on = false, pill = null, lastG = 0;
  function toast(t, keep){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;right:14px;bottom:14px;z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); if (!keep) pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1800);
  }
  function typing(e){ var t = e.target; return t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)); }
  function key(e){
    if (e.ctrlKey || e.altKey || e.metaKey || typing(e)) return;
    var k = e.key, h = innerHeight * 0.5, done = true;
    if (k === 'j') scrollBy(0, 80); else if (k === 'k') scrollBy(0, -80);
    else if (k === 'd') scrollBy(0, h); else if (k === 'u') scrollBy(0, -h);
    else if (k === 'G') scrollTo(0, document.documentElement.scrollHeight);
    else if (k === 'g') { if (Date.now() - lastG < 500) { scrollTo(0, 0); lastG = 0; } else lastG = Date.now(); }
    else if (k === 'H') history.back(); else if (k === 'L') history.forward();
    else done = false;
    if (done) e.preventDefault();
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'u' || e.key === 'U')) {
      e.preventDefault(); on = !on;
      if (on) { document.addEventListener('keydown', key, true); toast('Vim keys on: j k d u gg G H L (Alt+U to turn off)'); }
      else { document.removeEventListener('keydown', key, true); toast('Vim keys off'); }
    }
  });
})();

(function(){
  if (window.top !== window || window.__arBio) return;
  window.__arBio = true;
  var done = [], pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1800);
  }
  function apply(){
    var root = document.querySelector('article,main,[role=main]') || document.body, count = 0;
    var w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, { acceptNode: function(n){
      var p = n.parentNode; if (!p || /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|INPUT|CODE|PRE|SVG)$/i.test(p.nodeName) || p.isContentEditable) return NodeFilter.FILTER_REJECT;
      return n.nodeValue.trim().length > 3 ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    } });
    var nodes = []; while (w.nextNode() && nodes.length < 4000) nodes.push(w.currentNode);
    nodes.forEach(function(n){
      if (count > 30000) return;
      var parts = n.nodeValue.split(/(\s+)/), f = document.createDocumentFragment(), any = false;
      parts.forEach(function(s){
        if (!s || /^\s+$/.test(s) || s.length < 2) { f.appendChild(document.createTextNode(s)); return; }
        var m = s.match(/^([^\p{L}\p{N}]*)([\p{L}\p{N}]+)(.*)$/u);
        if (!m) { f.appendChild(document.createTextNode(s)); return; }
        var k = Math.ceil(m[2].length / 2), b = document.createElement('b');
        b.setAttribute('data-ar-bio', '1'); b.style.fontWeight = '800'; b.textContent = m[2].slice(0, k);
        f.appendChild(document.createTextNode(m[1])); f.appendChild(b); f.appendChild(document.createTextNode(m[2].slice(k) + m[3]));
        any = true; count++;
      });
      if (any) { var holder = document.createElement('span'); holder.setAttribute('data-ar-bio-wrap', '1'); holder.appendChild(f); n.parentNode.replaceChild(holder, n); done.push([holder, n]); }
    });
    toast('Bionic reading on (Alt+B to undo)');
  }
  function undo(){ done.forEach(function(p){ if (p[0].parentNode) p[0].parentNode.replaceChild(p[1], p[0]); }); done = []; toast('Bionic reading off'); }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'b' || e.key === 'B')) { e.preventDefault(); done.length ? undo() : apply(); }
  });
})();

(function(){
  if (window.top !== window || window.__arMeasure) return;
  window.__arMeasure = true;
  var layer = null, box = null, lab = null, x0 = 0, y0 = 0, drag = false;
  function end(){
    if (layer) { layer.remove(); layer = null; box = null; lab = null; }
    drag = false;
    document.removeEventListener('keydown', esc, true);
  }
  function esc(e){ if (e.key === 'Escape') { e.preventDefault(); end(); } }
  function begin(){
    layer = document.createElement('div');
    layer.style.cssText = 'position:fixed;inset:0;z-index:2147483646;cursor:crosshair;background:rgba(0,0,0,.08)';
    var hint = document.createElement('div'); hint.textContent = 'Drag to measure in pixels. Esc to finish.';
    hint.style.cssText = 'position:absolute;left:50%;top:14px;transform:translateX(-50%);background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none';
    layer.appendChild(hint);
    box = document.createElement('div'); box.style.cssText = 'position:absolute;border:2px solid #ff4d6d;background:rgba(255,77,109,.15);display:none;pointer-events:none';
    lab = document.createElement('div'); lab.style.cssText = 'position:absolute;background:#ff4d6d;color:#fff;font:700 12px system-ui,sans-serif;padding:2px 6px;border-radius:4px;display:none;pointer-events:none';
    layer.appendChild(box); layer.appendChild(lab);
    layer.addEventListener('mousedown', function(e){ drag = true; x0 = e.clientX; y0 = e.clientY; box.style.display = lab.style.display = 'block'; e.preventDefault(); });
    layer.addEventListener('mousemove', function(e){
      if (!drag) return;
      var l = Math.min(x0, e.clientX), t = Math.min(y0, e.clientY), w = Math.abs(e.clientX - x0), h = Math.abs(e.clientY - y0);
      box.style.left = l + 'px'; box.style.top = t + 'px'; box.style.width = w + 'px'; box.style.height = h + 'px';
      lab.textContent = w + ' x ' + h + ' px'; lab.style.left = l + 'px'; lab.style.top = Math.max(0, t - 22) + 'px';
    });
    layer.addEventListener('mouseup', function(){ drag = false; });
    document.documentElement.appendChild(layer); document.addEventListener('keydown', esc, true);
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'm' || e.key === 'M')) { e.preventDefault(); layer ? end() : begin(); }
  });
})();

(function(){
  if (window.top !== window || window.__arEye) return;
  window.__arEye = true;
  var pill = null;
  function toast(t, hex){
    if (pill) pill.remove();
    pill = document.createElement('div');
    pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.94);color:#fff;font:700 14px system-ui,sans-serif;padding:8px 16px;border-radius:999px;pointer-events:none;display:flex;gap:10px;align-items:center';
    if (hex) { var sw = document.createElement('span'); sw.style.cssText = 'width:18px;height:18px;border-radius:50%;border:2px solid #fff;background:' + hex; pill.appendChild(sw); }
    var tx = document.createElement('span'); tx.textContent = t; pill.appendChild(tx);
    document.documentElement.appendChild(pill);
    var p = pill; setTimeout(function(){ p.remove(); }, 3000);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'q' || e.key === 'Q'))) return;
    e.preventDefault();
    if (!window.EyeDropper) { toast('Colour picker is not available here'); return; }
    new EyeDropper().open().then(function(r){
      var hex = r.sRGBHex; toast(hex + ' copied', hex);
      try { navigator.clipboard.writeText(hex); } catch (x) {}
    }, function(){});
  });
})();

(function(){
  if (window.top !== window || window.__arFrag) return;
  window.__arFrag = true;
  var pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2500);
  }
  function enc(s){ return encodeURIComponent(s).replace(/-/g, '%2D'); }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 's' || e.key === 'S'))) return;
    var sel = window.getSelection(), t = sel ? sel.toString().replace(/\s+/g, ' ').trim() : '';
    if (!t) return;
    e.preventDefault();
    var base = location.href.split('#')[0], w = t.split(' '), frag;
    if (t.length <= 120) frag = enc(t); else frag = enc(w.slice(0, 4).join(' ')) + ',' + enc(w.slice(-4).join(' '));
    var url = base + '#:~:text=' + frag;
    function ok(){ toast('Link to this text copied'); }
    if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(url).then(ok, function(){ toast('Copy blocked on this page'); });
    else toast('Copy is not available here');
  });
})();

(function(){
  if (window.top !== window || window.__arFocus) return;
  window.__arFocus = true;
  var st = null, pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1800);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '1')) return;
    e.preventDefault();
    if (st) { st.remove(); st = null; toast('Focus mode off'); return; }
    st = document.createElement('style');
    st.textContent = 'aside,nav,footer,header:not(article header),[role=banner],[role=navigation],[role=complementary],[role=contentinfo],[class*="sidebar" i],[id*="sidebar" i],[class*="cookie" i],[class*="newsletter" i],[class*="popup" i],[class*="advert" i],[class*="promo" i],[aria-label*="advert" i]{display:none!important}';
    (document.head || document.documentElement).appendChild(st);
    toast('Focus mode on: menus, sidebars and footers hidden (Alt+1)');
  });
})();

(function(){
  if (window.top !== window || window.__arEase) return;
  window.__arEase = true;
  var K = 'arther.ease.' + location.hostname, st = null, pill = null;
  function toast(t){
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none'; document.documentElement.appendChild(pill); }
    pill.textContent = t; clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 1800);
  }
  function set(v){
    if (v && !st) {
      st = document.createElement('style');
      st.textContent = 'body,body :not(code):not(pre):not(i):not([class*="icon" i]):not([class*="fa-" i]){font-family:Verdana,Tahoma,"Segoe UI",sans-serif!important;letter-spacing:.05em!important;word-spacing:.14em!important;line-height:1.8!important;text-align:start!important}a{text-decoration:underline!important}';
      (document.head || document.documentElement).appendChild(st);
    } else if (!v && st) { st.remove(); st = null; }
    try { v ? localStorage.setItem(K, '1') : localStorage.removeItem(K); } catch (x) {}
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '2') { e.preventDefault(); set(!st); toast(st ? 'Easy reading on for this site (Alt+2)' : 'Easy reading off'); }
  });
  try { if (localStorage.getItem(K)) set(true); } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arMd) return;
  window.__arMd = true;
  function toast(t){
    var p = document.createElement('div'); p.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.92);color:#fff;font:600 13px system-ui,sans-serif;padding:7px 14px;border-radius:999px;pointer-events:none';
    p.textContent = t; document.documentElement.appendChild(p); setTimeout(function(){ p.remove(); }, 1800);
  }
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '3')) return;
    e.preventDefault();
    var t = (document.title || location.hostname).replace(/[\[\]]/g, ''), md = '[' + t + '](' + location.href + ')';
    function ok(){ toast('Copied: ' + md.slice(0, 60)); }
    try { navigator.clipboard.writeText(md).then(ok, function(){ toast('Could not copy'); }); } catch (x) { toast('Could not copy'); }
  });
})();

(function(){
  if (window.top !== window || window.__arBar) return;
  window.__arBar = true;
  var K = 'arther.bar.' + location.hostname, bar = null;
  function upd(){
    if (!bar) return;
    var h = document.documentElement.scrollHeight - window.innerHeight;
    bar.style.width = (h > 0 ? Math.min(100, Math.max(0, window.scrollY / h * 100)) : 0) + '%';
  }
  function set(v){
    if (v && !bar) {
      bar = document.createElement('div'); bar.id = 'ar-progress';
      bar.style.cssText = 'position:fixed;left:0;top:0;height:3px;width:0;z-index:2147483647;background:linear-gradient(90deg,#8b5cf6,#22d3ee);pointer-events:none';
      document.documentElement.appendChild(bar);
      window.addEventListener('scroll', upd, { passive: true }); upd();
    } else if (!v && bar) { bar.remove(); bar = null; window.removeEventListener('scroll', upd); }
    try { v ? localStorage.setItem(K, '1') : localStorage.removeItem(K); } catch (x) {}
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '4') { e.preventDefault(); set(!bar); }
  });
  try { if (localStorage.getItem(K)) set(true); } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arWc) return;
  window.__arWc = true;
  var pill = null;
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '5')) return;
    e.preventDefault();
    var sel = String(window.getSelection ? window.getSelection() : '').trim(), what = sel ? 'Selection' : 'Page';
    var text = sel || (document.body ? document.body.innerText : '');
    var words = (text.match(/\S+/g) || []).length, mins = Math.max(1, Math.round(words / 200));
    if (!pill) { pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.94);color:#fff;font:600 13px system-ui,sans-serif;padding:8px 16px;border-radius:999px;pointer-events:none;white-space:nowrap'; document.documentElement.appendChild(pill); }
    pill.textContent = what + ': ' + words.toLocaleString() + ' words, ' + text.length.toLocaleString() + ' characters, about ' + (words ? mins : 0) + ' min to read';
    clearTimeout(pill._t); pill._t = setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 3500);
  });
})();

(function(){
  if (window.top !== window || window.__arExt) return;
  window.__arExt = true;
  var st = null, pill = null;
  function toast(t){
    if (pill) pill.remove();
    pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.94);color:#fff;font:600 13px system-ui,sans-serif;padding:8px 16px;border-radius:999px;pointer-events:none';
    pill.textContent = t; document.documentElement.appendChild(pill); setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2200);
  }
  function off(){
    document.querySelectorAll('a[data-ar-ext]').forEach(function(a){ a.removeAttribute('data-ar-ext'); });
    if (st) { st.remove(); st = null; }
  }
  function on(){
    var n = 0;
    [].forEach.call(document.links, function(a){
      try { var u = new URL(a.href, location.href); if (/^https?:$/.test(u.protocol) && u.hostname !== location.hostname) { a.setAttribute('data-ar-ext', '1'); n++; } } catch (x) {}
    });
    st = document.createElement('style');
    st.textContent = 'a[data-ar-ext]::after{content:"\\2197";font-size:.75em;margin-left:2px;color:#f59e0b;font-weight:700}';
    (document.head || document.documentElement).appendChild(st);
    toast(n + ' links leave this site (Alt+6 again to clear)');
  }
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '6') { e.preventDefault(); if (st) { off(); toast('Link marks cleared'); } else on(); }
  });
})();

(function(){
  if (window.top !== window || window.__arSame) return;
  window.__arSame = true;
  var K = 'arther.same.' + location.hostname, on = false, pill = null;
  function toast(t){
    if (pill) pill.remove();
    pill = document.createElement('div'); pill.style.cssText = 'position:fixed;left:50%;bottom:18px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,20,28,.94);color:#fff;font:600 13px system-ui,sans-serif;padding:8px 16px;border-radius:999px;pointer-events:none';
    pill.textContent = t; document.documentElement.appendChild(pill); setTimeout(function(){ if (pill) { pill.remove(); pill = null; } }, 2200);
  }
  function click(e){
    if (!on || e.defaultPrevented) return;
    var a = e.target && e.target.closest ? e.target.closest('a[target]') : null;
    if (a && a.target && a.target !== '_self' && /^https?:/i.test(a.href)) a.target = '_self';
  }
  function set(v){
    on = v;
    try { v ? localStorage.setItem(K, '1') : localStorage.removeItem(K); } catch (x) {}
  }
  document.addEventListener('click', click, true);
  document.addEventListener('keydown', function(e){
    if (e.altKey && !e.ctrlKey && !e.shiftKey && e.key === '7') { e.preventDefault(); set(!on); toast(on ? 'Links open in this tab on this site (Alt+7)' : 'Links open as the site wants'); }
  });
  try { on = !!localStorage.getItem(K); } catch (x) {}
})();

(function(){
  if (window.top !== window || window.__arHead) return;
  window.__arHead = true;
  document.addEventListener('keydown', function(e){
    if (!(e.altKey && !e.ctrlKey && e.code === 'Digit8')) return;
    e.preventDefault();
    var hs = [].filter.call(document.querySelectorAll('h1,h2,h3,h4'), function(h){ return h.offsetParent !== null && h.textContent.trim(); });
    var tops = hs.map(function(h){ return h.getBoundingClientRect().top + window.scrollY; });
    var y = window.scrollY, t = null, i;
    if (e.shiftKey) { for (i = tops.length - 1; i >= 0; i--) if (tops[i] < y + 4) { t = tops[i]; break; } }
    else { for (i = 0; i < tops.length; i++) if (tops[i] > y + 20) { t = tops[i]; break; } }
    if (t !== null) window.scrollTo({ top: Math.max(0, t - 12) });
  });
})();

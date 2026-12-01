
(function () {
  var cfg = window.__artherShieldsConfig || {};
  if (cfg.adblockMode === 'off' || window.__arther_ub) return;
  window.__arther_ub = true;
  var H = ',' + UB.H + ',';
  var host = String(location.hostname || '').toLowerCase();
  function site(h) {
    var p = h.split('.');
    if (p.length <= 2) return h;
    var two = p[p.length - 2];
    var n = (two.length <= 3 && /^(co|com|org|net|gov|edu|ac)$/.test(two) && p[p.length - 1].length === 2) ? 3 : 2;
    return p.slice(-n).join('.');
  }
  var pageSite = site(host);
  function listed(h) {
    var p = h.split('.');
    for (var i = 0; i < p.length - 1; i++) {
      if (H.indexOf(',' + p.slice(i).join('.') + ',') >= 0) return true;
    }
    return false;
  }
  function blocked(u) {
    if (!u) return false;
    var s = String(u);
    var m = /^(?:https?:)?\/\/([^\/:?#]+)/i.exec(s);
    if (!m) return false;
    var h = m[1].toLowerCase();
    if (site(h) === pageSite) return false;
    return listed(h);
  }
  try {
    var rf = window.fetch;
    if (rf) window.fetch = function (r) {
      var u = typeof r === 'string' ? r : (r && r.url);
      if (blocked(u)) return Promise.resolve(new Response('', { status: 200 }));
      return rf.apply(this, arguments);
    };
    var ro = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function (m, u) {
      if (blocked(u)) { arguments[1] = 'about:blank'; }
      return ro.apply(this, arguments);
    };
    if (navigator.sendBeacon) {
      var rb = navigator.sendBeacon.bind(navigator);
      navigator.sendBeacon = function (u) { return blocked(u) ? true : rb.apply(null, arguments); };
    }
    [['HTMLScriptElement', 'src'], ['HTMLIFrameElement', 'src'], ['HTMLImageElement', 'src'], ['HTMLLinkElement', 'href']].forEach(function (a) {
      var P = window[a[0]] && window[a[0]].prototype;
      var d = P && Object.getOwnPropertyDescriptor(P, a[1]);
      if (!d || !d.set) return;
      Object.defineProperty(P, a[1], { get: d.get, configurable: true, set: function (v) { if (blocked(v)) return; d.set.call(this, v); } });
    });
    var sa = Element.prototype.setAttribute;
    Element.prototype.setAttribute = function (n, v) {
      if ((n === 'src' || n === 'href') && /^(SCRIPT|IFRAME|IMG|LINK)$/.test(this.tagName) && blocked(v)) return;
      return sa.apply(this, arguments);
    };
    new MutationObserver(function (ms) {
      for (var i = 0; i < ms.length; i++) {
        var ns = ms[i].addedNodes;
        for (var j = 0; j < ns.length; j++) {
          var n = ns[j];
          if (n.nodeType === 1 && /^(SCRIPT|IFRAME|IMG)$/.test(n.tagName) && blocked(n.src)) { try { n.removeAttribute('src'); n.remove(); } catch (e) {} }
        }
      }
    }).observe(document, { childList: true, subtree: true });
  } catch (e) {}
  if (window.top !== window) return;
  function css(list) {
    var st = document.createElement('style');
    st.setAttribute('data-arther-ub', '1');
    var t = '';
    for (var i = 0; i < list.length; i += 400) t += list.slice(i, i + 400).join(',') + '{display:none!important}\n';
    st.textContent = t;
    (document.head || document.documentElement).appendChild(st);
  }
  function apply() {
    var g = UB.G ? UB.G.split('\n') : [];
    var sel = [];
    var p = host.split('.');
    for (var i = 0; i < p.length - 1; i++) {
      var k = '\n' + p.slice(i).join('.') + '\t';
      var at = UB.S.indexOf(k);
      if (at < 0 && UB.S.indexOf(k.slice(1)) === 0) at = -2;
      if (at >= 0 || at === -2) {
        var s = at === -2 ? 0 : at + 1;
        var e = UB.S.indexOf('\n', s);
        var line = UB.S.slice(s, e < 0 ? undefined : e);
        sel = sel.concat(line.slice(line.indexOf('\t') + 1).split('\x1f'));
      }
    }
    css(g.concat(sel));
    UB = null;
  }
  if (document.documentElement) apply();
  else document.addEventListener('DOMContentLoaded', apply);
})();

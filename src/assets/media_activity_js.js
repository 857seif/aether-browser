(function(){
  if (window.__artherMediaWatch) return;
  window.__artherMediaWatch = true;
  var last = null;
  function report(){
    var playing = false;
    try {
      playing = Array.from(document.querySelectorAll('audio,video')).some(function(m){
        return !m.paused && !m.ended && m.readyState >= 2 && !m.muted && m.volume > 0;
      });
    } catch (_) {}
    if (playing !== last) {
      last = playing;
      try { if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify({action:'media-playing',playing:playing})); } catch (_) {}
    }
  }
  ['play','playing','pause','ended','emptied','volumechange','loadeddata'].forEach(function(name){
    document.addEventListener(name, report, true);
  });
  window.addEventListener('pagehide', function(){
    try { if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify({action:'media-playing',playing:false})); } catch (_) {}
  });
  report();
})();
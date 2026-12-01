
(function(){
  if (window.__artherPanelDismiss) return;
  window.__artherPanelDismiss = true;
  document.addEventListener('mousedown', function(){
    if (!window.__artherPanelOpen) return;
    window.__artherPanelOpen = false;
    try {
      if (window.ipc && window.ipc.postMessage) {
        window.ipc.postMessage(JSON.stringify({action:'dismiss-panels'}));
      }
    } catch(e) {}
  }, true);
})();

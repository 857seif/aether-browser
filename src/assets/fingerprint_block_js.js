
(function(){
  try {
    Object.defineProperty(navigator, 'hardwareConcurrency', { get: function(){ return 8; }, configurable: true });
    Object.defineProperty(navigator, 'deviceMemory', { get: function(){ return 8; }, configurable: true });
  } catch(e) {}
  try {
    var proto = window.WebGLRenderingContext && WebGLRenderingContext.prototype;
    if (proto) {
      var original = proto.getParameter;
      proto.getParameter = function(p){
        if (p === 37445) return 'Intel Inc.';
        if (p === 37446) return 'Intel Iris OpenGL Engine';
        return original.apply(this, arguments);
      };
    }
  } catch(e) {}
})();

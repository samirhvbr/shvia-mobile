// What the shell adds to a ShvIA page about leaving the app and coming back. `ios` tells the two systems apart where they
// differ. Exercised by scripts/prova-pagina.mjs.
function daCasca(ios) {
  if (window.__shviaCasca) return;
  var raiz = document.documentElement;

  // The cover, for the picture the system takes of the app when it leaves the screen. Only the attribute changes then, so it
  // is quick. Transparent, not removed: scroll positions, the text being typed and the focus stay. An open `dialog` or
  // `popover` is drawn above the page, outside its parents, and has to be named.
  var estilo = document.createElement('style');
  estilo.textContent = 'html[data-shvia-fora]{background:#0B0F17!important}'
    + 'html[data-shvia-fora]>*,html[data-shvia-fora] dialog,html[data-shvia-fora] dialog::backdrop,html[data-shvia-fora] [popover]{opacity:0!important;transition:none!important}'
    + 'html[data-shvia-fora]::before{content:"ShvIA";position:fixed;inset:0;display:flex;align-items:center;justify-content:center;'
    + 'z-index:2147483647;color:#ECF1F8;font:600 28px system-ui,sans-serif}';
  (document.head || raiz).appendChild(estilo);

  var trancando = false;
  var navigating = false;
  var signedOut = false;
  var owner = document.body && document.body.dataset.chatOwner;
  var offered = new Map();
  window.__shviaCasca = {
    cobrir: function () { raiz.setAttribute('data-shvia-fora', ''); },
    // On the way to the lock the cover stays: without it the page would show for a moment before the lock.
    descobrir: function () { if (!trancando) raiz.removeAttribute('data-shvia-fora'); },
    // The server still authorizes every read and decision.
    abrir: function (rota, id) {
      if (signedOut) return 'discarded';
      if (trancando || navigating || document.hidden || raiz.hasAttribute('data-shvia-fora')) return false;
      if (!/^\/aprovacao\/[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(rota)) return 'discarded';
      // Laravel remembers one intended URL. Leave the entire batch in Rust
      // until sign-in finishes, even when this page is loaded repeatedly.
      if (/^\/(login|register|forgot-password|reset-password|verify-email|confirm-password)(\/|$)/.test(location.pathname)) return false;
      if (owner) {
        if (!document.body || document.body.dataset.chatOwner !== owner) return 'discarded';
        try {
          var opted = localStorage.getItem('shvia.nativePush.owner');
          if (opted && opted !== owner && opted !== 'remove:' + owner) return 'discarded';
        } catch (_) { /* Older pages can still rely on the server's account check. */ }
      }
      if (typeof window.shviaOpenApproval === 'function') {
        if (typeof window.shviaApprovalState !== 'function') return window.shviaOpenApproval(rota) === true;
        // Keep the native copy through a failed read or login redirect. In
        // this document, poll the receipt without reopening the dialog.
        if (!offered.has(rota) || offered.get(rota) !== id) {
          if (window.shviaOpenApproval(rota) !== true) return false;
          offered.delete(rota);
          if (offered.size >= 8) offered.delete(offered.keys().next().value);
          offered.set(rota, id);
        }
        var state = window.shviaApprovalState(rota);
        if (state === 'opened') return true;
        if (state === 'discarded' || state === 'expired' || state === 'denied') return 'discarded';
        return false;
      }
      if (location.pathname === rota) return true;
      // A legacy page still uses the same window. Only the destination page
      // can acknowledge this tap, even if the server first redirects to login.
      if (location.pathname.startsWith('/aprovacao/') || navigator.onLine === false) return false;
      location.assign(rota);
      navigating = true;
      return false;
    },
    trancar: function (alvo) {
      trancando = true;
      location.replace(alvo);
    }
  };

  if (ios) {
    // A back/forward cache restoration keeps this script and its flags alive.
    window.addEventListener('pageshow', function (e) { if (e.persisted) navigating = false; });
    window.addEventListener('online', function () { navigating = false; });
    window.addEventListener('shvia:sign-out', function () { signedOut = true; });
    // On the iPhone the webview opens no window, and a link that asks for one did nothing: «Aprovações», in the chat. It opens
    // here. Links to other sites never get this far: the shell already sends them to the system browser.
    document.addEventListener('click', function (e) {
      if (e.defaultPrevented || e.button) return;
      var a = e.target && e.target.closest && e.target.closest('a[target="_blank"]');
      if (!a || a.hasAttribute('download')) return;
      var url;
      try { url = new URL(a.href, location.href); } catch (_) { return; }
      if (url.origin !== location.origin) return;
      e.preventDefault();
      location.assign(url.href);
    });
  }
}

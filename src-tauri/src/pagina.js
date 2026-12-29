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

  // Another screen of the system is about to open over the app and hand something back (Android's file picker and «save as»
  // are other activities). Coming back from it is a resume too, and locking there would throw away what it brought.
  function outraTela() { window.__shviaSeletorEm = Date.now(); }
  var trancando = false;
  window.__shviaCasca = {
    cobrir: function () { raiz.setAttribute('data-shvia-fora', ''); },
    // On the way to the lock the cover stays: without it the page would show for a moment before the lock.
    descobrir: function () { if (!trancando) raiz.removeAttribute('data-shvia-fora'); },
    outraTela: ios ? function () {} : outraTela,
    // A tapped notice. On the way to the lock it does not go: the last navigation wins, and it would open past the lock. The
    // shell asks again when the page is back (`rota_ao_carregar`).
    abrir: function (rota) { if (!trancando) location.assign(rota); },
    trancar: function (alvo) {
      var t = window.__shviaSeletorEm || 0;
      window.__shviaSeletorEm = 0;
      if (t && Date.now() - t < 600000) { this.descobrir(); return; }
      trancando = true;
      location.replace(alvo);
    }
  };

  if (ios) {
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
  } else {
    // The iPhone opens the picker inside the app, with no resume to spare: a mark left there spared the NEXT return, and the
    // app came back without asking for Face ID.
    document.addEventListener('click', function (e) {
      var el = e.target;
      if (el && el.matches && el.matches('input[type=file]')) outraTela();
    }, true);
  }
}

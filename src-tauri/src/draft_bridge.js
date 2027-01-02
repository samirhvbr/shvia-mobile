// Injected into the authenticated Chat page. A navigation invalidates its document nonce.
function installDraftBridge(origin, documentId) {
  if (location.origin !== origin || location.pathname !== '/chat' || window.top !== window
      || !document.body?.dataset.chatOwner || !window.__TAURI_INTERNALS__?.invoke) return;
  const invoke = window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
  window.shviaDrafts = Object.freeze({
    version: 1,
    pending: true,
    queue: true,
    prepareForget: true,
    call(request) {
      if (location.origin !== origin || location.pathname !== '/chat') return Promise.reject('expired');
      return invoke('mobile_draft', { request, documentId });
    }
  });
  window.dispatchEvent(new Event('shvia:drafts-ready'));
}

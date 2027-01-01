// Rust calls this on load and again on permission changes, registration or token rotation.
// Return whether this page may request permission. The native guard limits it to once per run.
function deliverPush(status, token, hosts) {
  // Navigation can finish after the native URL check but before eval runs.
  if (location.protocol !== "https:" || location.port) return false;
  // A page can replace Array.prototype methods. Use comparisons for the origin fence.
  let allowed = false;
  for (let i = 0; i < hosts.length; i++) {
    if (hosts[i] === location.hostname) allowed = true;
  }
  if (!allowed) return false;

  function optedIn() {
    try {
      const owner = document.body && document.body.dataset.chatOwner;
      return !!owner && !!document.querySelector('meta[name="shvia-native-push"][content="eligible"]')
        && localStorage.getItem("shvia.nativePush.owner") === owner;
    } catch (_) {
      return false;
    }
  }

  const enabled = optedIn();
  window.__shviaPushPlatform = "ios";
  window.__shviaPushStatus = enabled ? status : "off";
  if (!enabled || status !== "granted") delete window.__shviaPushToken;
  window.dispatchEvent(new Event("shvia:push-status"));
  // A listener may have just disabled notifications or changed the account.
  if (!enabled || !optedIn()) return false;
  if (token && status === "granted") {
    window.__shviaPushToken = token;
    window.dispatchEvent(new Event("shvia:push-token"));
  }
  return true;
}

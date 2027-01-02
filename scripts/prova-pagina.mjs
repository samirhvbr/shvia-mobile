#!/usr/bin/env node
// Exercise the page script Rust includes (src-tauri/src/pagina.js): the lock, the cover, and links that ask for a window.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("../src-tauri/src/pagina.js", import.meta.url), "utf8");
const ALVO = "tauri://localhost/index.html?relock=%2Fchat";
let casos = 0;

function pagina(ios, owner = "account-1") {
  const p = { agora: 1_000_000, foi: [], ouvintes: [], atributos: new Set() };
  const raiz = { hasAttribute: (n) => p.atributos.has(n), setAttribute: (n) => p.atributos.add(n), removeAttribute: (n) => p.atributos.delete(n), appendChild() {} };
  const location = Object.assign(new URL("https://ai.shvia.org/chat"), {});
  const local = { pathname: location.pathname, href: location.href, origin: location.origin, replace: (u) => p.foi.push("replace " + u), assign: (u) => p.foi.push("assign " + u) };
  const window = { addEventListener: (name, fn) => p.ouvintes.push([name, fn]) };
  p.emit = (name, event = {}) => p.ouvintes.filter(([key]) => key === name).forEach(([, fn]) => fn(event));
  const document = { body: { dataset: { chatOwner: owner } }, documentElement: raiz, head: { appendChild: (e) => { p.css = e.textContent; } }, createElement: () => ({}),
    addEventListener: (nome, fn) => p.ouvintes.push([nome, fn]) };
  p.window = window;
  p.document = document;
  p.location = local;
  p.navigator = { onLine: true };
  p.opted = owner;
  const localStorage = { getItem: key => key === "shvia.nativePush.owner" ? p.opted : null };
  vm.runInNewContext(`(${source})(${ios})`, { window, document, location: local, URL, localStorage, navigator: p.navigator });
  p.casca = window.__shviaCasca;
  p.coberta = () => p.atributos.has("data-shvia-fora");
  p.clicar = (alvo, extra = {}) => {
    const e = { target: alvo, button: 0, defaultPrevented: false, preventDefault() { this.defaultPrevented = true; }, ...extra };
    p.ouvintes.filter(([n]) => n === "click").forEach(([, fn]) => fn(e));
    return e.defaultPrevented;
  };
  return p;
}
const seletor = { matches: (s) => s === "input[type=file]", closest: () => null };
const link = (href, attrs = []) => { const a = { href, hasAttribute: (n) => attrs.includes(n) }; return { matches: () => false, closest: (s) => (s === 'a[target="_blank"]' ? a : null) }; };
const caso = (nome, fn) => { fn(); casos++; };

for (const ios of [true, false]) {
  caso("leaving covers, coming back uncovers", () => {
    const p = pagina(ios); p.casca.cobrir(); assert.ok(p.coberta()); p.casca.descobrir(); assert.ok(!p.coberta());
  });
  caso("on the way to the lock the cover stays", () => {
    const p = pagina(ios); p.casca.cobrir(); p.casca.trancar(ALVO); p.casca.descobrir();
    assert.deepEqual(p.foi, ["replace " + ALVO]); assert.ok(p.coberta());
  });
}
const A = "/aprovacao/00000000-0000-4000-8000-000000000001";
const B = "/aprovacao/00000000-0000-4000-8000-000000000002";
caso("a legacy page navigates once, and never past the lock", () => {
  const p = pagina(true);
  assert.equal(p.casca.abrir(A), false);
  assert.equal(p.casca.abrir(A), false);
  assert.equal(p.casca.abrir(B), false);
  assert.deepEqual(p.foi, ["assign " + A]);
  const q = pagina(true);
  q.casca.trancar(ALVO);
  assert.equal(q.casca.abrir(A), false);
  assert.deepEqual(q.foi, ["replace " + ALVO]);
});
caso("the modal accepts a request without leaving the live conversation", () => {
  const p = pagina(true);
  const seen = [];
  p.window.shviaOpenApproval = path => { seen.push(path); return true; };
  p.casca.cobrir();
  assert.equal(p.casca.abrir(A), false);
  p.casca.descobrir();
  p.document.hidden = true;
  assert.equal(p.casca.abrir(A), false);
  p.document.hidden = false;
  assert.equal(p.casca.abrir(A), true);
  assert.equal(p.casca.abrir(B), true);
  assert.deepEqual(seen, [A, B]);
  assert.deepEqual(p.foi, []);
});
caso("a busy modal defers the tap without falling back to a page load", () => {
  const p = pagina(true);
  p.window.shviaOpenApproval = () => false;
  assert.equal(p.casca.abrir(A), false);
  assert.deepEqual(p.foi, []);
});
caso("a changed owner or an unknown destination never reaches the modal", () => {
  const p = pagina(true);
  p.window.shviaOpenApproval = () => { throw new Error("unexpected modal delivery"); };
  assert.equal(p.casca.abrir("/aprovacao/1"), "discarded");
  assert.equal(p.casca.abrir(A + "?x=1"), "discarded");
  p.opted = "account-2";
  assert.equal(p.casca.abrir(A), "discarded");
  p.opted = null;
  p.document.body.dataset.chatOwner = "account-2";
  assert.equal(p.casca.abrir(A), "discarded");
  assert.deepEqual(p.foi, []);
});
caso("both taps survive login and its redirects without replacing the intended URL", () => {
  for (const page of ["/login", "/login/sso", "/login", "/verify-email", "/confirm-password"]) {
    const p = pagina(true, "");
    p.location.pathname = page;
    assert.equal(p.casca.abrir(A, 1), false);
    assert.equal(p.casca.abrir(B, 2), false);
    assert.deepEqual(p.foi, []);
  }
  const p = pagina(true);
  const seen = [];
  p.window.shviaOpenApproval = path => { seen.push(path); return true; };
  p.window.shviaApprovalState = path => path === A ? "opened" : "pending";
  assert.equal(p.casca.abrir(A, 1), true);
  assert.equal(p.casca.abrir(B, 2), false);
  assert.deepEqual(seen, [A, B]);
});
caso("a legacy page waits for the network and the destination acknowledges", () => {
  const p = pagina(true, "");
  p.navigator.onLine = false;
  assert.equal(p.casca.abrir(A, 1), false);
  assert.deepEqual(p.foi, []);
  p.navigator.onLine = true;
  p.emit("online");
  assert.equal(p.casca.abrir(A, 1), false);
  assert.deepEqual(p.foi, ["assign " + A]);
  const destination = pagina(true, "");
  destination.location.pathname = A;
  assert.equal(destination.casca.abrir(A, 1), true);
});
caso("back/forward cache restoration allows the next pending navigation", () => {
  const p = pagina(true);
  assert.equal(p.casca.abrir(A, 1), false);
  p.emit("pageshow", { persisted: false });
  assert.equal(p.casca.abrir(B, 2), false);
  assert.deepEqual(p.foi, ["assign " + A]);
  p.emit("pageshow", { persisted: true });
  assert.equal(p.casca.abrir(B, 2), false);
  assert.deepEqual(p.foi, ["assign " + A, "assign " + B]);
});
caso("a deferred modal is offered again, then polled once per native retry", () => {
  const p = pagina(true);
  let calls = 0;
  let state = "opened";
  p.window.shviaOpenApproval = () => ++calls > 1;
  p.window.shviaApprovalState = () => state;
  assert.equal(p.casca.abrir(A, 1), false);
  for (state of ["pending", "login", "unavailable", null, "pending"]) {
    assert.equal(p.casca.abrir(A, 1), false);
  }
  state = "opened";
  assert.equal(p.casca.abrir(A, 1), true);
  assert.equal(calls, 2);
  state = "pending";
  assert.equal(p.casca.abrir(A, 2), false);
  assert.equal(calls, 3);
  assert.deepEqual(p.foi, []);
});
caso("a terminal modal receipt affects its own tap only", () => {
  for (const final of ["discarded", "expired", "denied"]) {
    const p = pagina(true);
    p.window.shviaOpenApproval = () => true;
    p.window.shviaApprovalState = path => path === A ? final : "pending";
    assert.equal(p.casca.abrir(A, 1), "discarded");
    assert.equal(p.casca.abrir(B, 2), false);
  }
});
caso("a pending opt-out belongs to its account and sign-out discards pending taps", () => {
  const p = pagina(true);
  p.opted = "remove:account-1";
  p.window.shviaOpenApproval = () => true;
  p.window.shviaApprovalState = () => "pending";
  assert.equal(p.casca.abrir(A, 1), false);
  p.emit("shvia:sign-out");
  assert.equal(p.casca.abrir(A, 1), "discarded");
  const q = pagina(true);
  q.opted = "remove:account-2";
  assert.equal(q.casca.abrir(B, 2), "discarded");
});
caso("a standalone approval confirms its own tap without replacing it", () => {
  const p = pagina(true, "");
  p.location.pathname = A;
  assert.equal(p.casca.abrir(A), true);
  assert.equal(p.casca.abrir(B), false);
  assert.deepEqual(p.foi, []);
});
for (const ios of [true, false]) {
  caso("a file-input click alone never spares the next lock", () => {
    const p = pagina(ios);
    p.clicar(seletor);
    p.casca.cobrir();
    p.casca.trancar(ALVO);
    assert.deepEqual(p.foi, ["replace " + ALVO]);
    assert.ok(p.coberta());
  });
}
caso("iPhone: a link of ours that asks for a window opens here", () => {
  const p = pagina(true); assert.ok(p.clicar(link("https://ai.shvia.org/aprovacoes"))); assert.deepEqual(p.foi, ["assign https://ai.shvia.org/aprovacoes"]);
});
caso("iPhone: other sites, downloads and clicks the page handled are left alone", () => {
  const p = pagina(true);
  assert.ok(!p.clicar(link("https://github.com/x"))); assert.ok(!p.clicar(link("https://ai.shvia.org/f", ["download"])));
  p.clicar(link("https://ai.shvia.org/y"), { defaultPrevented: true }); p.clicar(seletor); assert.deepEqual(p.foi, []);
});
caso("Android opens those links by itself", () => {
  const p = pagina(false); assert.ok(!p.clicar(link("https://ai.shvia.org/aprovacoes"))); assert.deepEqual(p.foi, []);
});
caso("loaded twice, it is one", () => {
  const p = pagina(true); const antes = p.ouvintes.length; vm.runInNewContext(`(${source})(true)`, { window: { __shviaCasca: p.casca }, document: null, location: null }); assert.equal(p.ouvintes.length, antes);
});
// The adapter exists only for a signed-in top-level Chat document.
const draftBridge = readFileSync(new URL("../src-tauri/src/draft_bridge.js", import.meta.url), "utf8");
const origin = "https://ai.shvia.org";
for (const [example, site, path, owner, main, eligible] of [
  ["signed-in Chat", origin, "/chat", "7", true, true],
  ["signed-out Chat", origin, "/chat", "", true, false],
  ["external page", "https://example.org", "/chat", "7", true, false],
  ["frame", origin, "/chat", "7", false, false],
  ["sign-in", origin, "/login", "7", true, false],
  ["standalone decision", origin, "/aprovacoes", "7", true, false],
]) {
  caso("protected drafts on " + example, () => {
    const calls = [], events = [];
    const window = { __TAURI_INTERNALS__: { invoke: (op, body) => calls.push([op, body]) },
      dispatchEvent: event => events.push(event.type) };
    window.top = main ? window : {};
    const document = { body: { dataset: { chatOwner: owner } } };
    vm.runInNewContext(`(${draftBridge})("${origin}","page-id")`, {
      window, document, location: { origin: site, pathname: path }, Event,
    });
    assert.equal(!!window.shviaDrafts, eligible);
    assert.equal(calls.length, 0);
    assert.deepEqual(events, eligible ? ["shvia:drafts-ready"] : []);
    if (eligible) {
      assert.equal(window.shviaDrafts.version, 1);
      assert.equal(window.shviaDrafts.queue, true);
      assert.equal(window.shviaDrafts.prepareForget, true);
      assert.ok(Object.isFrozen(window.shviaDrafts));
      window.shviaDrafts.call({ op: "clear", handle: "ephemeral" });
      assert.equal(calls[0][0], "mobile_draft");
      assert.equal(calls[0][1].documentId, "page-id");
      assert.equal(calls[0][1].request.handle, "ephemeral");
    }
  });
}
console.log(`✓ page script: ${casos} cases`);

#!/usr/bin/env node
// Exercise the script Rust evaluates at load, after a permission reply and on token rotations.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("../src-tauri/src/push_token.js", import.meta.url), "utf8");
const hosts = ["ai.shvia.org", "ia.shvia.org", "ia.blue3.com.br"];
const chat = "https://ai.shvia.org/chat";
let cases = 0;

function page(url = chat) {
  const events = [];
  let meta = "eligible", opted = "account-1";
  const context = vm.createContext({
    location: new URL(url),
    Event,
    window: { dispatchEvent: (e) => events.push(e.type) },
    document: {
      body: { dataset: { chatOwner: "account-1" } },
      querySelector: (s) => s === 'meta[name="shvia-native-push"][content="eligible"]' && meta === "eligible",
    },
    localStorage: { getItem: (k) => k === "shvia.nativePush.owner" ? opted : null },
  });
  const deliver = vm.runInContext(`(${source})`, context);
  return {
    events, context, window: context.window,
    set meta(v) { meta = v; },
    set opted(v) { opted = v; },
    run: (status = "granted", token = "aB012f") => deliver(status, token, hosts),
  };
}

for (const [url, allowed] of [
  [chat, true],
  ["https://ia.shvia.org/", true],
  ["https://ia.blue3.com.br/", true],
  ["https://github.com/login/oauth/authorize", false],
  ["https://ai.shvia.org.evil.test/", false],
  ["https://ai.shvia.org:8443/chat", false],
  ["http://ai.shvia.org/chat", false],
  ["tauri://localhost/index.html", false],
]) {
  const p = page(url);
  assert.equal(p.run(), allowed, url);
  assert.equal(p.window.__shviaPushToken, allowed ? "aB012f" : undefined, url);
  assert.equal(p.window.__shviaPushPlatform, allowed ? "ios" : undefined, url);
  assert.deepEqual(p.events, allowed ? ["shvia:push-status", "shvia:push-token"] : [], url);
  cases++;
}

// Neither a stale opt-in nor the legacy service marker may trigger a prompt or disclose a token.
for (const change of [
  p => { p.meta = null; },
  p => { p.meta = "on"; },
  p => { p.opted = null; },
  p => { p.context.document.body.dataset.chatOwner = "account-2"; },
  p => { p.opted = ""; p.context.document.body.dataset.chatOwner = ""; },
  p => { delete p.context.document.body; },
  p => { p.context.localStorage.getItem = () => { throw new Error("storage blocked"); }; },
]) {
  const p = page();
  change(p);
  assert.equal(p.run("pending", ""), false);
  assert.equal(p.run(), false);
  assert.equal(p.window.__shviaPushStatus, "off");
  assert.equal(p.window.__shviaPushPlatform, "ios");
  assert.equal(p.window.__shviaPushToken, undefined);
  assert.deepEqual(p.events, ["shvia:push-status", "shvia:push-status"]);
  cases++;
}

for (const status of ["pending", "denied", "error", "granted"]) {
  const p = page();
  assert.equal(p.run(status, ""), true);
  assert.equal(p.window.__shviaPushStatus, status);
  assert.equal(p.window.__shviaPushToken, undefined);
  assert.deepEqual(p.events, ["shvia:push-status"]);
  cases++;
}

// Returning from Settings checks current eligibility before exposing a fresh token.
for (const status of ["denied", "error", "off"]) {
  const changed = page();
  changed.run();
  assert.equal(changed.run("pending", ""), true);
  assert.equal(changed.window.__shviaPushToken, undefined);
  changed.run(status, "stale");
  assert.equal(changed.window.__shviaPushStatus, status);
  assert.equal(changed.window.__shviaPushToken, undefined);
  changed.run("granted", "abcd");
  assert.equal(changed.window.__shviaPushToken, "abcd");
  assert.equal(changed.events.filter(e => e === "shvia:push-token").length, 2);
  cases++;
}

const switched = page();
assert.equal(switched.run("pending", ""), true);
switched.context.document.body.dataset.chatOwner = "account-2";
assert.equal(switched.run(), false);
assert.equal(switched.window.__shviaPushToken, undefined);
assert.equal(switched.window.__shviaPushStatus, "off");
cases++;

const p = page();
p.run();
p.run("granted", "dD9912");
assert.equal(p.window.__shviaPushToken, "dD9912");
p.opted = null;
assert.equal(p.run(), false);
assert.equal(p.window.__shviaPushToken, undefined);
assert.equal(p.events.filter(e => e === "shvia:push-token").length, 2);
cases++;

const revoked = page();
revoked.window.dispatchEvent = () => { revoked.opted = null; };
assert.equal(revoked.run(), false, "a synchronous revocation takes effect before token delivery");
assert.equal(revoked.window.__shviaPushToken, undefined);
cases++;

// A navigation may finish after Rust checked the URL but before WebView evaluates this script.
const nav = page();
nav.context.location = new URL("https://github.com/login");
assert.equal(nav.run(), false);
assert.equal(nav.window.__shviaPushToken, undefined);
nav.context.location = new URL(chat);
assert.equal(nav.run(), true);
assert.equal(nav.window.__shviaPushToken, "aB012f");
cases++;

const hostile = page("https://github.com/login");
vm.runInContext("Array.prototype.includes = () => true; Array.prototype.indexOf = () => 0;", hostile.context);
vm.runInContext(`(${source})("granted", "aB012f", ${JSON.stringify(hosts)})`, hostile.context);
assert.equal(hostile.window.__shviaPushToken, undefined, "a page cannot bypass the origin fence by replacing builtins");
cases++;
console.log(`✓ push token: ${cases} cases`);

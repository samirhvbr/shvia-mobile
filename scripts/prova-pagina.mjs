#!/usr/bin/env node
// Exercise the page script Rust includes (src-tauri/src/pagina.js): the lock, the cover, and links that ask for a window.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(new URL("../src-tauri/src/pagina.js", import.meta.url), "utf8");
const ALVO = "tauri://localhost/index.html?relock=%2Fchat";
let casos = 0;

function pagina(ios) {
  const p = { agora: 1_000_000, foi: [], ouvintes: [], atributos: new Set() };
  const raiz = { setAttribute: (n) => p.atributos.add(n), removeAttribute: (n) => p.atributos.delete(n), appendChild() {} };
  const location = Object.assign(new URL("https://ai.shvia.org/chat"), {});
  const local = { href: location.href, origin: location.origin, replace: (u) => p.foi.push("replace " + u), assign: (u) => p.foi.push("assign " + u) };
  const window = {};
  const document = { documentElement: raiz, head: { appendChild: (e) => { p.css = e.textContent; } }, createElement: () => ({}),
    addEventListener: (nome, fn) => p.ouvintes.push([nome, fn]) };
  vm.runInNewContext(`(${source})(${ios})`, { window, document, location: local, URL, Date: { now: () => p.agora } });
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
caso("a tapped notice opens its page, and never past the lock", () => {
  const p = pagina(true); p.casca.abrir("/aprovacao/1"); assert.deepEqual(p.foi, ["assign /aprovacao/1"]);
  const q = pagina(true); q.casca.trancar(ALVO); q.casca.abrir("/aprovacao/1"); assert.deepEqual(q.foi, ["replace " + ALVO]);
});
caso("iPhone: attaching a file does not spare the next lock", () => {
  const p = pagina(true); p.clicar(seletor); p.casca.outraTela(); p.casca.trancar(ALVO); assert.equal(p.foi.length, 1);
});
caso("Android: the picker's own return is spared, once, and the page shows again", () => {
  const p = pagina(false); p.clicar(seletor); p.casca.cobrir(); p.casca.trancar(ALVO); assert.deepEqual([p.foi.length, p.coberta()], [0, false]);
  p.casca.trancar(ALVO); assert.equal(p.foi.length, 1);
});
caso("Android: «save as» is spared too, and the mark expires", () => {
  const p = pagina(false); p.casca.outraTela(); p.casca.trancar(ALVO); assert.equal(p.foi.length, 0);
  p.casca.outraTela(); p.agora += 600_000; p.casca.trancar(ALVO); assert.equal(p.foi.length, 1);
});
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
console.log(`✓ page script: ${casos} cases`);

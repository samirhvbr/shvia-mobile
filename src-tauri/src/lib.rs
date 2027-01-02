//! ShvIA Mobile — shell fino Tauri 2 (iOS + Android).
//!
//! A janela abre a casca local (`src/`), que mostra um splash com a marca e
//! redireciona o WebView (WKWebView no iOS, System WebView no Android) para o
//! ShvIA hospedado (`https://ai.shvia.org`). A partir daí a UI é o próprio
//! Blade do ShvIA — "mesmas funções" (espelha a postura do SHVIA-DESKTOP).
//!
//! The remote Chat can export a file (ADR-005) and request scoped draft recovery
//! (ADR-006). No raw storage, platform key or native plugin is exposed to a page.
//!
//! **Mobile-only:** sem menu / multi-janela / geometria de janela (isso é
//! desktop). A leitura em voz (TTS) usa o `speechSynthesis` nativo do WebView
//! (iOS/Android já têm voz pt-BR), então **não** precisa da ponte espeak do
//! Linux/WebKitGTK. Links externos abrem no navegador do SO via `on_navigation`.

use std::sync::Mutex;

use tauri::{webview::PageLoadEvent, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

#[cfg(any(target_os = "ios", test))]
mod ios_export;

#[cfg(any(mobile, test))]
mod drafts;
#[cfg(mobile)]
mod draft_bridge;

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "ios")]
use tauri_plugin_shvia_push::ShviaPushExt;

#[cfg(any(target_os = "ios", test))]
mod notification_permission;

#[cfg(target_os = "ios")]
use notification_permission::{Query as PushQuery, Trigger as PushTrigger};

#[cfg(target_os = "ios")]
type NotificationPermission = Mutex<notification_permission::Permission>;

/// Face ID lock on or off, as the local shell last reported it (`trava_biometrica`). The
/// preference lives in the local shell's `localStorage`, an origin this process cannot read,
/// so the shell reports it on every start and after every change.
struct TravaLigada(AtomicBool);

/// Origin of the local shell, learned on its first page load. It differs per platform
/// (`tauri://localhost` on iOS, `http://tauri.localhost` on Android), and the relock has to
/// send the webview back there.
struct CascaLocal(Mutex<Option<tauri::Url>>);

#[cfg(any(target_os = "ios", test))]
mod approval_taps;

#[cfg(target_os = "ios")]
type PendingTaps = Mutex<approval_taps::Queue>;

/// Retry after the page or focus returns. The local gate and external sign-in
/// pages never receive a tap. The page checks the cover before acknowledging it.
#[cfg(target_os = "ios")]
fn offer_approval_taps<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let taps = app.state::<PendingTaps>().lock().unwrap().pending(std::time::Instant::now());
    for tap in taps {
        offer_approval_tap(app, tap);
    }
}

#[cfg(target_os = "ios")]
fn offer_approval_tap<R: tauri::Runtime>(app: &tauri::AppHandle<R>, tap: approval_taps::Tap) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !window.url().is_ok_and(|u| recebe_script_da_casca(&u)) {
        return;
    }
    let handle = app.clone();
    let _ = window.eval_with_callback(tap.script(), move |reply| {
        let queue = handle.state::<PendingTaps>();
        let bound = queue.lock().unwrap().bind(tap.id, &reply, std::time::Instant::now());
        if let Some(bound) = bound {
            offer_approval_tap(&handle, bound);
        } else if queue.lock().unwrap().receipt(tap.id, &reply) {
            // A network return or a free slot in the modal need not produce
            // a focus or page-load event. Recheck locally without a new IPC.
            let handle = handle.clone();
            std::thread::spawn(move || {
                let mut delay = 1;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(delay));
                    if !handle.state::<PendingTaps>().lock().unwrap().retry_pending(std::time::Instant::now()) {
                        break;
                    }
                    offer_approval_taps(&handle);
                    delay = (delay * 2).min(8);
                }
            });
        }
    });
}

/// Called by the local shell only. The `default` capability (local pages) allows it; the
/// remote capability only grants file export and scoped drafts (ADR-005 and ADR-006).
#[tauri::command]
fn trava_biometrica(ligada: bool, trava: tauri::State<'_, TravaLigada>) {
    trava.0.store(ligada, Ordering::SeqCst);
}

/// Where the webview goes when the app comes back with the lock on: the local shell's gate,
/// carrying the page to return to. Only the PATH and query travel, never a host, so the
/// gate cannot become an open redirect. `None` when the current page is not the ShvIA
/// server (the gate itself, the splash, anything else): nothing to lock.
// Only the mobile `Resumed` handler calls these; on the host they are reached by tests.
#[cfg_attr(not(mobile), allow(dead_code))]
fn alvo_da_retrava(casca: &tauri::Url, atual: &tauri::Url) -> Option<String> {
    let host = atual.host_str()?;
    if atual.scheme() != "https" || !SERVER_HOSTS.contains(&host) {
        return None;
    }
    let mut volta = atual.path().to_string();
    if let Some(q) = atual.query() {
        volta.push('?');
        volta.push_str(q);
    }
    let mut alvo = casca.join("index.html").ok()?;
    alvo.query_pairs_mut().clear().append_pair("relock", &volta);
    Some(alvo.to_string())
}

/// Android's MainActivity reports whether this exact resume has a picker result.
/// A fresh resume always writes its own value before Wry posts the event. Neither
/// a Web click nor a failed launch can skip the next biometric prompt.
#[cfg(target_os = "android")]
static PICKER_RETURN: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "android")]
#[export_name = "Java_cloud_blue3_shvia_MainActivity_setPickerReturn"]
pub extern "system" fn set_picker_return(
    _env: *mut std::ffi::c_void,
    _activity: *mut std::ffi::c_void,
    matched: u8,
) {
    PICKER_RETURN.store(matched != 0, Ordering::SeqCst);
}

/// A page that is still loading can go straight to the gate without its script.
// Only the mobile `Resumed` handler calls these; on the host they are reached by tests.
#[cfg_attr(not(mobile), allow(dead_code))]
fn retrava_js(alvo: &str) -> String {
    format!("(function(c){{c?c.trancar({alvo:?}):location.replace({alvo:?})}})(window.__shviaCasca);")
}

/// The cover and lock on both systems, plus same-window links on the iPhone.
fn pagina_js() -> String {
    format!("({})({});", include_str!("pagina.js"), cfg!(target_os = "ios"))
}

/// The app is leaving the screen. With the lock on, the page covers itself before the system takes the picture it shows in the
/// app switcher. iOS raises `Suspended` from `sceneWillResignActive`, which also comes with the control center or a permission
/// question, and `Focused(true)` when the app is active again. ShvIA Money does the same, accepted on an iPhone on 12/12/2026.
#[cfg_attr(not(mobile), allow(dead_code))]
fn cobrir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if app.state::<TravaLigada>().0.load(Ordering::SeqCst) {
        na_pagina(app, "cobrir()");
    }
}

/// Calls the page script, in a ShvIA page and nowhere else.
#[cfg_attr(not(mobile), allow(dead_code))]
fn na_pagina<R: tauri::Runtime>(app: &tauri::AppHandle<R>, acao: &str) {
    if let Some(janela) = app.get_webview_window("main") {
        if janela.url().is_ok_and(|u| recebe_script_da_casca(&u)) {
            let _ = janela.eval(format!("window.__shviaCasca&&window.__shviaCasca.{acao};"));
        }
    }
}

/// Relock on return: runs on every resume of the main window, and does nothing unless the
/// lock is on and the current page is the ShvIA server.
// Only the mobile `Resumed` handler calls these; on the host they are reached by tests.
#[cfg_attr(not(mobile), allow(dead_code))]
fn retravar<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(target_os = "android")]
    if PICKER_RETURN.swap(false, Ordering::SeqCst) {
        na_pagina(app, "descobrir()");
        return;
    }
    if !app.state::<TravaLigada>().0.load(Ordering::SeqCst) {
        return;
    }
    let Some(casca) = app.state::<CascaLocal>().0.lock().unwrap().clone() else {
        return;
    };
    let Some(janela) = app.get_webview_window("main") else {
        return;
    };
    let Ok(atual) = janela.url() else {
        return;
    };
    if let Some(alvo) = alvo_da_retrava(&casca, &atual) {
        let _ = janela.eval(retrava_js(&alvo));
    }
}

/// Rust checks the URL now. The script checks the origin, account and opt-in again at evaluation time.
#[cfg(target_os = "ios")]
fn report_push<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        if w.url().is_ok_and(|u| recebe_script_da_casca(&u)) {
            let script = app.state::<NotificationPermission>().lock().unwrap().script();
            let _ = w.eval(script);
        }
    }
}

/// Reconfirm the signed-in account and opt-in before querying iOS. The final
/// delivery checks them again in case the person switched accounts meanwhile.
#[cfg(target_os = "ios")]
fn check_push<R: tauri::Runtime>(app: &tauri::AppHandle<R>, trigger: PushTrigger) {
    let Some(webview) = app.get_webview_window("main") else {
        return;
    };
    if !webview.url().is_ok_and(|u| recebe_script_da_casca(&u)) {
        return;
    }
    let permission = app.state::<NotificationPermission>();
    let Some(script) = permission.lock().unwrap().probe(trigger) else {
        return;
    };
    let handle = app.clone();
    let _ = webview.eval_with_callback(script, move |eligible| {
        if eligible != "true" {
            return;
        }
        let permission = handle.state::<NotificationPermission>();
        let Some(query) = permission.lock().unwrap().begin(trigger) else {
            return;
        };
        let handle = handle.clone();
        std::thread::spawn(move || {
            let result = match query {
                PushQuery::Request => handle.shvia_push().request_permission(),
                PushQuery::Settings { register } => handle.shvia_push().read_permission(register),
            };
            let status = result.as_ref().ok().map(|p| p.status.as_str());
            handle.state::<NotificationPermission>().lock().unwrap().complete(status);
            report_push(&handle);
        });
    });
}

/// The page's `saveFile` (ADR-005). The ShvIA web already asks `Ponte.tem('saveFile')` before
/// a download and sends `{name, dataBase64}`: the page holds the authenticated session and reads
/// the bytes; the shell only writes them where the person chooses. Without it, a download on
/// Android went nowhere (wry has no download handler, and a `blob:` link cannot leave the page).
///
/// Only `saveFile` goes into `window.__shviaCode`. The web starts its desktop Code mode only for
/// a bridge that has `spawn` and `send` (shvia-web `CodePonteSoComMetodoTest`); before that
/// change, the object's mere presence would have booted Code mode on the phone.
const PONTE_SALVAR_JS: &str = r#"(function () {
  var p = (window.__shviaCode = window.__shviaCode || {});
  if (typeof p.saveFile === 'function') return;
  p.saveFile = function (a) {
    a = a || {};
    return window.__TAURI_INTERNALS__.invoke('salvar_arquivo', {
      nome: String(a.name || ''),
      dadosBase64: String(a.dataBase64 || '')
    });
  };
})();"#;

/// Ceiling for one saved file. The bytes cross the IPC as base64 inside a string, so a file
/// several times this size would be several times that in memory, twice (JS and Rust).
const TETO_BYTES: usize = 50 * 1024 * 1024;

/// What the page reads back: `saved` false is a cancelled dialog, not an error.
#[derive(serde::Serialize)]
struct Salvo {
    saved: bool,
    path: Option<String>,
}

/// The name the dialog suggests: the last path segment only, without characters no file
/// system accepts, and never empty. The page supplies it, so it is not trusted to be a name.
fn nome_seguro(nome: &str) -> String {
    let base = nome.rsplit(['/', '\\']).next().unwrap_or_default();
    let limpo: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let limpo = limpo.trim().trim_start_matches('.').trim();
    if limpo.is_empty() {
        return "arquivo".to_string();
    }
    limpo.chars().take(120).collect()
}

/// The page's base64, decoded, refused past `TETO_BYTES` before decoding a byte of it.
fn decodificar(b64: &str) -> Result<Vec<u8>, String> {
    decodificar_ate(b64, TETO_BYTES)
}

fn decodificar_ate(b64: &str, teto: usize) -> Result<Vec<u8>, String> {
    use base64::Engine as _;
    let b64 = b64.trim();
    if b64.len() > teto / 3 * 4 + 4 {
        return Err(format!("E_SAVE_SIZE: arquivo maior que {} MB", teto / (1024 * 1024)));
    }
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| "conteúdo do arquivo ilegível".to_string())
}

/// Reached by the ShvIA page only (capability `servidor-shvia`). The dialog blocks, so it runs
/// off the main thread.
#[tauri::command]
async fn salvar_arquivo<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    nome: String,
    dados_base64: String,
) -> Result<Salvo, String> {
    let nome = nome_seguro(&nome);
    let bytes = decodificar(&dados_base64)?;
    tauri::async_runtime::spawn_blocking(move || gravar_onde_escolher(&app, &nome, &bytes))
        .await
        .map_err(|e| e.to_string())?
}

/// The system "save as" (`tauri-plugin-dialog`), then the bytes, written from Rust.
///
/// - **Android:** `ACTION_CREATE_DOCUMENT` returns a `content://` URI, and `tauri-plugin-fs`
///   opens it for writing.
/// - **iOS:** the plugin's save dialog EXPORTS a file that already exists in the app's
///   Documents under the suggested name (it creates an empty one otherwise). So the bytes are
///   staged with exclusive creation, exported, and the staged copy removed. An existing
///   document or an already active export is refused before opening another sheet.
fn gravar_onde_escolher<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    nome: &str,
    bytes: &[u8],
) -> Result<Salvo, String> {
    use tauri_plugin_dialog::DialogExt;

    #[cfg(target_os = "ios")]
    {
        static EXPORTER: ios_export::Exporter = ios_export::Exporter::new();
        let documents = app
            .path()
            .document_dir()
            .map_err(|e| e.to_string())?;
        let escolhido = EXPORTER.with_staged_file(&documents, nome, bytes, || {
            app.dialog().file().set_file_name(nome).blocking_save_file()
        })?;
        Ok(Salvo {
            saved: escolhido.is_some(),
            path: escolhido.map(|_| nome.to_string()),
        })
    }

    #[cfg(not(target_os = "ios"))]
    {
        use std::io::Write;
        use tauri_plugin_fs::FsExt;

        let Some(destino) = app.dialog().file().set_file_name(nome).blocking_save_file() else {
            return Ok(Salvo {
                saved: false,
                path: None,
            });
        };
        let mut opcoes = tauri_plugin_fs::OpenOptions::new();
        opcoes.write(true).create(true).truncate(true);
        let mut arquivo = app.fs().open(destino, opcoes).map_err(|e| e.to_string())?;
        arquivo.write_all(bytes).map_err(|e| e.to_string())?;
        Ok(Salvo {
            saved: true,
            path: Some(nome.to_string()),
        })
    }
}

/// Injetado em cada página carregada (`on_page_load`): uma **tarja "Sistema
/// Offline"** clicável para recarregar. O `eval` do Tauri roda fora da CSP da
/// página, então funciona na página remota do ShvIA.
///
/// v2 (01/08/2026, espelhando o desktop): `navigator.onLine` vira só GATILHO DE
/// SUSPEITA — a tarja apenas aparece se uma sonda REAL ao `/up` (health barato
/// do Laravel) falhar, e re-sonda a cada 15 s até o servidor voltar. O bug que
/// motivou foi no WebKitGTK do desktop (GNetworkMonitor mente com VPN/rotas
/// incomuns); o WKWebView é mais confiável, mas as cascas são espelhadas e a
/// sonda é estritamente melhor nos dois.
const OFFLINE_BANNER_JS: &str = r#"(function () {
  if (window.__shviaOffline) return;
  window.__shviaOffline = true;
  var bar = document.createElement('div');
  bar.id = 'shvia-offline-bar';
  bar.textContent = '⚠  Sistema Offline — toque para recarregar';
  var s = bar.style;
  s.position='fixed'; s.top='0'; s.left='0'; s.right='0'; s.zIndex='2147483647';
  s.background='#c0392b'; s.color='#fff'; s.textAlign='center'; s.padding='calc(env(safe-area-inset-top,0px) + 8px) 12px 8px';
  s.font='600 14px system-ui,sans-serif'; s.letterSpacing='.02em'; s.cursor='pointer';
  s.boxShadow='0 2px 8px rgba(0,0,0,.35)';
  bar.addEventListener('click', function () { location.reload(); });
  function mount(){ var r=document.body||document.documentElement; if(r&&!document.getElementById('shvia-offline-bar')) r.appendChild(bar); }
  var checking=false, timer=null;
  function show(){ bar.style.display='block'; if(!timer) timer=setInterval(check, 15000); }
  function hide(){ bar.style.display='none'; if(timer){ clearInterval(timer); timer=null; } }
  function check(){
    if (checking) return; checking = true;
    var ctl = ('AbortController' in window) ? new AbortController() : null;
    var to = setTimeout(function(){ if (ctl) ctl.abort(); }, 5000);
    fetch('/up', { cache:'no-store', signal: ctl && ctl.signal })
      .then(function(r){ if (r.ok) { hide(); } else { show(); } })
      .catch(function(){ show(); })
      .finally(function(){ clearTimeout(to); checking = false; });
  }
  function update(){ if (navigator.onLine) { hide(); } else { check(); } }
  mount(); update();
  window.addEventListener('online', update);
  window.addEventListener('offline', update);
})();"#;

/// Host CANÔNICO do servidor do ShvIA — o destino da navegação da casca.
const SERVER_HOST: &str = "ai.shvia.org";

/// Hosts EXATOS aceitos como o servidor do ShvIA. Mantido em PARIDADE com
/// `SERVER_HOSTS` de SHVIA-DESKTOP/src-tauri/src/lib.rs — as duas cascas são
/// espelhadas de propósito.
///
/// Lista exata, **sem sufixo curinga**. O curinga anterior
/// (`host.ends_with(".blue3.com.br")`) aceitava QUALQUER subdomínio do domínio
/// corporativo dentro do app; o desktop fechou isso no 0.9.0 e o mobile herda a
/// mesma postura agora. Cada entrada foi verificada por DNS:
///
/// - `ai.shvia.org` — canônico (200.36.196.254).
/// - `ia.shvia.org` — CNAME de `ai.shvia.org`, mesma instância.
/// - `ia.blue3.com.br` — domínio legado, MESMO IP. Só durante a transição;
///   remover esta linha é tudo o que o desligamento dele exige.
///
/// O ápex `shvia.org` fica FORA de propósito: resolve para outro IP
/// (170.233.231.20) e serve a landing, não o app — tem de abrir no navegador.
///
/// No MESMO IP do ápex vive `mem.shvia.org` (servidor ai-memory, desde
/// 31/07/2026) — o melhor argumento contra o curinga que esta lista recusa: é
/// `.shvia.org`, é nosso, é legítimo, e mesmo assim **não pode entrar**. Serve
/// wiki markdown **escrita por agentes**, e o curinga o teria admitido sozinho
/// no dia em que o DNS subiu, sem ninguém decidir nada.
const SERVER_HOSTS: &[&str] = &[SERVER_HOST, "ia.shvia.org", "ia.blue3.com.br"];

/// GitHub's sign-in and OAuth consent pages: the only part of github.com that stays inside
/// the app (finding f169, the owner's answer on 24/09/2026: "it is on, fix it in the app").
/// The web's "connect GitHub" goes to `github.com/login/oauth/authorize` and comes back to
/// `ai.shvia.org/integracoes/github/callback`. Opened in the OS browser, like every external
/// link, the callback landed where the app's session is not, and the user never came back to
/// the app. Inside the webview, the whole round trip keeps the app's cookie jar.
///
/// By PATH, not by host: `/login` (sign-in and `/login/oauth/…`) and `/session`, `/sessions/…`
/// (the sign-in form's POST and the two-factor steps). Everything else on github.com, a
/// repository or the sign-up page, is still an external link. These pages get no IPC and no
/// injected script (`recebe_script_da_casca`). A sign-in that leaves GitHub (SSO through
/// another provider) opens outside and does not come back; password and 2FA do.
fn e_login_do_github(url: &tauri::Url) -> bool {
    if url.scheme() != "https" || url.host_str() != Some("github.com") {
        return false;
    }
    let p = url.path();
    p == "/login" || p.starts_with("/login/") || p == "/session" || p.starts_with("/sessions/")
}

/// Which pages get the shell's script (version, offline banner, cover, push token):
/// the ShvIA server only. It used to be "every page that is not the local shell", which was
/// the same thing while nothing else loaded inside the app. With GitHub's sign-in inside it,
/// that rule would hand the push token to github.com.
fn recebe_script_da_casca(url: &tauri::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|h| SERVER_HOSTS.contains(&h))
}

/// Uma navegação fica **no app** se for a casca local (localhost/tauri) ou um
/// host do servidor do ShvIA em https; qualquer outra origem é link externo e
/// abre no navegador do SO.
fn is_internal(url: &tauri::Url) -> bool {
    let host = match url.host_str() {
        Some(h) => h,
        None => return false,
    };
    // Casca local: `http` (Vite dev + prod Android) e `tauri` (prod iOS).
    // O servidor exige https.
    match url.scheme() {
        "https" => SERVER_HOSTS.contains(&host),
        "http" => host == "localhost" || host == "tauri.localhost",
        "tauri" => host == "localhost",
        _ => false,
    }
}

/// The frames the page builds itself, from text it already has: the widgets and document previews of an answer, and the
/// frame that runs Python (`srcdoc` in shvia-web). WebKit asks the app about each one, and wry 0.57 passes on the address
/// alone, without saying that it is a frame inside the page. Until 0.7.16 the answer was no, and `about:srcdoc` went to the
/// system browser: the frame stayed blank. Android's WebView does not ask about `about:` inside a frame.
///
/// Nothing is reached by saying yes. The document comes from the page, which isolates it (`sandbox`, a CSP without network),
/// and the window itself cannot go to `about:srcdoc`. What such a frame tries to open is a new question, answered above:
/// the page's own `frame-src` is what stops it from opening an address by itself (shvia-web, WIDGETS-NA-RESPOSTA.md).
fn e_quadro_da_pagina(url: &tauri::Url) -> bool {
    matches!(url.as_str(), "about:srcdoc" | "about:blank")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[allow(unused_mut)] // no host o bloco `#[cfg(mobile)]` some → `mut` não usado
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // The page's download (ADR-005). Called from Rust only: no capability grants a
        // `dialog:` or `fs:` permission, so no page reaches either plugin directly.
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init());

    // Biometric authentication belongs to the bundled page. Only Rust can call the draft plugin.
    #[cfg(mobile)]
    {
        builder = builder.plugin(tauri_plugin_biometric::init())
            .plugin(tauri_plugin_shvia_drafts::init())
            .manage(draft_bridge::State::default());
    }

    // Push (M3/ADR-002): plugin interno iOS-only. O token do APNs sobe do
    // Swift por Channel e é injetado na página remota; a página continua sem
    // NENHUM comando nativo exposto (quem fala com o plugin é o Rust daqui).
    // Android (FCM) fica para depois — por isso `target_os = "ios"`, não `mobile`.
    #[cfg(target_os = "ios")]
    {
        builder = builder.plugin(tauri_plugin_shvia_push::init());
    }

    #[cfg(mobile)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        trava_biometrica, salvar_arquivo, draft_bridge::mobile_draft
    ]);
    #[cfg(not(mobile))]
    let builder = builder.invoke_handler(tauri::generate_handler![trava_biometrica, salvar_arquivo]);

    builder
        .on_window_event(|janela, evento| {
            // Mobile only: `Resumed` is Android's `onResume` and iOS's `sceneWillEnterForeground`
            // (the app declares the scene manifest, and tao 0.37.1 raises `Resumed` from that
            // callback in scene mode; `applicationWillEnterForeground` is its path for apps
            // without scenes). The Face ID prompt itself does not fire it.
            #[cfg(mobile)]
            {
                let drafts = janela.state::<draft_bridge::State>();
                if matches!(evento, tauri::WindowEvent::Suspended) {
                    drafts.cover(true);
                } else if matches!(evento, tauri::WindowEvent::Focused(true)) {
                    drafts.cover(false);
                }
                match evento {
                    tauri::WindowEvent::Suspended => cobrir(janela.app_handle()),
                    tauri::WindowEvent::Resumed => retravar(janela.app_handle()),
                    // After `Resumed` when the app comes from the background; alone when it was only inactive.
                    tauri::WindowEvent::Focused(true) => {
                        // Android can focus the Activity before the local shell even exists.
                        // Only a suspended, locked page can have a cover to remove.
                        #[cfg(target_os = "android")]
                        if janela.state::<TravaLigada>().0.load(Ordering::SeqCst) {
                            na_pagina(janela.app_handle(), "descobrir()");
                        }
                        #[cfg(target_os = "ios")]
                        na_pagina(janela.app_handle(), "descobrir()");
                        #[cfg(target_os = "ios")]
                        offer_approval_taps(janela.app_handle());
                        #[cfg(target_os = "ios")]
                        check_push(janela.app_handle(), PushTrigger::Focus);
                    }
                    _ => {}
                }
            }
            #[cfg(not(mobile))]
            {
                let _ = (janela, evento);
            }
        })
        .setup(|app| {
            app.manage(TravaLigada(AtomicBool::new(false)));
            app.manage(CascaLocal(Mutex::new(None)));
            #[cfg(target_os = "ios")]
            app.manage(PendingTaps::default());
            #[cfg(target_os = "ios")]
            app.manage(NotificationPermission::default());

            let handle = app.handle().clone();
            let main = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()));
            // The Web page must know before its first input handler that a protected adapter exists.
            // This early marker grants no native command and carries no account data.
            #[cfg(mobile)]
            let main = main.initialization_script(draft_bridge::marker());
            main.title("ShvIA")
                .on_navigation(move |url| {
                    if is_internal(url) || e_login_do_github(url) || e_quadro_da_pagina(url) {
                        return true;
                    }
                    // link externo → navegador do SO, não dentro do app.
                    let _ = handle.opener().open_url(url.to_string(), None::<&str>);
                    false
                })
                // injeta a tarja "Sistema Offline" SÓ nas páginas remotas do
                // ShvIA: a casca local tem UI própria de offline (splash com
                // "Tentar novamente") — com a tarja junto ficava em dobro.
                // Também expõe a versão da casca (`window.__shviaShellVersion`)
                // para o ShvIA web poder exibi-la junto da versão do servidor.
                .on_page_load(|webview, payload| {
                    #[cfg(mobile)]
                    if let PageLoadEvent::Started = payload.event() {
                        webview.state::<draft_bridge::State>().navigate();
                    }
                    if let PageLoadEvent::Finished = payload.event() {
                        let host = payload.url().host_str().unwrap_or_default().to_owned();
                        if host == "localhost" || host == "tauri.localhost" {
                            // Learn where the local shell lives, for the relock.
                            let mut casca = payload.url().clone();
                            casca.set_path("/");
                            casca.set_query(None);
                            casca.set_fragment(None);
                            *webview.state::<CascaLocal>().0.lock().unwrap() = Some(casca);
                        } else if recebe_script_da_casca(payload.url()) {
                            let js = format!(
                                "window.__shviaShellVersion={:?};{}{}{}",
                                env!("CARGO_PKG_VERSION"),
                                OFFLINE_BANNER_JS,
                                pagina_js(),
                                PONTE_SALVAR_JS
                            );
                            let _ = webview.eval(js);
                            #[cfg(mobile)]
                            if let Some(script) = webview.state::<draft_bridge::State>().script(payload.url()) {
                                let _ = webview.eval(script);
                            }
                            #[cfg(target_os = "ios")]
                            offer_approval_taps(webview.app_handle());

                            // Expose availability even before opt-in. Only an eligible, signed-in
                            // page with this account's explicit choice may ask the system.
                            #[cfg(target_os = "ios")]
                            check_push(webview.app_handle(), PushTrigger::Load);
                        }
                    }
                })
                .build()?;

            // Canal de eventos do push (iOS): o Swift entrega token/rota/erro
            // aqui; token vai pro estado + eval; tap navega (rota sanitizada).
            #[cfg(target_os = "ios")]
            {
                let handle = app.handle().clone();
                let channel = tauri::ipc::Channel::new(move |event| {
                    let tauri::ipc::InvokeResponseBody::Json(json) = event else {
                        return Ok(());
                    };
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&json) else {
                        return Ok(());
                    };
                    match v.get("type").and_then(|t| t.as_str()) {
                        Some("token") => {
                            let token = v.get("token").and_then(|t| t.as_str()).unwrap_or_default();
                            handle.state::<NotificationPermission>().lock().unwrap().receive(token);
                            report_push(&handle);
                        }
                        Some("route") => {
                            if let Some(path) = v.get("route").and_then(|r| r.as_str()) {
                                let age = v.get("ageMs").and_then(|n| n.as_u64()).unwrap_or(0);
                                let added = handle.state::<PendingTaps>().lock().unwrap().push(
                                    path,
                                    std::time::Duration::from_millis(age),
                                    std::time::Instant::now(),
                                );
                                if added {
                                    offer_approval_taps(&handle);
                                }
                            }
                        }
                        Some("error") => {
                            *handle.state::<NotificationPermission>().lock().unwrap() =
                                notification_permission::Permission::Error;
                            report_push(&handle);
                        }
                        _ => {}
                    }
                    Ok(())
                });
                if app.shvia_push().watch_token(channel).is_err() {
                    *app.state::<NotificationPermission>().lock().unwrap() =
                        notification_permission::Permission::NoChannel;
                    report_push(app.handle());
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erro ao executar o aplicativo ShvIA Mobile");
}

// O `mod tests` fica no FIM do arquivo, e não no meio: o lint
// `clippy::items_after_test_module` reprova qualquer item declarado depois dele, e o
// `run()` estava logo abaixo — `cargo clippy -- -D warnings` deste repo já vinha
// VERMELHO antes de 02/09/2026, sem ninguém ver, porque o CI daqui não roda clippy.
// Mesma família do achado F-20 (que mediu só o DESKTOP).
#[cfg(test)]
mod tests {
    use super::{
        alvo_da_retrava, decodificar_ate, e_login_do_github, e_quadro_da_pagina, is_internal, nome_seguro,
        pagina_js, recebe_script_da_casca, retrava_js, PONTE_SALVAR_JS, SERVER_HOSTS,
    };

    /// The page supplies the name, so it is cleaned, never trusted as a path.
    #[test]
    fn o_nome_do_arquivo_e_so_um_nome() {
        assert_eq!(nome_seguro("relatorio.pdf"), "relatorio.pdf");
        assert_eq!(nome_seguro("../../etc/passwd"), "passwd");
        assert_eq!(nome_seguro("C:\\Users\\x\\notas.md"), "notas.md");
        assert_eq!(nome_seguro("a<b>:c|d?e*.txt"), "abcde.txt");
        assert_eq!(nome_seguro(".oculto"), "oculto");
        assert_eq!(nome_seguro(""), "arquivo");
        assert_eq!(nome_seguro("/"), "arquivo");
        assert_eq!(nome_seguro("..."), "arquivo");
        assert_eq!(nome_seguro(&"x".repeat(300)).chars().count(), 120);
    }

    #[test]
    fn o_conteudo_chega_decodificado_e_o_teto_recusa_antes() {
        assert_eq!(decodificar_ate("b2k=", 1024).unwrap(), b"oi");
        assert!(decodificar_ate("não é base64", 1024).is_err());
        // 16 bytes of base64 is 12 bytes of file: past a 6-byte ceiling, refused unread.
        let erro = decodificar_ate("AAAAAAAAAAAAAAAA", 6).unwrap_err();
        assert!(erro.contains("maior que"), "{erro}");
    }

    /// The JS the page calls and the command's parameters are two spellings of one contract:
    /// Tauri exposes `dados_base64` as `dadosBase64`. A rename on one side alone would make
    /// every download fail with a missing-argument error that nothing here would see.
    #[test]
    fn a_ponte_js_e_o_comando_falam_os_mesmos_nomes() {
        assert!(PONTE_SALVAR_JS.contains("invoke('salvar_arquivo'"));
        assert!(PONTE_SALVAR_JS.contains("nome: String(a.name"));
        assert!(PONTE_SALVAR_JS.contains("dadosBase64: String(a.dataBase64"));
        let codigo = include_str!("lib.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("o módulo de testes fica no fim do arquivo");
        assert!(codigo.contains("async fn salvar_arquivo<R: tauri::Runtime>("));
        assert!(codigo.contains("    nome: String,\n    dados_base64: String,"));
        // And it reaches the page through the injection that only the ShvIA hosts get.
        assert!(codigo.contains("pagina_js(),\n                                PONTE_SALVAR_JS"));
    }

    #[test]
    fn android_excludes_private_state_from_cloud_and_device_transfer() {
        let manifest = include_str!("../gen/android/app/src/main/AndroidManifest.xml");
        assert!(manifest.contains(r#"android:allowBackup="false""#));
        assert!(manifest.contains(r#"android:dataExtractionRules="@xml/data_extraction_rules""#));
        let rules = include_str!("../gen/android/app/src/main/res/xml/data_extraction_rules.xml");
        for section in ["cloud-backup", "device-transfer"] {
            let (_, after) = rules.split_once(&format!("<{section}>")).unwrap();
            let (body, _) = after.split_once(&format!("</{section}>")).unwrap();
            for domain in [
                "root", "file", "database", "sharedpref", "external", "device_root",
                "device_file", "device_database", "device_sharedpref",
            ] {
                let rule = format!(r#"<exclude domain="{domain}" path="." />"#);
                assert!(body.contains(&rule), "{domain} was missing from {section}");
            }
        }
    }

    /// What the Android manifest asks for, read from the file the build uses. Voice dictation and
    /// "attach a photo" reach the WebView's `onPermissionRequest`, which asks Android at run time —
    /// and Android drops the request when the permission is not declared. It was not (INTERNET
    /// only), so both did nothing on Android and nothing here noticed: the CI never compiles it.
    /// The two features are NOT `required`, or a device without a camera leaves the Play listing.
    #[test]
    fn o_manifesto_do_android_declara_microfone_e_camera_sem_exigi_los() {
        let manifesto = include_str!("../gen/android/app/src/main/AndroidManifest.xml");
        // Whole tags, not names: a permission inside an XML comment, or a `required="true"`, must
        // not satisfy this.
        let sem_comentarios = {
            let mut s = String::new();
            let mut resto = manifesto;
            while let Some(i) = resto.find("<!--") {
                s.push_str(&resto[..i]);
                match resto[i..].find("-->") {
                    Some(f) => resto = &resto[i + f + 3..],
                    None => break,
                }
            }
            s.push_str(resto);
            s
        };
        for permissao in ["INTERNET", "RECORD_AUDIO", "CAMERA"] {
            let tag = format!("<uses-permission android:name=\"android.permission.{permissao}\" />");
            assert!(sem_comentarios.contains(&tag), "{permissao} is not declared as a tag (a comment does not count)");
        }
        for recurso in ["microphone", "camera"] {
            let tag = format!(
                "<uses-feature android:name=\"android.hardware.{recurso}\" android:required=\"false\" />"
            );
            assert!(sem_comentarios.contains(&tag), "android.hardware.{recurso} must be declared, and not required");
        }
        assert!(
            !sem_comentarios.contains("android:required=\"true\""),
            "a required feature drops devices from the Play listing"
        );
    }

    /// The sole remote capability grants only ADR-005 and ADR-006 on main.
    /// Both native storage and the system dialog remain private to Rust.
    #[test]
    fn only_the_main_shvia_window_gets_export_and_scoped_drafts() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        let mut remotas = Vec::new();
        for entrada in std::fs::read_dir(&dir).expect("capabilities/") {
            let caminho = entrada.expect("entrada").path();
            let texto = std::fs::read_to_string(&caminho).expect("capability legível");
            let cap: serde_json::Value = serde_json::from_str(&texto).expect("capability em JSON");
            for p in cap["permissions"].as_array().expect("permissions") {
                let p = p.as_str().unwrap_or_default();
                assert!(
                    !p.starts_with("dialog:") && !p.starts_with("fs:") && !p.starts_with("shvia-drafts:"),
                    "{} grants {p} to a page",
                    caminho.display()
                );
            }
            if cap.get("remote").is_some() {
                remotas.push(cap);
            }
        }
        assert_eq!(remotas.len(), 1, "only one capability may reach remote pages");
        let cap = &remotas[0];
        assert_eq!(cap["identifier"], "servidor-shvia");
        let urls: Vec<&str> = cap["remote"]["urls"]
            .as_array()
            .expect("urls")
            .iter()
            .map(|u| u.as_str().unwrap_or_default())
            .collect();
        let esperadas: Vec<String> = SERVER_HOSTS.iter().map(|h| format!("https://{h}/*")).collect();
        assert_eq!(urls, esperadas, "the remote URLs drifted from SERVER_HOSTS");
        assert_eq!(cap["windows"], serde_json::json!(["main"]));
        assert_eq!(cap["permissions"], serde_json::json!(["allow-salvar-arquivo", "allow-mobile-draft"]));
    }

    /// GitHub's sign-in, consent and two-factor steps stay in the app, so the OAuth round
    /// trip comes back with the app's session.
    #[test]
    fn o_login_do_github_fica_no_app() {
        for u in [
            "https://github.com/login",
            "https://github.com/login?return_to=%2Flogin%2Foauth%2Fauthorize",
            "https://github.com/login/oauth/authorize?client_id=x&state=y",
            "https://github.com/session",
            "https://github.com/sessions/two-factor",
            "https://github.com/sessions/verified-device",
        ] {
            assert!(e_login_do_github(&url(u)), "{u} deveria ficar no app");
        }
    }

    /// The rest of github.com, and anything that only looks like it, stays external.
    #[test]
    fn o_resto_do_github_continua_externo() {
        for u in [
            "https://github.com/samirhvbr/shvia-web",
            "https://github.com/signup",
            "https://github.com/login-evil",
            "https://github.com/sessionsX",
            "http://github.com/login",
            "https://gist.github.com/login",
            "https://github.com.evil.com/login",
        ] {
            assert!(!e_login_do_github(&url(u)), "{u} deveria abrir fora");
        }
    }

    /// On iPhone the widgets and previews of an answer are asked about like any navigation (0.7.16). They stay, and get
    /// neither the shell's script nor the push token; no other address of that kind does.
    #[test]
    fn os_quadros_da_pagina_ficam_no_app_e_nao_recebem_a_casca() {
        for u in ["about:srcdoc", "about:blank"] {
            assert!(e_quadro_da_pagina(&url(u)), "{u} is a frame of the page");
            assert!(!is_internal(&url(u)) && !recebe_script_da_casca(&url(u)), "{u} is not the server");
        }
        for u in ["about:config", "data:text/html,oi", "blob:https://ai.shvia.org/x", "https://exemplo.com/"] {
            assert!(!e_quadro_da_pagina(&url(u)), "{u} should not stay");
        }
    }

    /// The shell's script (and the push token in it) goes to the ShvIA server only, never to
    /// the GitHub pages that now load inside the app, and never to the local shell.
    ///
    /// The helper alone proves nothing if `on_page_load` stops calling it, and a closure
    /// inside `run()` cannot be driven without a device. So this is a SOURCE check, declared
    /// as one: the injection branch must be guarded by the helper.
    ///
    /// Only the code ABOVE this module counts: the file as a whole always contains the
    /// strings below, in these very asserts, and a first version of this test passed with the
    /// guard removed for exactly that reason.
    #[test]
    fn a_injecao_e_a_navegacao_passam_pelos_filtros() {
        let codigo = include_str!("lib.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("o módulo de testes fica no fim do arquivo");
        assert!(codigo.contains("} else if recebe_script_da_casca(payload.url()) {"));
        assert!(codigo.contains("if is_internal(url) || e_login_do_github(url) || e_quadro_da_pagina(url) {"));
        // The push token's own delivery (iOS) goes through the same filter as the page load.
        assert!(codigo.contains("if w.url().is_ok_and(|u| recebe_script_da_casca(&u)) {"));
    }

    #[test]
    fn so_o_servidor_recebe_o_script_da_casca() {
        assert!(recebe_script_da_casca(&url("https://ai.shvia.org/chat")));
        assert!(recebe_script_da_casca(&url("https://ia.blue3.com.br/")));
        assert!(!recebe_script_da_casca(&url("https://github.com/login/oauth/authorize")));
        assert!(!recebe_script_da_casca(&url("http://ai.shvia.org/")));
        assert!(!recebe_script_da_casca(&url("tauri://localhost/index.html")));
    }

    fn url(u: &str) -> tauri::Url {
        u.parse().expect("url de teste válida")
    }

    /// The relock sends the webview to the local gate on each platform, carrying only the
    /// PATH and query of the page it was on. The fragment and the host stay behind.
    #[test]
    fn a_retrava_volta_so_pelo_caminho() {
        for casca in ["tauri://localhost/", "http://tauri.localhost/"] {
            let alvo = alvo_da_retrava(&url(casca), &url("https://ai.shvia.org/chat/42?modo=code#fim"))
                .expect("a página do servidor retrava");
            let alvo = url(&alvo);
            assert_eq!(alvo.scheme(), url(casca).scheme());
            assert_eq!(alvo.host_str(), url(casca).host_str());
            assert_eq!(alvo.path(), "/index.html");
            let pares: Vec<(String, String)> =
                alvo.query_pairs().map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
            assert_eq!(pares, vec![("relock".to_string(), "/chat/42?modo=code".to_string())]);
        }
    }

    /// Only a page of the ShvIA server relocks. The gate itself must not (it would loop),
    /// and neither must anything that is not the server.
    #[test]
    fn so_a_pagina_do_servidor_retrava() {
        let casca = url("tauri://localhost/");
        assert!(alvo_da_retrava(&casca, &url("tauri://localhost/index.html?relock=%2F")).is_none());
        assert!(alvo_da_retrava(&casca, &url("http://tauri.localhost/index.html")).is_none());
        assert!(alvo_da_retrava(&casca, &url("http://ai.shvia.org/chat")).is_none());
        assert!(alvo_da_retrava(&casca, &url("https://mem.shvia.org/")).is_none());
        assert!(alvo_da_retrava(&casca, &url("https://ai.shvia.org.evil.com/")).is_none());
        assert!(alvo_da_retrava(&casca, &url("https://ia.blue3.com.br/x")).is_some());
    }

    /// The relock goes through the page script when it is there, and straight to the lock when the page is still loading. The
    /// target is a string literal in both. What the script decides is exercised by `npm run prova:pagina`.
    #[test]
    fn o_js_da_retrava_leva_o_alvo_como_texto_com_e_sem_o_script() {
        let js = retrava_js("tauri://localhost/index.html?relock=%2Fchat");
        assert!(js.contains("c.trancar(\"tauri://localhost/index.html?relock=%2Fchat\")"));
        assert!(js.contains(":location.replace(\"tauri://localhost/index.html?relock=%2Fchat\")"));
        assert!(pagina_js().starts_with("(// What the shell adds") && pagina_js().ends_with(")(false);"));
    }

    /// Swift and Rust agree on the pending tap, including time already spent
    /// waiting for the APNs channel. A source check. Swift needs Xcode.
    #[test]
    fn a_cold_launch_keeps_the_route_and_its_age() {
        let swift = include_str!("../../plugins/tauri-plugin-shvia-push/ios/Sources/ShviaPushPlugin.swift");
        for term in ["pendingRoutes", "pendingRoutes.count == 8", "\"ageMs\"", "UUID(uuidString:"] {
            assert!(swift.contains(term), "{term}");
        }
    }

    /// The button of the notice calls our server and no other, and the names both sides use are the ones ShvIA web sends
    /// (`App\\Services\\Push\\ApprovalNotice`). A SOURCE check: Swift compiles only on a Mac.
    #[test]
    fn o_botao_do_aviso_fala_com_o_servidor_do_app() {
        let swift = include_str!("../../plugins/tauri-plugin-shvia-push/ios/Sources/ShviaPushPlugin.swift");
        assert!(swift.contains(&format!("server = \"https://{}\"", super::SERVER_HOST)));
        for nome in ["\"SHVIA_APPROVAL\"", "userInfo[\"deny\"]", "userInfo[\"route\"]", "path.hasPrefix(\"/push/aprovacao/\")", ".authenticationRequired"] {
            assert!(swift.contains(nome), "{nome}");
        }
    }

    /// The button of a notice wakes a closed app with no screen, so no web view, and `load` never runs. Whoever answers for the
    /// notices is set when the plugin is created, and the end of a tap is told on the main thread. A SOURCE check, as above.
    #[test]
    fn quem_responde_pelos_avisos_existe_antes_da_tela() {
        let swift = include_str!("../../plugins/tauri-plugin-shvia-push/ios/Sources/ShviaPushPlugin.swift");
        let (_, criado) = swift.split_once("override init() {").expect("the plugin has an init");
        let (criado, tela) = criado.split_once("override func load(webview: WKWebView) {").expect("and a load, after it");
        for passo in ["ShviaPushPlugin.shared = self", "center.delegate = self", "center.setNotificationCategories("] {
            assert!(criado.contains(passo) && !tela.contains(passo), "{passo}");
        }
        assert_eq!(swift.matches("completionHandler()").count(), 1);
        assert!(swift.contains("let done = { DispatchQueue.main.async { completionHandler() } }"));
    }

    /// Host-only source checks for the iOS wiring. Permission transitions run separately.
    #[test]
    fn returning_to_focus_checks_notification_settings_without_a_prompt() {
        let rust = include_str!("lib.rs").split("#[cfg(test)]").next().unwrap();
        let swift = include_str!("../../plugins/tauri-plugin-shvia-push/ios/Sources/ShviaPushPlugin.swift");
        let on_focus = rust.split_once("tauri::WindowEvent::Focused(true) => {").unwrap().1;
        assert!(on_focus.split_once("=> {}").unwrap().0.contains("check_push(janela.app_handle(), PushTrigger::Focus)"));
        assert_eq!(swift.matches(".requestAuthorization(").count(), 1);
        let refresh = swift.split_once("func readPermission(").unwrap().1;
        assert!(refresh.contains(".getNotificationSettings"));
        assert!(!refresh.contains(".requestAuthorization("));
        assert!(refresh.contains(".denied") && refresh.contains(".authorized"));
        assert!(swift.contains("registerForRemoteNotifications()"));
        assert_eq!(rust.matches("request_permission()").count(), 1);
        assert!(rust.contains("check_push(webview.app_handle(), PushTrigger::Load)"));
        let callback = rust.split_once("webview.eval_with_callback(script, move |eligible|").unwrap().1;
        let (_, guarded) = callback.split_once("if eligible != \"true\"").unwrap();
        assert!(guarded.contains("permission.lock().unwrap().begin(trigger)"));
        assert!(guarded.contains("handle.shvia_push().read_permission(register)"));
    }

    /// A SOURCE check, declared as one: these arms compile only for a phone. Leaving covers, coming back relocks, and being
    /// active again uncovers. Without the last, the control center would leave the page covered.
    #[test]
    fn a_janela_cobre_retrava_e_descobre() {
        let codigo = include_str!("lib.rs").split("#[cfg(test)]").next().expect("source above the tests");
        for braco in [
            "tauri::WindowEvent::Suspended => cobrir(janela.app_handle()),",
            "tauri::WindowEvent::Resumed => retravar(janela.app_handle()),",
            "tauri::WindowEvent::Focused(true) => {",
            "na_pagina(janela.app_handle(), \"descobrir()\");",
            "offer_approval_taps(janela.app_handle());",
        ] {
            assert!(codigo.contains(braco), "{braco}");
        }
        // The Kotlin callback sets the latch before Wry can emit the resume.
        let activity = include_str!("../gen/android/app/src/main/java/cloud/blue3/shvia/MainActivity.kt");
        assert!(activity.contains("setPickerReturn(picker.consume(SystemClock.elapsedRealtime()))\n    super.onResume()"));
        assert!(codigo.contains("Java_cloud_blue3_shvia_MainActivity_setPickerReturn"));
        assert!(codigo.contains("PICKER_RETURN.swap(false, Ordering::SeqCst)"));
    }

    fn internal(url: &str) -> bool {
        is_internal(&url.parse().expect("url de teste válida"))
    }

    /// A casca empacotada tem URL diferente por plataforma. Se qualquer uma
    /// deixar de ser interna, a navegação inicial é bloqueada e o app fica preso
    /// no splash — sem sintoma em `tauri dev` (que usa devUrl).
    #[test]
    fn casca_local_e_interna() {
        assert!(internal("tauri://localhost/index.html"));
        assert!(internal("http://tauri.localhost/index.html"));
        assert!(internal("http://localhost:1420/"));
    }

    /// Dual-host da migração (26/07): as três faces do servidor entram, e o dia
    /// em que o legado sair é só tirar a linha dele de SERVER_HOSTS.
    #[test]
    fn as_tres_faces_do_servidor_sao_internas() {
        assert!(internal("https://ai.shvia.org/chat"));
        assert!(internal("https://ia.shvia.org/chat"));
        assert!(internal("https://ia.blue3.com.br/chat"));
        assert!(!internal("http://ai.shvia.org/chat")); // servidor só em https
    }

    /// Fim do curinga: o ápex shvia.org é a LANDING (outro IP) e subdomínio
    /// qualquer de blue3.com.br não é o ShvIA. Nada disso carrega dentro do app.
    ///
    /// `mem.shvia.org` (ai-memory, mesmo IP do ápex) é o caso REAL, não
    /// hipotético: subdomínio nosso, legítimo, no ar, servindo wiki escrita por
    /// agentes. É o que o curinga deixaria entrar sem ninguém decidir nada.
    #[test]
    fn outras_origens_sao_externas() {
        assert!(!internal("https://shvia.org/"));
        assert!(!internal("https://www.shvia.org/"));
        assert!(!internal("https://mem.shvia.org/"));
        assert!(!internal("https://evil.shvia.org/"));
        assert!(!internal("https://blue3.com.br/"));
        assert!(!internal("https://evil.blue3.com.br/"));
        assert!(!internal("https://ai.shvia.org.evil.com/"));
        assert!(!internal("file:///etc/passwd"));
    }
    /// `AGENTS.md` e `CLAUDE.md` são o mesmo texto abaixo do H1 — achado F-21.
    ///
    /// Os dois arquivos JÁ exigiam isso, por escrito, de si mesmos. E os dois violavam:
    /// no DESKTOP o comentário HTML do topo, no MOBILE o blockquote "Leia também". Não por
    /// desleixo — o bloco que divergia era exatamente o que dizia *"este arquivo é espelho
    /// do outro"*, e escrito em 1ª pessoa ele **não pode** ser idêntico nos dois. A regra
    /// era impossível de cumprir, o que é a razão pela qual instrução sem guarda apodrece:
    /// ninguém percebe que está pedindo o impossível.
    ///
    /// O ponteiro foi reescrito na 3ª pessoa (nomeia os dois arquivos, não "este"), e agora
    /// a régua vale de verdade. Um `diff` de uma linha, que roda a cada `cargo test`.
    #[test]
    fn agents_e_claude_sao_espelho() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // Nos dois repos Tauri o Cargo.toml vive em `src-tauri/`; no CODE, na raiz.
        let base = if raiz.join("../AGENTS.md").exists() { raiz.join("..") } else { raiz.to_path_buf() };
        let ler = |n: &str| {
            let p = base.join(n);
            let t = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} ilegível: {e}", p.display()));
            // Fora o H1 (a única linha que PODE diferir: cada arquivo tem seu título).
            t.lines().skip(1).collect::<Vec<_>>().join("\n")
        };
        let agents = ler("AGENTS.md");
        let claude = ler("CLAUDE.md");
        assert!(agents.len() > 500, "AGENTS.md tem {} bytes abaixo do H1 — a régua estaria medindo o vazio", agents.len());
        if agents != claude {
            let a: Vec<&str> = agents.lines().collect();
            let c: Vec<&str> = claude.lines().collect();
            let primeira = (0..a.len().max(c.len()))
                .find(|&i| a.get(i) != c.get(i))
                .map(|i| format!("linha {} abaixo do H1:\n    AGENTS.md: {:?}\n    CLAUDE.md: {:?}",
                    i + 2, a.get(i).unwrap_or(&"<fim>"), c.get(i).unwrap_or(&"<fim>")))
                .unwrap_or_default();
            panic!("AGENTS.md e CLAUDE.md divergem abaixo do H1 — {primeira}");
        }
    }

    /// Toda `uses:` do CI está pinada por SHA de commit — achado F-09.
    ///
    /// Tag de GitHub Action é **ponteiro móvel**: `actions/checkout@v4` roda o que o dono
    /// do repositório publicar amanhã sob aquela tag, com as permissões deste workflow e
    /// acesso ao token do job. Não é hipótese remota — é o vetor de `tj-actions/changed-files`
    /// (03/2025), em que uma tag movida passou a vazar segredos de milhares de repositórios.
    ///
    /// A régua persegue a causa, não o sintoma: o defeito não é "esta action está solta", é
    /// **uma action nova entrar sem pin**. Por isso ela varre o diretório inteiro e não uma
    /// lista — um workflow novo já nasce medido.
    ///
    /// O comentário `# vX.Y.Z` ao lado do SHA não é enfeite: sem ele, subir o pin vira
    /// arqueologia. A régua exige os dois.
    #[test]
    fn toda_action_do_ci_esta_pinada_por_sha() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
        let mut vistos = 0usize;
        let mut soltas: Vec<String> = Vec::new();

        let entradas = std::fs::read_dir(&dir).expect("o repositório tem .github/workflows");
        for e in entradas.flatten() {
            let caminho = e.path();
            let ext = caminho.extension().and_then(|x| x.to_str()).unwrap_or("");
            if ext != "yml" && ext != "yaml" {
                continue;
            }
            let arquivo = caminho.file_name().unwrap().to_string_lossy().to_string();
            let texto = std::fs::read_to_string(&caminho).expect("workflow legível");
            for (n, linha) in texto.lines().enumerate() {
                let corte = linha.trim_start();
                // Só `uses:` de action; `uses:` dentro de comentário não conta.
                if corte.starts_with('#') {
                    continue;
                }
                let Some(resto) = corte.strip_prefix("- uses:").or_else(|| corte.strip_prefix("uses:")) else {
                    continue;
                };
                let referencia = resto.trim().split('#').next().unwrap_or("").trim();
                // `uses:` local (`./algo`) e de container (`docker://`) não têm SHA a pinar.
                if referencia.starts_with('.') || referencia.starts_with("docker://") {
                    continue;
                }
                vistos += 1;
                let sha = referencia.rsplit('@').next().unwrap_or("");
                let pinada = sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit());
                // O comentário que diz QUAL versão o SHA é.
                let tem_nota = linha.contains('#');
                if !pinada || !tem_nota {
                    let porque = if pinada { "sem o comentário dizendo a versão" } else { "não é SHA de 40 hex" };
                    soltas.push(format!("{arquivo}:{}  {referencia}  ({porque})", n + 1));
                }
            }
        }

        assert!(vistos > 0, "nenhuma `uses:` encontrada — a régua estaria medindo o vazio");
        assert!(
            soltas.is_empty(),
            "action(s) do CI sem pin por SHA (+ comentário da versão):\n  {}\n\
             Resolva a tag com:\n  \
             gh api repos/<dono>/<repo>/git/ref/tags/<tag> --jq '.object.sha'",
            soltas.join("\n  ")
        );
    }

    /// Todo `.md` de `docs/` é alcançável por link a partir do índice — achado D-DOC-10.
    ///
    /// Documento órfão não é doc velha: é doc que **ninguém sabe que existe**. O
    /// `docs/loja-ficha.md` do MOBILE é a ficha do App Store Connect pronta para colar, com
    /// os limites de caracteres da Apple anotados — escrita em 04/08 e nunca linkada, num
    /// repo cuja submissão está pendente. O custo de um órfão não é o arquivo; é alguém
    /// reescrever o que já estava pronto.
    ///
    /// A régua não julga se a doc está atualizada — julga se dá para CHEGAR nela. Um `.md`
    /// novo em `docs/` deixa o `cargo test` vermelho até alguém decidir onde ele entra no
    /// índice, que é a decisão que ninguém toma quando o arquivo simplesmente aparece.
    /// The Android resources compile. aapt2 refuses the whole resource set when an XML comment
    /// holds a double dash, and the theme comments did ("mesmo --bg") from 0.2.2 to 0.7.1: the
    /// APK build failed at `mergeDebugResources`, and nothing noticed because CI does not build
    /// Android. This reads the resource files instead of waiting for a Gradle run.
    #[test]
    fn nenhum_comentario_xml_do_android_tem_traco_duplo() {
        fn anda(d: &std::path::Path, lidos: &mut usize, achados: &mut Vec<String>) {
            for e in std::fs::read_dir(d).expect("pasta de recursos").flatten() {
                let p = e.path();
                if p.is_dir() {
                    anda(&p, lidos, achados);
                } else if p.extension().is_some_and(|x| x == "xml") {
                    *lidos += 1;
                    let texto = std::fs::read_to_string(&p).expect("xml legível");
                    for trecho in texto.split("<!--").skip(1) {
                        let comentario = trecho.split("-->").next().unwrap_or_default();
                        if comentario.contains("--") {
                            achados.push(p.display().to_string());
                        }
                    }
                }
            }
        }
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gen/android/app/src/main/res");
        let (mut lidos, mut achados) = (0, Vec::new());
        anda(&raiz, &mut lidos, &mut achados);
        assert!(lidos > 0, "no XML read under {}: the check measured nothing", raiz.display());
        assert!(achados.is_empty(), "XML comments with a double dash (aapt2 refuses them): {achados:?}");
    }

    #[test]
    fn todo_doc_e_alcancavel() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let base = if raiz.join("../docs").is_dir() { raiz.join("..") } else { raiz.to_path_buf() };
        let docs = base.join("docs");
        if !docs.is_dir() {
            return; // repo sem `docs/` não tem o que medir
        }

        // Os arquivos que podem CONTER links para os docs: tudo que é índice aqui.
        let mut indice = String::new();
        for n in ["README.md", "README_br.md", "docs/README.md", "CLAUDE.md", "AGENTS.md"] {
            if let Ok(t) = std::fs::read_to_string(base.join(n)) {
                indice.push_str(&t);
            }
        }
        // E os próprios docs linkam entre si — um doc alcançado por outro doc conta.
        let mut arquivos: Vec<std::path::PathBuf> = Vec::new();
        fn anda(d: &std::path::Path, saida: &mut Vec<std::path::PathBuf>) {
            if let Ok(e) = std::fs::read_dir(d) {
                for x in e.flatten() {
                    let p = x.path();
                    if p.is_dir() {
                        anda(&p, saida);
                    } else if p.extension().and_then(|s| s.to_str()) == Some("md") {
                        saida.push(p);
                    }
                }
            }
        }
        anda(&docs, &mut arquivos);
        for f in &arquivos {
            if let Ok(t) = std::fs::read_to_string(f) {
                indice.push_str(&t);
            }
        }

        let orfaos: Vec<String> = arquivos
            .iter()
            .filter_map(|f| {
                let rel = f.strip_prefix(&base).ok()?.to_string_lossy().to_string();
                let nome = f.file_name()?.to_string_lossy().to_string();
                // `docs/README.md` é o índice: ele não precisa ser linkado por ninguém.
                if rel == "docs/README.md" {
                    return None;
                }
                // Alcançável se alguém escreve um LINK markdown que termine no caminho ou
                // no nome do arquivo — `](docs/x.md)`, `](x.md)`, `](../docs/x.md)`.
                let alvo_a = format!("]({rel})");
                let alvo_b = format!("]({nome})");
                let alvo_c = format!("/{nome})");
                let visto = indice.contains(&alvo_a) || indice.contains(&alvo_b) || indice.contains(&alvo_c);
                (!visto).then_some(rel)
            })
            .collect();

        assert!(!arquivos.is_empty(), "docs/ vazio — a régua estaria medindo o vazio");
        assert!(
            orfaos.is_empty(),
            "documento(s) em docs/ sem NENHUM link apontando para eles:\n  {}\n\
             Um .md que ninguém alcança é trabalho que alguém vai refazer. Linke no índice \
             (README.md ou docs/README.md) ou apague.",
            orfaos.join("\n  ")
        );
    }

    /// The four iOS usage/compliance keys are in BOTH `project.yml` and the generated
    /// `Info.plist` — the regression 0.6.8 shipped and nothing measured for 26 days.
    ///
    /// `NSFaceIDUsageDescription` is the sharp one: without it iOS **terminates the
    /// process** on the first `evaluatePolicy` call, which in this app is the "Ativar
    /// Face ID" button of the first run — the first screen an Apple reviewer sees. The
    /// other three cost less but cost every time: no mic/camera description and the
    /// WebView's attachment paths die, no `ITSAppUsesNonExemptEncryption` and the export
    /// compliance question comes back on EVERY App Store Connect upload.
    ///
    /// Why it checks two files instead of one: `project.yml` is the source XcodeGen
    /// generates from, and the generated `Info.plist` is the `INFOPLIST_FILE` the target
    /// actually bundles. Keys in the yml alone are absent until somebody regenerates;
    /// keys in the plist alone die at the next `tauri ios init` — which is exactly how
    /// `aps-environment` was lost on 04/08. The pair has to hold, so the ruler measures
    /// the pair. `src-tauri/Info.ios.plist` is deliberately NOT accepted as proof: it is
    /// the file 31/07 proved `ios init` does not merge.
    #[test]
    fn as_quatro_chaves_do_ios_estao_nas_duas_fontes() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        const CHAVES: [&str; 4] = [
            "NSMicrophoneUsageDescription",
            "NSCameraUsageDescription",
            "NSFaceIDUsageDescription",
            "ITSAppUsesNonExemptEncryption",
        ];
        // gen/apple is generated and gitignored in a fresh clone of some checkouts; a
        // ruler that silently passes when the file is missing measures nothing, so an
        // absent gen/apple skips loudly rather than green.
        let fontes = [
            raiz.join("gen/apple/project.yml"),
            raiz.join("gen/apple/shvia-mobile_iOS/Info.plist"),
        ];
        if fontes.iter().any(|f| !f.exists()) {
            eprintln!("gen/apple ausente — régua pulada (rode `tauri ios init` no Mac)");
            return;
        }
        let mut faltando: Vec<String> = Vec::new();
        for f in &fontes {
            let t = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{} ilegível: {e}", f.display()));
            for c in CHAVES {
                if !t.contains(c) {
                    faltando.push(format!("{c} em {}", f.display()));
                }
            }
        }
        assert!(
            faltando.is_empty(),
            "chave(s) de uso/conformidade do iOS ausente(s):\n  {}\n\
             Sem NSFaceIDUsageDescription o iOS ENCERRA o app no primeiro Face ID. \
             As quatro moram no bloco `info: properties:` do project.yml (fonte do \
             XcodeGen) E no Info.plist gerado (o que vai pro bundle).",
            faltando.join("\n  ")
        );
    }

    /// iOS 27 kills an app built with its SDK that adopts no scene lifecycle: the first scene
    /// the system creates trips `UIApplicationEvaluateRuntimeIssueForNoSceneLifecycleAdoption`
    /// and the process dies with SIGTRAP 0.2 s after launch (TestFlight 0.7.6, iPhone 17 Pro Max,
    /// iOS 27.0.1, 12/10/2026). Nothing in the tree noticed: the CI compiles no iOS, and the
    /// simulator runtime here is 26.5, where the same check only warns. tao turns its scene mode
    /// on when `UIApplicationSceneManifest` exists, and `TaoSceneDelegate` is the delegate it
    /// registers, so the pair has to be in the two files the build reads. Comments do not
    /// count: a key that only appears in an explanation is not declared.
    #[test]
    fn o_ios_declara_o_manifesto_de_cenas_nas_duas_fontes() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let fontes = [
            raiz.join("gen/apple/project.yml"),
            raiz.join("gen/apple/shvia-mobile_iOS/Info.plist"),
        ];
        if fontes.iter().any(|f| !f.exists()) {
            eprintln!("gen/apple ausente — régua pulada (rode `tauri ios init` no Mac)");
            return;
        }
        let sem_comentarios = |t: &str| -> String {
            let mut s = String::new();
            let mut resto = t;
            while let Some(i) = resto.find("<!--") {
                s.push_str(&resto[..i]);
                match resto[i..].find("-->") {
                    Some(f) => resto = &resto[i + f + 3..],
                    None => break,
                }
            }
            s.push_str(resto);
            s.lines()
                .filter(|l| !l.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let mut faltando: Vec<String> = Vec::new();
        for f in &fontes {
            let t = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{} ilegível: {e}", f.display()));
            let t = sem_comentarios(&t);
            for c in ["UIApplicationSceneManifest", "TaoSceneDelegate"] {
                if !t.contains(c) {
                    faltando.push(format!("{c} em {}", f.display()));
                }
            }
        }
        assert!(
            faltando.is_empty(),
            "manifesto de cenas do iOS ausente:\n  {}\n\
             Sem ele o iOS 27 derruba o app ao criar a primeira cena. Mora no bloco \
             `info: properties:` do project.yml E no Info.plist gerado.",
            faltando.join("\n  ")
        );
    }
}

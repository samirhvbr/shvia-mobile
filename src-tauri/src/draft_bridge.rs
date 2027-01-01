//! Only an active Chat document can redeem a grant. Existing writes can finish during suspension.
use crate::drafts::{Book, Reply, Request, Result, Storage};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, Runtime, WebviewWindow};
use tauri_plugin_shvia_drafts::DraftsExt;
use uuid::Uuid;

pub(super) fn marker() -> String {
    let sites = super::SERVER_HOSTS
        .iter()
        .map(|host| format!("location.origin==='https://{host}'"))
        .collect::<Vec<_>>()
        .join("||");
    format!("if(window.top===window&&location.pathname==='/chat'&&({sites}))window.__shviaDraftsVersion=1;")
}

#[derive(Default)]
pub(super) struct State {
    document: Mutex<String>,
    suspended: AtomicBool,
    book: Mutex<Book>,
}

impl State {
    pub(super) fn navigate(&self) {
        if let Ok(mut id) = self.document.lock() {
            id.clear();
        }
    }

    pub(super) fn cover(&self, suspended: bool) {
        self.suspended.store(suspended, Ordering::SeqCst);
    }

    pub(super) fn script(&self, url: &tauri::Url) -> Option<String> {
        let origin = crate::drafts::chat_origin(url)?;
        let id = Uuid::new_v4().to_string();
        self.document.lock().ok()?.clone_from(&id);
        let script = include_str!("draft_bridge.js");
        Some(format!("({script})({origin:?},{id:?});"))
    }

    fn check(&self, id: &str) -> Result<()> {
        if id.is_empty() || *self.document.lock().map_err(|_| "unavailable")? != id {
            return Err("expired");
        }
        Ok(())
    }
}

struct Device<'a, R: Runtime>(&'a tauri::AppHandle<R>);
impl<R: Runtime> Storage for Device<'_, R> {
    fn read(&self, account: &str) -> Result<Option<String>> {
        self.0.drafts().read(account).map_err(|_| "unavailable")
    }
    fn write(&self, account: &str, data: &str) -> Result<()> {
        self.0
            .drafts()
            .write(account, data)
            .map_err(|_| "unavailable")
    }
    fn remove(&self, account: &str) -> Result<()> {
        self.0.drafts().remove(account).map_err(|_| "unavailable")
    }
}

#[tauri::command]
pub(super) async fn mobile_draft<R: Runtime>(
    window: WebviewWindow<R>,
    request: Request,
    document_id: String,
) -> Result<Reply> {
    if window.label() != "main" {
        return Err("expired");
    }
    let url = window.url().map_err(|_| "expired")?;
    let origin = crate::drafts::chat_origin(&url).ok_or("expired")?;
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<State>();
        state.check(&document_id)?;
        let opening = matches!(request, Request::Open { .. } | Request::Pending { .. });
        if opening && state.suspended.load(Ordering::SeqCst) {
            return Err("expired");
        }
        let grant = request.exchange(|ticket| {
            app.drafts()
                .redeem(&origin, ticket)
                .map_err(|_| "unavailable")
        })?;
        let mut book = state.book.lock().map_err(|_| "unavailable")?;
        state.check(&document_id)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "unavailable")?
            .as_millis() as u64;
        let result = book.apply(request, grant, &origin, &document_id, now, &Device(&app))?;
        state.check(&document_id)?;
        if opening && state.suspended.load(Ordering::SeqCst) {
            return Err("expired");
        }
        Ok(result)
    })
    .await
    .map_err(|_| "unavailable")?
}

//! The Web page supplies an expiring server ticket, never a vault key or a file path.
//! All mutations in one process share the same lock and one authenticated atomic file per account.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use uuid::Uuid;

const DAY: u64 = 86_400_000;
const LEASE: Duration = Duration::from_secs(300);
const LIMIT: usize = 32;
const TEXT_LIMIT: usize = 64 * 1024;
pub(super) type Result<T> = std::result::Result<T, &'static str>;

pub(super) fn chat_origin(url: &tauri::Url) -> Option<String> {
    (super::recebe_script_da_casca(url)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/chat")
        .then(|| url.origin().ascii_serialization())
}

pub(super) trait Storage {
    fn read(&self, account: &str) -> Result<Option<String>>;
    fn write(&self, account: &str, data: &str) -> Result<()>;
    fn remove(&self, account: &str) -> Result<()>;
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Draft {
    text: String,
    #[serde(default)]
    has_files: bool,
    request_id: Option<String>,
    sent_at: Option<u64>,
}

impl Draft {
    fn validate(&self) -> Result<()> {
        if self.text.trim().is_empty() || self.text.len() > TEXT_LIMIT {
            return Err("limit");
        }
        match (&self.request_id, self.sent_at) {
            (None, None) => Ok(()),
            (Some(id), Some(sent)) if sent > 0 && id.len() == 36 && Uuid::parse_str(id).is_ok() => {
                Ok(())
            }
            _ => Err("unavailable"),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Request {
    Open {
        ticket: String,
        owner: String,
    },
    Enable {
        handle: String,
    },
    Disable {
        handle: String,
    },
    Clear {
        handle: String,
    },
    Write {
        handle: String,
        revision: Option<String>,
        draft: Draft,
    },
    Remove {
        handle: String,
        revision: Option<String>,
    },
    Move {
        handle: String,
        revision: Option<String>,
        target: String,
    },
    Forget {
        handle: Option<String>,
        ticket: Option<String>,
        owner: Option<String>,
    },
    Logout {
        owner: String,
        ticket: Option<String>,
    },
}

#[derive(Serialize)]
pub(super) struct Reply {
    handle: String,
    enabled: bool,
    revision: Option<String>,
    draft: Option<Draft>,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Grant {
    owner: String,
    account: String,
    scope: String,
}

fn hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit())
}

// Network access takes place before acquiring the vault lock. A grant never contains text.
impl Request {
    pub(super) fn exchange(
        &self,
        redeem: impl FnOnce(&str) -> Result<String>,
    ) -> Result<Option<Grant>> {
        let (ticket, owner) = match self {
            Self::Open { ticket, owner }
            | Self::Logout {
                ticket: Some(ticket),
                owner,
            }
            | Self::Forget {
                ticket: Some(ticket),
                owner: Some(owner),
                handle: None,
            } => (ticket, owner),
            Self::Forget {
                handle: Some(_),
                ticket: None,
                owner: None,
            } => return Ok(None),
            Self::Forget { .. } => return Err("expired"),
            _ => return Ok(None),
        };
        if !hex(ticket) || owner.parse::<u64>().unwrap_or_default() == 0 {
            return Err("expired");
        }
        let grant: Grant = serde_json::from_str(&redeem(ticket)?).map_err(|_| "expired")?;
        if &grant.owner != owner || !hex(&grant.account) || !hex(&grant.scope) {
            return Err("expired");
        }
        Ok(Some(grant))
    }
}

#[derive(Serialize, Deserialize)]
struct Entry {
    saved: u64,
    revision: String,
    draft: Draft,
}

#[derive(Serialize, Deserialize, Default)]
struct Vault {
    entries: HashMap<String, Entry>,
}

impl Vault {
    fn save(&self, storage: &impl Storage, account: &str) -> Result<()> {
        let data = serde_json::to_string(self).map_err(|_| "unavailable")?;
        if data.len() > 4 * 1024 * 1024 {
            return Err("limit");
        }
        storage.write(account, &data)
    }

    fn load(storage: &impl Storage, account: &str, now: u64) -> Result<Option<Self>> {
        let Some(raw) = storage.read(account)? else {
            return Ok(None);
        };
        let mut vault: Self = serde_json::from_str(&raw).map_err(|_| "unavailable")?;
        let len = vault.entries.len();
        // Fail closed on clock rollback. Reading and moving never renew retention.
        vault
            .entries
            .retain(|_, entry| now.checked_sub(entry.saved).is_some_and(|age| age < DAY));
        if len != vault.entries.len() {
            vault.save(storage, account)?;
        }
        Ok(Some(vault))
    }
}

#[derive(Clone)]
struct Permit {
    grant: Grant,
    document: String,
    origin: String,
    issued: Instant,
}

#[derive(Default)]
pub(super) struct Book {
    permits: HashMap<String, Permit>,
    last: HashMap<String, Grant>,
}

impl Book {
    pub(super) fn apply(
        &mut self,
        request: Request,
        grant: Option<Grant>,
        origin: &str,
        document: &str,
        now: u64,
        storage: &impl Storage,
    ) -> Result<Reply> {
        use Request::*;
        self.permits.retain(|_, p| {
            p.document == document && p.origin == origin && p.issued.elapsed() < LEASE
        });
        let mut handle = String::new();
        let mut current = match &request {
            Open { .. } | Forget { handle: None, .. } => grant.ok_or("expired")?,
            Logout { owner, .. } => grant
                .or_else(|| self.last.get(origin).cloned())
                .filter(|g| &g.owner == owner)
                .ok_or("expired")?,
            Enable { handle: h }
            | Disable { handle: h }
            | Clear { handle: h }
            | Write { handle: h, .. }
            | Remove { handle: h, .. }
            | Move { handle: h, .. }
            | Forget {
                handle: Some(h), ..
            } => {
                handle = h.clone();
                self.permits.get(h).ok_or("expired")?.grant.clone()
            }
        };
        let account = current.account.clone();
        if matches!(request, Logout { .. } | Disable { .. }) {
            // Removal works without decrypting an unreadable vault.
            self.permits.retain(|_, p| p.grant.account != account);
            self.last.remove(origin);
            storage.remove(&account)?;
            return Ok(Reply {
                handle: String::new(),
                enabled: false,
                revision: None,
                draft: None,
            });
        }
        let mut vault = Vault::load(storage, &account, now)?;
        let mut dirty = false;
        match request {
            Open { .. } => {
                if self.permits.len() >= 128 {
                    let oldest = self
                        .permits
                        .iter()
                        .min_by_key(|(_, p)| p.issued)
                        .map(|(id, _)| id.clone());
                    if let Some(id) = oldest {
                        self.permits.remove(&id);
                    }
                }
                self.permits.retain(|_, p| p.grant.account == account);
                self.last.insert(origin.to_owned(), current.clone());
                handle = Uuid::new_v4().to_string();
                self.permits.insert(
                    handle.clone(),
                    Permit {
                        grant: current.clone(),
                        document: document.into(),
                        origin: origin.into(),
                        issued: Instant::now(),
                    },
                );
            }
            Enable { .. } => {
                if vault.is_none() {
                    vault = Some(Vault::default());
                    dirty = true;
                }
            }
            Clear { .. } => {
                if let Some(v) = vault.as_mut() {
                    v.entries.clear();
                    dirty = true;
                }
                self.permits.retain(|key, _| key == &handle);
            }
            Forget { .. } => {
                if let Some(v) = vault.as_mut() {
                    dirty = v.entries.remove(&current.scope).is_some();
                }
                self.permits.retain(|_, p| p.grant.scope != current.scope);
            }
            Write { ref revision, .. }
            | Remove { ref revision, .. }
            | Move { ref revision, .. } => {
                let v = vault.as_mut().ok_or("disabled")?;
                if v.entries.get(&current.scope).map(|e| &e.revision) != revision.as_ref() {
                    return Err("conflict");
                }
                match request {
                    Write { draft, .. } => {
                        draft.validate()?;
                        if revision.is_none() && v.entries.len() >= LIMIT {
                            return Err("limit");
                        }
                        v.entries.insert(
                            current.scope.clone(),
                            Entry {
                                saved: now,
                                revision: Uuid::new_v4().to_string(),
                                draft,
                            },
                        );
                    }
                    Move { target, .. } => {
                        let to = self.permits.get(&target).ok_or("expired")?.grant.clone();
                        if to.account != account || to.owner != current.owner {
                            return Err("expired");
                        }
                        if v.entries.contains_key(&to.scope) {
                            return Err("conflict");
                        }
                        let mut entry = v.entries.remove(&current.scope).ok_or("conflict")?;
                        entry.revision = Uuid::new_v4().to_string();
                        v.entries.insert(to.scope.clone(), entry);
                        self.permits.retain(|_, p| p.grant.scope != current.scope);
                        handle = target;
                        current = to;
                    }
                    Remove { .. } => {
                        v.entries.remove(&current.scope);
                        self.permits
                            .retain(|key, p| key == &handle || p.grant.scope != current.scope);
                    }
                    _ => unreachable!(),
                }
                dirty = true;
            }
            Logout { .. } | Disable { .. } => unreachable!(),
        }
        if dirty {
            vault.as_ref().ok_or("disabled")?.save(storage, &account)?;
        }
        let entry = vault.as_ref().and_then(|v| v.entries.get(&current.scope));
        Ok(Reply {
            handle,
            enabled: vault.is_some(),
            revision: entry.map(|e| e.revision.clone()),
            draft: entry.map(|e| e.draft.clone()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    const SITE: &str = "https://ai.shvia.org";
    const START: u64 = 1_800_000_000_000;
    #[derive(Default)]
    struct Fake {
        files: RefCell<HashMap<String, String>>,
        locked: Cell<bool>,
        full: Cell<bool>,
    }

    impl Storage for Fake {
        fn read(&self, key: &str) -> Result<Option<String>> {
            if self.locked.get() {
                return Err("unavailable");
            }
            Ok(self.files.borrow().get(key).cloned())
        }
        fn write(&self, key: &str, data: &str) -> Result<()> {
            if self.full.get() {
                return Err("unavailable");
            }
            self.files.borrow_mut().insert(key.into(), data.into());
            Ok(())
        }
        fn remove(&self, key: &str) -> Result<()> {
            self.files.borrow_mut().remove(key);
            Ok(())
        }
    }

    #[derive(Default)]
    struct Client {
        book: Book,
        storage: Fake,
    }

    impl Client {
        fn open(&mut self, owner: u64, slot: u64, now: u64) -> Result<Reply> {
            let op = Request::Open {
                ticket: "a".repeat(64),
                owner: owner.to_string(),
            };
            let grant = op.exchange(|_|Ok(json!({
                "owner":owner.to_string(),"account":format!("{owner:064x}"),"scope":format!("{slot:064x}")
            }).to_string()))?;
            self.book.apply(op, grant, SITE, "doc", now, &self.storage)
        }
        fn call(&mut self, json: serde_json::Value) -> Result<Reply> {
            let op = serde_json::from_value::<Request>(json).unwrap();
            let grant = op.exchange(|_| panic!())?;
            self.book
                .apply(op, grant, SITE, "doc", START, &self.storage)
        }
        fn enable(&mut self) -> String {
            let page = self.open(1, 1, START).unwrap();
            let result = self
                .call(json!({"op":"enable","handle":page.handle}))
                .unwrap();
            assert!(result.enabled);
            result.handle
        }
        fn write(&mut self, handle: &str, revision: Option<&str>, text: &str) -> Result<Reply> {
            self.call(json!({"op":"write","handle":handle,"revision":revision,"draft":{"text":text,"hasFiles":true,"requestId":null,"sentAt":null}}))
        }
    }

    #[test]
    fn main_chat_only_and_fresh_scope_proof() {
        for url in [
            "https://github.com/chat",
            "https://ai.shvia.org/login",
            "https://ai.shvia.org:8443/chat",
            "http://ai.shvia.org/chat",
            "https://a@ai.shvia.org/chat",
        ] {
            assert!(chat_origin(&tauri::Url::parse(url).unwrap()).is_none());
        }
        assert_eq!(
            chat_origin(&tauri::Url::parse("https://ai.shvia.org/chat?test").unwrap()).unwrap(),
            SITE
        );
        let req = Request::Open {
            ticket: "a".repeat(64),
            owner: "1".into(),
        };
        assert!(req
            .exchange(|_| Ok(
                json!({"owner":"2","account":"b".repeat(64),"scope":"d".repeat(64)}).to_string()
            ))
            .is_err());
        assert!(req.exchange(|_| Ok("{}".into())).is_err());
        assert!(req.exchange(|_| Err("unavailable")).is_err());
        let bad = Request::Open {
            ticket: "abc".into(),
            owner: "1".into(),
        };
        assert!(bad.exchange(|_| panic!()).is_err());
    }

    #[test]
    fn no_opt_in_no_file_and_no_injected_attachments() {
        let mut c = Client::default();
        let page = c.open(1, 1, START).unwrap();
        assert!(!page.enabled);
        assert_eq!(c.write(&page.handle, None, "a").err(), Some("disabled"));
        assert!(c.storage.files.borrow().is_empty());
        for draft in [
            json!({"text":"a","files":["image.jpg"]}),
            json!({"text":"b","bytes":"foo"}),
            json!({"text":"b","anonymous":true}),
        ] {
            assert!(serde_json::from_value::<Request>(
                json!({"op":"write","handle":"1","revision":null,"draft":draft})
            )
            .is_err());
        }
        assert!(serde_json::from_value::<Request>(
            json!({"op":"open","ticket":"x","owner":"1","account":"file"})
        )
        .is_err());
    }

    #[test]
    fn late_receipts_do_not_remove_newer_text_or_other_conversations() {
        let mut c = Client::default();
        let h = c.enable();
        let r = c.write(&h, None, "first").unwrap().revision.unwrap();
        let r2 = c.write(&h, Some(&r), "second").unwrap().revision.unwrap();
        assert_ne!(r, r2);
        assert_eq!(
            c.call(json!({"op":"remove","handle":h,"revision":r})).err(),
            Some("conflict")
        );
        assert_eq!(c.write(&h, Some(&r), "late").err(), Some("conflict"));
        assert!(c.open(1, 2, START).unwrap().draft.is_none());
        c.book = Book::default();
        let restored = c.open(1, 1, START + 10).unwrap().draft.unwrap();
        assert_eq!(restored.text, "second");
        assert!(restored.has_files);
        assert!(c.open(2, 1, START + 10).unwrap().draft.is_none());
        assert_eq!(c.write(&h, None, "late").err(), Some("expired"));
    }

    #[test]
    fn move_is_atomic_without_overwriting_or_renewing_retention() {
        let mut c = Client::default();
        let h = c.enable();
        let r = c.write(&h, None, "unfinished").unwrap().revision.unwrap();
        let dst = c.open(1, 2, START).unwrap().handle;
        let local = c.write(&dst, None, "other").unwrap().revision.unwrap();
        let mv = json!({"op":"move","handle":h,"revision":r,"target":dst});
        assert_eq!(c.call(mv.clone()).err(), Some("conflict"));
        c.call(json!({"op":"remove","handle":dst,"revision":local}))
            .unwrap();
        let moved = c.call(mv).unwrap();
        assert_eq!(moved.handle, dst);
        assert_ne!(moved.revision.unwrap(), r);
        assert!(c.open(1, 1, START).unwrap().draft.is_none());
        assert_eq!(
            c.open(1, 2, START + DAY - 1).unwrap().draft.unwrap().text,
            "unfinished"
        );
        assert!(c.open(1, 2, START + DAY).unwrap().draft.is_none());
        assert!(c
            .storage
            .files
            .borrow()
            .values()
            .all(|data| !data.contains("unfinished")));
    }

    #[test]
    fn a_full_disk_failed_unlock_or_interruption_never_destroys_the_previous_revision() {
        let mut c = Client::default();
        let h = c.enable();
        let r = c.write(&h, None, "kept").unwrap().revision.unwrap();
        c.storage.full.set(true);
        assert_eq!(c.write(&h, Some(&r), "lost").err(), Some("unavailable"));
        c.storage.locked.set(true);
        assert_eq!(c.open(1, 1, START).err(), Some("unavailable"));
        c.storage.locked.set(false);
        c.storage.full.set(false);
        assert_eq!(c.open(1, 1, START).unwrap().draft.unwrap().text, "kept");
        assert!(c.open(1, 1, START - 1).unwrap().draft.is_none());
    }

    #[test]
    fn signed_out_disabled_and_cleared_are_distinct() {
        let mut c = Client::default();
        let h = c.enable();
        c.write(&h, None, "one").unwrap();
        let other = c.open(1, 2, START).unwrap().handle;
        c.write(&other, None, "two").unwrap();
        c.call(json!({"op":"forget","handle":other})).unwrap();
        assert!(c.open(1, 2, START).unwrap().draft.is_none());
        assert!(c.open(1, 1, START).unwrap().draft.is_some());
        let cleared = c.call(json!({"op":"clear","handle":h})).unwrap();
        assert!(cleared.enabled && cleared.draft.is_none());
        c.write(&h, None, "three").unwrap();
        assert_eq!(
            c.call(json!({"op":"logout","owner":"2"})).err(),
            Some("expired")
        );
        c.book.permits.clear();
        c.call(json!({"op":"logout","owner":"1"})).unwrap();
        assert!(c.storage.files.borrow().is_empty());
        let h = c.enable();
        c.storage.locked.set(true);
        assert!(!c.call(json!({"op":"disable","handle":h})).unwrap().enabled);
        assert!(c.storage.files.borrow().is_empty());
    }

    #[test]
    fn each_document_and_server_needs_its_own_lease() {
        let mut c = Client::default();
        for (site, doc) in [("https://ia.shvia.org", "doc"), (SITE, "next")] {
            let handle = c.enable();
            assert_eq!(
                c.book
                    .apply(
                        Request::Clear { handle },
                        None,
                        site,
                        doc,
                        START,
                        &c.storage
                    )
                    .err(),
                Some("expired")
            );
        }
        let handle = c.enable();
        c.book.permits.get_mut(&handle).unwrap().issued -= LEASE;
        assert_eq!(c.write(&handle, None, "new").err(), Some("expired"));
    }

    #[test]
    fn limits_are_bytes_and_entries_and_an_uncertain_send_keeps_its_id() {
        let mut c = Client::default();
        let h = c.enable();
        assert_eq!(
            c.write(&h, None, &"🚀".repeat(TEXT_LIMIT / 4 + 1)).err(),
            Some("limit")
        );
        let id = Uuid::new_v4().to_string();
        c.call(json!({"op":"write","handle":h,"revision":null,
        "draft":{"text":"unsure","hasFiles":false,"requestId":id,"sentAt":START}}))
            .unwrap();
        for slot in 2..=LIMIT + 1 {
            let next = c.open(1, slot as u64, START).unwrap().handle;
            let result = c.write(&next, None, "a");
            if slot > LIMIT {
                assert_eq!(result.err(), Some("limit"));
            } else {
                assert!(result.is_ok());
            }
        }
        let draft = c.open(1, 1, START + 1).unwrap().draft.unwrap();
        assert_eq!(draft.request_id, Some(id));
        assert_eq!(draft.sent_at, Some(START));
    }
}

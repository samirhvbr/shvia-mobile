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
    fn validate(&self, slot: Slot) -> Result<()> {
        if self.text.trim().is_empty() || self.text.len() > TEXT_LIMIT {
            return Err("limit");
        }
        match (&self.request_id, self.sent_at) {
            (None, None) if slot == Slot::Editor => Ok(()),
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
    Pending {
        handle: String,
    },
    Queue {
        handle: String,
    },
    QueueWrite {
        handle: String,
        id: String,
        revision: Option<String>,
        draft: Draft,
    },
    QueueRemove {
        handle: String,
        id: String,
        revision: String,
    },
    QueueMove {
        handle: String,
        target: String,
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
    PrepareForget {
        ticket: String,
        owner: String,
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

#[derive(Serialize, Default)]
pub(super) struct Reply {
    handle: String,
    enabled: bool,
    revision: Option<String>,
    draft: Option<Draft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    queue: Option<Vec<Question>>,
    #[serde(rename = "followsRequestId", skip_serializing_if = "Option::is_none")]
    follows_request_id: Option<String>,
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
    fn returns_queue(&self) -> bool {
        matches!(
            self,
            Self::Queue { .. }
                | Self::QueueWrite { .. }
                | Self::QueueRemove { .. }
                | Self::QueueMove { .. }
        )
    }

    pub(super) fn requires_focus(&self) -> bool {
        // Even a queue mutation replies with all questions for the authorized scope.
        self.returns_queue()
            || matches!(
                self,
                Self::Open { .. } | Self::Pending { .. } | Self::PrepareForget { .. }
            )
    }

    pub(super) fn exchange(
        &self,
        redeem: impl FnOnce(&str) -> Result<String>,
    ) -> Result<Option<Grant>> {
        let (ticket, owner) = match self {
            Self::Open { ticket, owner }
            | Self::PrepareForget { ticket, owner }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follows_request_id: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Question {
    id: String,
    revision: String,
    draft: Draft,
}

#[derive(Serialize, Deserialize)]
struct Queued {
    saved: u64,
    question: Question,
}

#[derive(Serialize, Deserialize, Default)]
struct Vault {
    entries: HashMap<String, Entry>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    queues: HashMap<String, Vec<Queued>>,
}

impl Vault {
    fn pending_id(&self, scope: &str) -> Option<&String> {
        self.entries
            .get(&Slot::Pending.key(scope))?
            .draft
            .request_id
            .as_ref()
    }

    fn len(&self) -> usize {
        self.entries.len() + self.queues.values().map(Vec::len).sum::<usize>()
    }

    fn write_question(
        &mut self,
        scope: &str,
        id: String,
        revision: Option<String>,
        draft: Draft,
        now: u64,
    ) -> Result<()> {
        draft.validate(Slot::Editor)?;
        if id.len() != 36
            || Uuid::parse_str(&id).is_err()
            || draft
                .request_id
                .as_ref()
                .is_some_and(|request| request != &id)
        {
            return Err("unavailable");
        }
        let previous = self
            .queues
            .get_mut(scope)
            .and_then(|q| q.iter_mut().find(|item| item.question.id == id));
        if previous.as_ref().map(|item| &item.question.revision) != revision.as_ref() {
            return Err("conflict");
        }
        let question = Question {
            id,
            revision: Uuid::new_v4().to_string(),
            draft,
        };
        if let Some(item) = previous {
            // Delivery metadata alone must not renew the text's lifetime.
            if item.question.draft.text != question.draft.text {
                item.saved = now;
            }
            item.question = question;
        } else {
            if self.len() >= LIMIT {
                return Err("limit");
            }
            self.queues
                .entry(scope.to_owned())
                .or_default()
                .push(Queued {
                    saved: now,
                    question,
                });
        }
        Ok(())
    }

    fn remove_question(&mut self, scope: &str, id: &str, revision: &str) -> Result<()> {
        let queue = self.queues.get_mut(scope).ok_or("conflict")?;
        let index = queue
            .iter()
            .position(|item| item.question.id == id && item.question.revision == revision)
            .ok_or("conflict")?;
        queue.remove(index);
        if queue.is_empty() {
            self.queues.remove(scope);
        }
        Ok(())
    }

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
        let len = vault.len();
        // Fail closed on clock rollback. Reading and moving never renew retention.
        let current = |saved| now.checked_sub(saved).is_some_and(|age| age < DAY);
        vault.entries.retain(|_, entry| current(entry.saved));
        vault.queues.retain(|_, queue| {
            queue.retain(|item| current(item.saved));
            !queue.is_empty()
        });
        if len != vault.len() {
            vault.save(storage, account)?;
        }
        Ok(Some(vault))
    }
}

// Preserve the original editor key for existing vaults. A server scope is
// always hexadecimal, so it cannot alias the pending send for any scope.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Editor,
    Pending,
}

impl Slot {
    fn key(self, scope: &str) -> String {
        match self {
            Self::Editor => scope.to_owned(),
            Self::Pending => format!("pending:{scope}"),
        }
    }
}

#[derive(Clone)]
struct Permit {
    grant: Grant,
    // An authorization prepared for deletion cannot access either text slot.
    slot: Option<Slot>,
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
    fn move_target(&self, target: &str, source: &Grant) -> Result<Grant> {
        let permit = self
            .permits
            .get(target)
            .filter(|p| {
                p.slot == Some(Slot::Editor)
                    && p.grant.account == source.account
                    && p.grant.owner == source.owner
            })
            .ok_or("expired")?;
        if permit.grant.scope == source.scope {
            return Err("conflict");
        }
        Ok(permit.grant.clone())
    }

    fn issue(&mut self, permit: Permit, preserve: Option<&str>) -> String {
        if self.permits.len() >= 128 {
            let oldest = self
                .permits
                .iter()
                .filter(|(id, _)| Some(id.as_str()) != preserve)
                .min_by_key(|(_, p)| p.issued)
                .map(|(id, _)| id.clone());
            if let Some(id) = oldest {
                self.permits.remove(&id);
            }
        }
        let handle = Uuid::new_v4().to_string();
        self.permits.insert(handle.clone(), permit);
        handle
    }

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
        let mut slot = Slot::Editor;
        let returns_queue = request.returns_queue();
        let mut current = match &request {
            Open { .. } | PrepareForget { .. } | Forget { handle: None, .. } => {
                grant.ok_or("expired")?
            }
            Logout { owner, .. } => grant
                .or_else(|| self.last.get(origin).cloned())
                .filter(|g| &g.owner == owner)
                .ok_or("expired")?,
            Pending { handle: h }
            | Queue { handle: h }
            | QueueWrite { handle: h, .. }
            | QueueRemove { handle: h, .. }
            | QueueMove { handle: h, .. }
            | Enable { handle: h }
            | Disable { handle: h }
            | Clear { handle: h }
            | Write { handle: h, .. }
            | Remove { handle: h, .. }
            | Move { handle: h, .. }
            | Forget {
                handle: Some(h), ..
            } => {
                let permit = self.permits.get(h).ok_or("expired")?;
                match permit.slot {
                    Some(Slot::Editor) => {}
                    Some(Slot::Pending) if matches!(request, Write { .. } | Remove { .. }) => {
                        slot = Slot::Pending
                    }
                    None if matches!(request, Forget { .. }) => {}
                    _ => return Err("expired"),
                }
                handle = h.clone();
                permit.grant.clone()
            }
        };
        let account = current.account.clone();
        if matches!(request, Logout { .. } | Disable { .. }) {
            // Removal works without decrypting an unreadable vault.
            self.permits.retain(|_, p| p.grant.account != account);
            self.last.remove(origin);
            storage.remove(&account)?;
            return Ok(Reply::default());
        }
        // A prepared sidebar deletion must not read the vault or grant logout authority.
        let deletion = matches!(request, PrepareForget { .. });
        let mut vault = if deletion {
            None
        } else {
            Vault::load(storage, &account, now)?
        };
        if matches!(request, Open { .. } | PrepareForget { .. }) {
            self.permits.retain(|_, p| p.grant.account == account);
            handle = self.issue(
                Permit {
                    grant: current.clone(),
                    slot: (!deletion).then_some(Slot::Editor),
                    document: document.into(),
                    origin: origin.into(),
                    issued: Instant::now(),
                },
                None,
            );
            if deletion {
                return Ok(Reply {
                    handle,
                    ..Reply::default()
                });
            }
            self.last.insert(origin.to_owned(), current.clone());
        }
        let mut dirty = false;
        match request {
            Open { .. } | Queue { .. } => {}
            Pending { .. } => {
                // Clone the original issue time, even after a slow storage read.
                let mut permit = self.permits.get(&handle).ok_or("expired")?.clone();
                if permit.issued.elapsed() >= LEASE {
                    return Err("expired");
                }
                slot = Slot::Pending;
                permit.slot = Some(slot);
                handle = self.issue(permit, Some(&handle));
            }
            QueueWrite {
                id,
                revision,
                draft,
                ..
            } => {
                let v = vault.as_mut().ok_or("disabled")?;
                v.write_question(&current.scope, id, revision, draft, now)?;
                dirty = true;
            }
            QueueRemove { id, revision, .. } => {
                let v = vault.as_mut().ok_or("disabled")?;
                v.remove_question(&current.scope, &id, &revision)?;
                dirty = true;
            }
            QueueMove { target, .. } => {
                let v = vault.as_mut().ok_or("disabled")?;
                let to = self.move_target(&target, &current)?;
                if v.queues.contains_key(&to.scope) {
                    return Err("conflict");
                }
                // The editor may migrate next with the same source handle.
                if let Some(queue) = v.queues.remove(&current.scope) {
                    v.queues.insert(to.scope.clone(), queue);
                    dirty = true;
                }
                handle = target;
                current = to;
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
                    v.queues.clear();
                    dirty = true;
                }
                self.permits.retain(|key, _| key == &handle);
            }
            Forget { .. } => {
                if let Some(v) = vault.as_mut() {
                    let count = v.len();
                    v.entries.remove(&current.scope);
                    v.entries.remove(&Slot::Pending.key(&current.scope));
                    v.queues.remove(&current.scope);
                    if v.len() != count {
                        v.save(storage, &account)?;
                    }
                }
                self.permits
                    .retain(|_, p| p.grant.account != account || p.grant.scope != current.scope);
                return Ok(Reply {
                    enabled: vault.is_some(),
                    ..Reply::default()
                });
            }
            Write { ref revision, .. }
            | Remove { ref revision, .. }
            | Move { ref revision, .. } => {
                let v = vault.as_mut().ok_or("disabled")?;
                let key = slot.key(&current.scope);
                if v.entries.get(&key).map(|e| &e.revision) != revision.as_ref() {
                    return Err("conflict");
                }
                match request {
                    Write { draft, .. } => {
                        draft.validate(slot)?;
                        if revision.is_none() && v.len() >= LIMIT {
                            return Err("limit");
                        }
                        // The write order distinguishes a follow-up from an earlier comparison,
                        // even when both writes have the same clock timestamp.
                        let follows_request_id =
                            if slot == Slot::Editor && draft.request_id.is_none() {
                                v.pending_id(&current.scope).cloned()
                            } else {
                                None
                            };
                        v.entries.insert(
                            key,
                            Entry {
                                saved: now,
                                revision: Uuid::new_v4().to_string(),
                                draft,
                                follows_request_id,
                            },
                        );
                    }
                    Move { target, .. } => {
                        let to = self.move_target(&target, &current)?;
                        if v.entries.contains_key(&to.scope) {
                            return Err("conflict");
                        }
                        let mut entry = v.entries.remove(&current.scope).ok_or("conflict")?;
                        entry.revision = Uuid::new_v4().to_string();
                        entry.follows_request_id = None;
                        v.entries.insert(to.scope.clone(), entry);
                        self.permits
                            .retain(|_, p| p.slot != Some(slot) || p.grant.scope != current.scope);
                        handle = target;
                        current = to;
                    }
                    Remove { .. } => {
                        v.entries.remove(&key);
                        self.permits.retain(|id, p| {
                            id == &handle || p.slot != Some(slot) || p.grant.scope != current.scope
                        });
                    }
                    _ => unreachable!(),
                }
                dirty = true;
            }
            Logout { .. } | Disable { .. } | PrepareForget { .. } => unreachable!(),
        }
        if dirty {
            vault.as_ref().ok_or("disabled")?.save(storage, &account)?;
        }
        let mut reply = Reply {
            handle,
            enabled: vault.is_some(),
            ..Reply::default()
        };
        if returns_queue {
            reply.queue = Some(
                vault
                    .and_then(|mut v| v.queues.remove(&current.scope))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|q| q.question)
                    .collect(),
            );
        } else if let Some(entry) = vault
            .as_mut()
            .and_then(|v| v.entries.remove(&slot.key(&current.scope)))
        {
            reply.follows_request_id = entry
                .follows_request_id
                .filter(|id| vault.as_ref().and_then(|v| v.pending_id(&current.scope)) == Some(id));
            reply.revision = Some(entry.revision);
            reply.draft = Some(entry.draft);
        }
        Ok(reply)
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
            self.call_at(json, START)
        }
        fn call_at(&mut self, json: serde_json::Value, now: u64) -> Result<Reply> {
            let op = serde_json::from_value::<Request>(json).unwrap();
            let grant = op.exchange(|_| panic!())?;
            self.book.apply(op, grant, SITE, "doc", now, &self.storage)
        }
        fn pending(&mut self, main: &str) -> Result<Reply> {
            self.call(json!({"op":"pending","handle":main}))
        }
        fn record_send(&mut self, handle: &str, id: &str, now: u64) -> Result<Reply> {
            self.call_at(
                json!({"op":"write","handle":handle,"revision":null,
                "draft":{"text":"sent text","requestId":id,"sentAt":now}}),
                now,
            )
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
        fn enqueue(
            &mut self,
            handle: &str,
            id: &str,
            text: &str,
            now: u64,
        ) -> Result<serde_json::Value> {
            self.call_at(
                json!({"op":"queueWrite","handle":handle,"id":id,"revision":null,
                "draft":{"text":text,"hasFiles":false,"requestId":null,"sentAt":null}}),
                now,
            )
            .map(|r| json!(r)["queue"].take())
        }
        fn queue(&mut self, handle: &str, now: u64) -> Result<serde_json::Value> {
            self.call_at(json!({"op":"queue","handle":handle}), now)
                .map(|r| {
                    assert!(r.draft.is_none() && r.revision.is_none());
                    json!(r)["queue"].take()
                })
        }
        fn prepare_forget(&mut self, slot: u64) -> Result<Reply> {
            let op: Request = serde_json::from_value(json!({"op":"prepareForget",
                "owner":"1","ticket":"f".repeat(64)}))
            .unwrap();
            let grant = op.exchange(|_| {
                Ok(json!({"owner":"1","account":format!("{:064x}",1),
                "scope":format!("{slot:064x}")})
                .to_string())
            })?;
            self.book
                .apply(op, grant, SITE, "doc", START, &self.storage)
        }
    }

    #[test]
    fn suspension_blocks_new_handles_and_every_response_with_queue_text() {
        let handle = "scope";
        let id = Uuid::new_v4().to_string();
        for op in [
            json!({"op":"open","owner":"1","ticket":"ticket"}),
            json!({"op":"prepareForget","owner":"1","ticket":"ticket"}),
            json!({"op":"pending","handle":handle}),
            json!({"op":"queue","handle":handle}),
            json!({"op":"queueWrite","handle":handle,"id":id,"draft":{"text":"a"}}),
            json!({"op":"queueRemove","handle":handle,"id":id,"revision":"rev"}),
            json!({"op":"queueMove","handle":handle,"target":"new"}),
        ] {
            assert!(serde_json::from_value::<Request>(op)
                .unwrap()
                .requires_focus());
        }
        for op in [
            json!({"op":"write","handle":handle,"draft":{"text":"a"}}),
            json!({"op":"forget","handle":handle}),
            json!({"op":"logout","owner":"1"}),
        ] {
            assert!(!serde_json::from_value::<Request>(op)
                .unwrap()
                .requires_focus());
        }
    }

    #[test]
    fn queued_questions_survive_restart_and_receipts_only_remove_the_matching_revision() {
        let mut c = Client::default();
        let h = c.enable();
        let a = Uuid::new_v4().to_string();
        let b = Uuid::new_v4().to_string();
        c.write(&h, None, "editing").unwrap();
        let pending = c.pending(&h).unwrap().handle;
        c.record_send(&pending, &Uuid::new_v4().to_string(), START)
            .unwrap();
        let first = c.enqueue(&h, &a, "first", START).unwrap();
        let both = c.enqueue(&h, &b, "second", START).unwrap();
        assert_eq!(both[0], first[0]);
        assert_eq!(both[1]["id"], b);
        assert_eq!(
            c.enqueue(&h, &a, "duplicate", START).err(),
            Some("conflict")
        );
        let update = json!({"op":"queueWrite","handle":h,"id":a,"revision":first[0]["revision"],
            "draft":{"text":"first","requestId":a,"sentAt":START}});
        let sent = json!(c.call(update.clone()).unwrap())["queue"].take();
        assert_eq!(sent[0]["draft"]["requestId"], a);
        assert_ne!(sent[0]["revision"], first[0]["revision"]);
        assert_eq!(sent[1], both[1]);
        assert_eq!(c.call(update).err(), Some("conflict"));
        c.book = Book::default();
        let page = c.open(1, 1, START).unwrap();
        assert_eq!(page.draft.unwrap().text, "editing");
        assert!(c.pending(&page.handle).unwrap().draft.is_some());
        assert_eq!(c.queue(&page.handle, START).unwrap(), sent);
        assert_eq!(
            c.call(json!({"op":"queueRemove","handle":page.handle,"id":a,
            "revision":first[0]["revision"]}))
                .err(),
            Some("conflict")
        );
        let remove = json!({"op":"queueRemove","handle":page.handle,"id":a,
            "revision":sent[0]["revision"]});
        assert_eq!(
            json!(c.call(remove.clone()).unwrap())["queue"],
            json!([both[1]])
        );
        assert_eq!(c.call(remove).err(), Some("conflict"));
        assert_eq!(c.queue(&page.handle, START).unwrap(), json!([both[1]]));
    }

    #[test]
    fn preparing_to_forget_never_reveals_or_changes_another_editor() {
        let mut c = Client::default();
        let h = c.enable();
        let other = c.open(1, 2, START).unwrap().handle;
        c.write(&h, None, "active").unwrap();
        c.write(&other, None, "sidebar").unwrap();
        c.storage.locked.set(true);
        let prepared = c.prepare_forget(2).unwrap();
        c.storage.locked.set(false);
        assert!(prepared.revision.is_none() && prepared.draft.is_none());
        assert!(json!(prepared).get("queue").is_none());
        let forget = prepared.handle;
        for op in ["pending", "enable", "disable", "clear", "queue", "remove"] {
            assert_eq!(
                c.call(json!({"op":op,"handle":forget})).err(),
                Some("expired")
            );
        }
        assert_eq!(c.write(&forget, None, "attempt").err(), Some("expired"));
        for (source, target) in [(&h, &forget), (&forget, &h)] {
            assert_eq!(
                c.call(json!({"op":"queueMove","handle":source,"target":target}))
                    .err(),
                Some("expired")
            );
        }
        assert_eq!(c.open(1, 2, START).unwrap().draft.unwrap().text, "sidebar");
        let request = json!({"op":"forget","handle":forget});
        c.storage.full.set(true);
        assert_eq!(c.call(request.clone()).err(), Some("unavailable"));
        c.storage.full.set(false);
        c.call(request.clone()).unwrap();
        assert_eq!(c.call(request).err(), Some("expired"));
        assert_eq!(c.pending(&other).err(), Some("expired"));
        assert!(c.open(1, 2, START).unwrap().draft.is_none());
        assert_eq!(c.open(1, 1, START).unwrap().draft.unwrap().text, "active");
    }

    #[test]
    fn queue_uses_opt_in_editor_grants_and_text_only_with_its_own_delivery_id() {
        let mut c = Client::default();
        let h = c.open(1, 1, START).unwrap().handle;
        let id = Uuid::new_v4().to_string();
        assert_eq!(c.queue(&h, START).unwrap(), json!([]));
        assert_eq!(c.enqueue(&h, &id, "text", START).err(), Some("disabled"));
        assert!(c.storage.files.borrow().is_empty());
        let h = c.enable();
        assert_eq!(
            c.enqueue(&h, "bad", "text", START).err(),
            Some("unavailable")
        );
        assert_eq!(
            c.enqueue(&h, &id, &"x".repeat(TEXT_LIMIT + 1), START).err(),
            Some("limit")
        );
        let pending = c.pending(&h).unwrap().handle;
        assert_eq!(c.queue(&pending, START).err(), Some("expired"));
        let write = |draft| json!({"op":"queueWrite","handle":h,"id":id,"draft":draft});
        for invalid in [
            json!({"text":"a","files":["name"]}),
            json!({"text":"a","bytes":"payload"}),
            json!({"text":"a","anonymous":true}),
        ] {
            assert!(serde_json::from_value::<Request>(write(invalid)).is_err());
        }
        for invalid in [
            json!({"text":"a","requestId":Uuid::new_v4().to_string(),"sentAt":START}),
            json!({"text":"a","requestId":id}),
            json!({"text":"a","sentAt":START}),
        ] {
            assert_eq!(c.call(write(invalid)).err(), Some("unavailable"));
        }
        c.enqueue(&h, &id, "text", START).unwrap();
        let other = c.open(1, 2, START).unwrap().handle;
        assert_eq!(c.queue(&other, START).unwrap(), json!([]));
        let stranger = c.open(2, 1, START).unwrap().handle;
        assert_eq!(c.queue(&stranger, START).unwrap(), json!([]));
        assert_eq!(c.queue(&h, START).err(), Some("expired"));
    }

    #[test]
    fn queue_shares_capacity_with_legacy_entries_and_expires_one_question_at_a_time() {
        let mut c = Client::default();
        let h = c.enable();
        c.write(&h, None, "editor").unwrap();
        let pending = c.pending(&h).unwrap().handle;
        c.record_send(&pending, &Uuid::new_v4().to_string(), START)
            .unwrap();
        assert!(c
            .storage
            .files
            .borrow()
            .values()
            .all(|vault| !vault.contains("queues")));
        let first = Uuid::new_v4().to_string();
        let initial = c.enqueue(&h, &first, "first", START).unwrap();
        let other = c.open(1, 2, START).unwrap().handle;
        for _ in 3..LIMIT {
            c.enqueue(&h, &Uuid::new_v4().to_string(), "other", START + 1)
                .unwrap();
        }
        let id = Uuid::new_v4().to_string();
        assert_eq!(
            c.enqueue(&other, &id, "extra", START + 1).err(),
            Some("limit")
        );
        assert_eq!(c.record_send(&other, &id, START + 1).err(), Some("limit"));
        c.call_at(
            json!({"op":"queueWrite","handle":h,"id":first,"revision":initial[0]["revision"],
            "draft":{"text":"first","requestId":first,"sentAt":START+2}}),
            START + 2,
        )
        .unwrap();
        assert_eq!(
            c.queue(&h, START + DAY).unwrap().as_array().unwrap().len(),
            LIMIT - 3
        );
        assert_eq!(c.queue(&h, START + DAY + 1).unwrap(), json!([]));
        c.enqueue(&h, &id, "discard on rollback", START + DAY + 2)
            .unwrap();
        assert_eq!(c.queue(&h, START).unwrap(), json!([]));
    }

    #[test]
    fn queue_move_preserves_order_revisions_other_slots_and_original_expiration() {
        let mut c = Client::default();
        let h = c.enable();
        let editor = c.write(&h, None, "editor").unwrap();
        let target = c.open(1, 2, START).unwrap().handle;
        let occupied = c.open(1, 3, START).unwrap().handle;
        let pending = c.pending(&target).unwrap().handle;
        c.record_send(&pending, &Uuid::new_v4().to_string(), START)
            .unwrap();
        c.enqueue(&occupied, &Uuid::new_v4().to_string(), "leave alone", START)
            .unwrap();
        c.enqueue(&h, &Uuid::new_v4().to_string(), "one", START)
            .unwrap();
        let questions = c
            .enqueue(&h, &Uuid::new_v4().to_string(), "two", START + 1)
            .unwrap();
        let mv = |to: &str| json!({"op":"queueMove","handle":h,"target":to});
        assert_eq!(c.call_at(mv(&occupied), START + 2).err(), Some("conflict"));
        assert_eq!(c.call_at(mv(&pending), START + 2).err(), Some("expired"));
        assert_eq!(c.call_at(mv(&h), START + 2).err(), Some("conflict"));
        c.storage.full.set(true);
        assert_eq!(c.call_at(mv(&target), START + 2).err(), Some("unavailable"));
        c.storage.full.set(false);
        assert_eq!(c.queue(&h, START + 2).unwrap(), questions);
        assert_eq!(c.queue(&target, START + 2).unwrap(), json!([]));
        let moved = c.call_at(mv(&target), START + 2).unwrap();
        assert_eq!(moved.handle, target);
        assert_eq!(json!(moved)["queue"], questions);
        assert_eq!(c.queue(&h, START + 2).unwrap(), json!([]));
        c.call_at(
            json!({"op":"move","handle":h,"revision":editor.revision,"target":target}),
            START + 2,
        )
        .unwrap();
        assert_eq!(
            c.open(1, 2, START + 2).unwrap().draft.unwrap().text,
            "editor"
        );
        assert!(c
            .call_at(json!({"op":"pending","handle":target}), START + 2)
            .unwrap()
            .draft
            .is_some());
        assert_eq!(
            c.queue(&target, START + DAY).unwrap(),
            json!([questions[1]])
        );
        assert_eq!(c.queue(&target, START + DAY + 1).unwrap(), json!([]));
    }

    #[test]
    fn deletion_lease_expires_and_successful_cleanup_always_removes_matching_queues() {
        for action in ["forget", "clear", "disable", "logout"] {
            let mut c = Client::default();
            let h = c.enable();
            let other = c.open(1, 2, START).unwrap().handle;
            let id = Uuid::new_v4().to_string();
            c.enqueue(&h, &id, "active", START).unwrap();
            let sidebar = c.enqueue(&other, &id, "sidebar", START).unwrap();
            let expired = c.prepare_forget(2).unwrap().handle;
            c.book.permits.get_mut(&expired).unwrap().issued -= LEASE;
            assert_eq!(
                c.call(json!({"op":"forget","handle":expired})).err(),
                Some("expired")
            );
            assert_eq!(c.queue(&other, START).unwrap(), sidebar);
            let prepared = c.prepare_forget(2).unwrap().handle;
            let forget = json!({"op":"forget","handle":prepared});
            let operation = match action {
                "forget" => forget.clone(),
                "logout" => json!({"op":action,"owner":"1"}),
                _ => json!({"op":action,"handle":h}),
            };
            c.call(operation).unwrap();
            assert_eq!(c.call(forget).err(), Some("expired"));
            assert_eq!(c.queue(&other, START).err(), Some("expired"));
            let fresh = c.open(1, 2, START).unwrap();
            assert_eq!(fresh.enabled, matches!(action, "clear" | "forget"));
            assert_eq!(c.queue(&fresh.handle, START).unwrap(), json!([]));
            let active = c.open(1, 1, START).unwrap().handle;
            assert_eq!(
                c.queue(&active, START).unwrap().as_array().unwrap().len(),
                usize::from(action == "forget")
            );
        }
    }

    #[test]
    fn only_a_subsequent_editor_write_follows_the_pending_request_after_restart() {
        let mut c = Client::default();
        let h = c.enable();
        let before = c.write(&h, None, "prior comparison").unwrap();
        let id = Uuid::new_v4().to_string();
        let pending = c.pending(&h).unwrap().handle;
        let send = c.record_send(&pending, &id, START).unwrap();
        assert!(json!(send).get("followsRequestId").is_none());
        assert!(json!(c.open(1, 1, START).unwrap())
            .get("followsRequestId")
            .is_none());
        let after = c
            .write(&h, before.revision.as_deref(), "follow-up")
            .unwrap();
        assert_eq!(json!(after)["followsRequestId"], id);
        c.book = Book::default();
        let source = c.open(1, 1, START).unwrap();
        assert_eq!(json!(source)["followsRequestId"], id);
        assert_eq!(source.revision, after.revision);
        let target = c.open(1, 91, START).unwrap().handle;
        let other = c.write(&target, None, "keep this").unwrap();
        assert!(json!(other).get("followsRequestId").is_none());
        let mv =
            json!({"op":"move","handle":source.handle,"revision":after.revision,"target":target});
        assert_eq!(c.call(mv.clone()).err(), Some("conflict"));
        assert_eq!(json!(c.open(1, 1, START).unwrap())["followsRequestId"], id);
        c.call(json!({"op":"remove","handle":target,"revision":other.revision}))
            .unwrap();
        let moved = c.call_at(mv, START + 1).unwrap();
        assert!(json!(moved).get("followsRequestId").is_none());
        assert_eq!(moved.draft.unwrap().text, "follow-up");
        assert!(c.open(1, 91, START + DAY).unwrap().draft.is_none());
    }

    #[test]
    fn editor_does_not_adopt_a_different_or_expired_pending_request() {
        let mut c = Client::default();
        let h = c.enable();
        let pending = c.pending(&h).unwrap().handle;
        let id = Uuid::new_v4().to_string();
        let send = c.record_send(&pending, &id, START).unwrap();
        let editor = c.write(&h, None, "first follow-up").unwrap();
        assert_eq!(json!(editor)["followsRequestId"], id);
        c.call(json!({"op":"remove","handle":pending,"revision":send.revision}))
            .unwrap();
        let next = Uuid::new_v4().to_string();
        c.record_send(&pending, &next, START).unwrap();
        assert!(json!(c.open(1, 1, START).unwrap())
            .get("followsRequestId")
            .is_none());
        let updated = c
            .call_at(
                json!({"op":"write","handle":h,"revision":editor.revision,
            "draft":{"text":"second follow-up"}}),
                START + 1,
            )
            .unwrap();
        assert_eq!(json!(updated)["followsRequestId"], next);
        let surviving = c.open(1, 1, START + DAY).unwrap();
        assert!(json!(surviving).get("followsRequestId").is_none());
        assert_eq!(surviving.revision, updated.revision);
    }

    #[test]
    fn an_uncertain_send_and_an_edit_survive_restart_and_independent_removal() {
        let mut c = Client::default();
        let main = c.enable();
        let first = c.write(&main, None, "comparing").unwrap().revision;
        let pending = c.pending(&main).unwrap();
        assert!(pending.enabled && pending.draft.is_none() && pending.revision.is_none());
        assert_ne!(pending.handle, main);
        let id = Uuid::new_v4().to_string();
        let sent = c.record_send(&pending.handle, &id, START).unwrap();
        let edit = c.write(&main, first.as_deref(), "newer").unwrap();
        assert_eq!(
            c.record_send(&pending.handle, &id, START).err(),
            Some("conflict")
        );
        assert_eq!(
            c.call(json!({"op":"remove","handle":pending.handle,"revision":edit.revision}))
                .err(),
            Some("conflict")
        );

        c.book = Book::default();
        let main = c.open(1, 1, START).unwrap();
        let pending = c.pending(&main.handle).unwrap();
        assert_eq!(pending.revision, sent.revision);
        let receipt = pending.draft.unwrap();
        assert_eq!(receipt.request_id.as_deref(), Some(id.as_str()));
        assert_eq!(receipt.sent_at, Some(START));
        assert_eq!(main.draft.unwrap().text, "newer");
        c.call(json!({"op":"remove","handle":pending.handle,"revision":sent.revision}))
            .unwrap();
        assert_eq!(c.open(1, 1, START).unwrap().revision, edit.revision);
        let again = c.record_send(&pending.handle, &id, START).unwrap();
        c.call(json!({"op":"remove","handle":main.handle,"revision":edit.revision}))
            .unwrap();
        assert!(c.open(1, 1, START).unwrap().draft.is_none());
        assert_eq!(c.pending(&main.handle).unwrap().revision, again.revision);
        assert_eq!(
            c.call(json!({"op":"remove","handle":pending.handle,"revision":sent.revision}))
                .err(),
            Some("conflict")
        );
    }

    #[test]
    fn a_pending_handle_only_accepts_delivery_records_and_cannot_control_the_editor() {
        let mut c = Client::default();
        let main = c.enable();
        let editor = c.write(&main, None, "kept").unwrap();
        let pending = c.pending(&main).unwrap().handle;
        let id = Uuid::new_v4().to_string();
        assert_eq!(
            c.write(&pending, None, "text only").err(),
            Some("unavailable")
        );
        for invalid in [
            json!({"requestId":id}),
            json!({"sentAt":START}),
            json!({"requestId":"invalid","sentAt":START}),
            json!({"requestId":id,"sentAt":0}),
        ] {
            let mut draft = invalid;
            draft["text"] = json!("attempt");
            assert_eq!(
                c.call(json!({"op":"write","handle":pending,"draft":draft}))
                    .err(),
                Some("unavailable")
            );
        }
        let receipt = c.record_send(&pending, &id, START).unwrap();
        for op in ["pending", "enable", "disable", "clear", "forget"] {
            assert_eq!(
                c.call(json!({"op":op,"handle":pending})).err(),
                Some("expired")
            );
        }
        let target = c.open(1, 2, START).unwrap().handle;
        for op in [
            json!({"op":"move","handle":main,"revision":editor.revision,"target":pending}),
            json!({"op":"move","handle":pending,"revision":receipt.revision,"target":target}),
        ] {
            assert_eq!(c.call(op).err(), Some("expired"));
        }
        let moved = c
            .call(json!({"op":"move","handle":main,"revision":editor.revision,"target":target}))
            .unwrap();
        assert_eq!(moved.draft.unwrap().text, "kept");
        assert!(c.pending(&target).unwrap().draft.is_none());
        let original = c.open(1, 1, START).unwrap().handle;
        assert_eq!(c.pending(&original).unwrap().revision, receipt.revision);
        c.call(json!({"op":"remove","handle":pending,"revision":receipt.revision}))
            .unwrap();
    }

    #[test]
    fn a_pending_handle_inherits_opt_in_document_and_deadline_without_a_ticket() {
        let mut c = Client::default();
        let main = c.open(1, 1, START).unwrap().handle;
        let pending = c.pending(&main).unwrap();
        assert!(!pending.enabled);
        assert_eq!(
            c.record_send(&pending.handle, &Uuid::new_v4().to_string(), START)
                .err(),
            Some("disabled")
        );
        assert!(c.storage.files.borrow().is_empty());
        assert!(serde_json::from_value::<Request>(
            json!({"op":"pending","handle":main,"ticket":"a".repeat(64)})
        )
        .is_err());
        c.book.permits.get_mut(&main).unwrap().issued -= Duration::from_secs(270);
        for _ in 0..130 {
            let next = c.pending(&main).unwrap();
            assert_eq!(
                c.book.permits[&next.handle].issued,
                c.book.permits[&main].issued
            );
        }
        assert_eq!(c.book.permits.len(), 128);
        let secondary = c.pending(&main).unwrap().handle;
        c.book.permits.get_mut(&main).unwrap().issued -= LEASE;
        assert_eq!(c.pending(&main).err(), Some("expired"));
        assert_eq!(
            c.book
                .apply(
                    Request::Remove {
                        handle: secondary,
                        revision: None
                    },
                    None,
                    SITE,
                    "another",
                    START,
                    &c.storage
                )
                .err(),
            Some("expired")
        );
    }

    #[test]
    fn forgetting_by_main_handle_or_ticket_invalidates_both_slots_of_one_scope() {
        for by_ticket in [false, true] {
            let mut c = Client::default();
            let main = c.enable();
            c.write(&main, None, "editor").unwrap();
            c.enqueue(&main, &Uuid::new_v4().to_string(), "queued", START)
                .unwrap();
            let pending = c.pending(&main).unwrap().handle;
            c.record_send(&pending, &Uuid::new_v4().to_string(), START)
                .unwrap();
            let alias = c.pending(&main).unwrap().handle;
            let other = c.open(1, 2, START).unwrap().handle;
            let other_pending = c.pending(&other).unwrap().handle;
            let id = Uuid::new_v4().to_string();
            c.record_send(&other_pending, &id, START).unwrap();
            if by_ticket {
                let op = Request::Forget {
                    handle: None,
                    ticket: Some("b".repeat(64)),
                    owner: Some("1".into()),
                };
                let grant = op.exchange(|_| Ok(json!({"owner":"1","account":format!("{:064x}",1),"scope":format!("{:064x}",1)}).to_string())).unwrap();
                c.book
                    .apply(op, grant, SITE, "doc", START, &c.storage)
                    .unwrap();
            } else {
                c.call(json!({"op":"forget","handle":main})).unwrap();
            }
            assert_eq!(c.pending(&main).err(), Some("expired"));
            for stale in [pending, alias] {
                assert_eq!(c.record_send(&stale, &id, START).err(), Some("expired"));
            }
            let fresh = c.open(1, 1, START).unwrap();
            assert!(fresh.draft.is_none() && c.pending(&fresh.handle).unwrap().draft.is_none());
            assert_eq!(c.queue(&fresh.handle, START).unwrap(), json!([]));
            assert_eq!(
                c.pending(&other).unwrap().draft.unwrap().request_id,
                Some(id)
            );
        }
    }

    #[test]
    fn both_slots_use_capacity_and_expire_independently() {
        let mut c = Client::default();
        let main = c.enable();
        c.write(&main, None, "first").unwrap();
        for n in 2..LIMIT {
            let handle = c.open(1, n as u64, START).unwrap().handle;
            c.write(&handle, None, "other").unwrap();
        }
        let pending = c.pending(&main).unwrap().handle;
        let id = Uuid::new_v4().to_string();
        c.record_send(&pending, &id, START + 1).unwrap();
        let next = c.open(1, 33, START + 1).unwrap().handle;
        assert_eq!(
            c.call_at(
                json!({"op":"write","handle":next,"draft":{"text":"too many"}}),
                START + 1
            )
            .err(),
            Some("limit")
        );
        assert!(c.open(1, 1, START + DAY).unwrap().draft.is_none());
        let lookup = json!({"op":"pending","handle":main});
        assert_eq!(
            c.call_at(lookup.clone(), START + DAY)
                .unwrap()
                .draft
                .unwrap()
                .request_id,
            Some(id)
        );
        assert!(c.call_at(lookup, START + DAY + 1).unwrap().draft.is_none());
    }

    #[test]
    fn clear_disable_and_logout_revoke_pending_handles() {
        for action in ["clear", "disable", "logout"] {
            let mut c = Client::default();
            let main = c.enable();
            let pending = c.pending(&main).unwrap().handle;
            let id = Uuid::new_v4().to_string();
            c.record_send(&pending, &id, START).unwrap();
            let result = if action == "logout" {
                c.call(json!({"op":action,"owner":"1"}))
            } else {
                c.call(json!({"op":action,"handle":main}))
            }
            .unwrap();
            assert_eq!(result.enabled, action == "clear");
            assert_eq!(c.record_send(&pending, &id, START).err(), Some("expired"));
            let fresh = c.open(1, 1, START).unwrap();
            assert!(c.pending(&fresh.handle).unwrap().draft.is_none());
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

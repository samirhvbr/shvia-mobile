//! Pending APNs taps live only in this process. A receipt covers one delivery to
//! the UI. Approval and denial remain separate, authenticated server actions.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(600);
const LIMIT: usize = 8;

#[derive(Clone)]
pub(crate) struct Tap {
    pub(crate) id: u64,
    path: String,
    expires: Instant,
    owner: Option<u64>,
}

impl Tap {
    pub(crate) fn script(&self) -> String {
        // A navigation between the Rust URL check and the evaluation must not
        // expose a route to another origin, even if the page defines a shell.
        let origins = super::SERVER_HOSTS
            .iter()
            .map(|host| format!("location.origin==='https://{host}'"))
            .collect::<Vec<_>>()
            .join("||");
        // A page can change between any two evaluations. Bind the first known
        // account before offering the path, then check it again at delivery.
        // Older standalone pages can acknowledge their own URL without a marker.
        let expected = self.owner.map(|id| id.to_string()).unwrap_or_default();
        format!(
            r#"(() => {{
  if (!({origins}) || !window.__shviaCasca) return false;
  let owner = document.body?.dataset.chatOwner;
  if (!owner) {{
    const main = document.querySelector('main[data-approval-owner],main[data-inbox-owner]');
    owner = main?.dataset.approvalOwner || main?.dataset.inboxOwner;
  }}
  if (!owner && location.pathname === '/painel') {{
    const panel = document.querySelector('header.pnl-header[data-user]');
    if (panel) {{
      try {{ owner = String(JSON.parse(panel.dataset.user).id); }}
      catch (_) {{ return 'discarded'; }}
    }}
  }}
  const expected = '{expected}';
  if (owner) {{
    if (!/^[1-9][0-9]{{0,18}}$/.test(owner)) return 'discarded';
    if (!expected) return 'pending:' + owner;
    if (expected !== owner) return 'discarded';
  }} else if (expected && location.pathname !== {path:?}) return false;
  return window.__shviaCasca.abrir({path:?},{id});
}})();"#,
            path = self.path,
            id = self.id
        )
    }
}

#[derive(Default)]
pub(crate) struct Queue {
    next_id: u64,
    waiting: VecDeque<Tap>,
    retrying: bool,
}

fn approval_path(path: &str) -> bool {
    let Some(id) = path.strip_prefix("/aprovacao/") else {
        return false;
    };
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

impl Queue {
    /// Include time already spent waiting for Tauri's channel on a cold start.
    pub(crate) fn push(&mut self, path: &str, age: Duration, now: Instant) -> bool {
        self.waiting.retain(|tap| tap.expires > now);
        if age >= TTL || !approval_path(path) || self.waiting.iter().any(|t| t.path == path) {
            return false;
        }
        if self.waiting.len() == LIMIT {
            self.waiting.pop_front();
        }
        self.next_id += 1;
        self.waiting.push_back(Tap {
            id: self.next_id,
            path: path.to_owned(),
            expires: now + (TTL - age),
            owner: None,
        });
        true
    }

    /// Copy the small batch so no lock survives the asynchronous WebView calls.
    pub(crate) fn pending(&mut self, now: Instant) -> Vec<Tap> {
        self.waiting.retain(|tap| tap.expires > now);
        self.waiting.iter().cloned().collect()
    }

    /// The WKWebView callback JSON-encodes a string. Only a live, unbound
    /// tap can accept this reply. A stale callback can never change an owner.
    pub(crate) fn bind(&mut self, id: u64, reply: &str, now: Instant) -> Option<Tap> {
        let value = reply.strip_prefix("\"pending:")?.strip_suffix('"')?;
        if value.is_empty()
            || value.len() > 19
            || value.starts_with('0')
            || !value.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let tap = self
            .waiting
            .iter_mut()
            .find(|t| t.id == id && t.owner.is_none() && t.expires > now)?;
        tap.owner = Some(value.parse().ok()?);
        Some(tap.clone())
    }

    /// Return true to start one retry loop for the whole queue.
    pub(crate) fn receipt(&mut self, id: u64, reply: &str) -> bool {
        // The page can explicitly discard an old account's tap. A full modal,
        // a lock, a failed evaluation or a page still loading leave it pending.
        if matches!(reply, "true" | "\"discarded\"") {
            self.waiting.retain(|tap| tap.id != id);
        } else if reply == "false" && !self.retrying && self.waiting.iter().any(|t| t.id == id) {
            self.retrying = true;
            return true;
        }
        false
    }

    pub(crate) fn retry_pending(&mut self, now: Instant) -> bool {
        self.waiting.retain(|tap| tap.expires > now);
        self.retrying = !self.waiting.is_empty();
        self.retrying
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "/aprovacao/00000000-0000-4000-8000-000000000001";
    const B: &str = "/aprovacao/00000000-0000-4000-8000-000000000002";

    #[test]
    fn only_the_approval_path_is_accepted() {
        assert!(approval_path(A));
        for path in [
            "",
            "/",
            "/chat",
            "//outside/",
            "/aprovacao/1",
            "/aprovacao/1?x=2",
            "/aprovacao/00000000_0000-4000-8000-000000000001",
            "/aprovacao/00000000-0000-4000-8000-00000000zzzz",
            "/aprovacao/00000000-0000-4000-8000-000000000001#x",
            "/aprovacao/00000000-0000-4000-8000-000000000001?x=1",
        ] {
            assert!(!approval_path(path), "{path}");
        }
    }

    #[test]
    fn cold_start_and_locked_page_keep_two_taps_until_their_own_receipts() {
        let now = Instant::now();
        let mut q = Queue::default();
        assert!(q.push(A, Duration::ZERO, now));
        assert!(!q.push(A, Duration::ZERO, now));
        assert!(q.push(B, Duration::ZERO, now));
        let taps = q.pending(now);
        assert_eq!(taps.len(), 2);
        assert!(taps[0]
            .script()
            .contains("location.origin==='https://ai.shvia.org'"));
        assert!(taps[0].script().contains(&format!("abrir({A:?},1)")));
        assert_eq!(taps[1].path, B);
        for reply in ["", "null", "false", "\"true\""] {
            q.receipt(taps[0].id, reply);
            assert_eq!(q.pending(now).len(), 2);
        }
        q.receipt(taps[1].id, "true");
        assert_eq!(q.pending(now).len(), 1);
        assert_eq!(q.pending(now)[0].path, A);
        q.receipt(taps[0].id, "\"discarded\"");
        assert!(q.pending(now).is_empty());
    }

    #[test]
    fn one_retry_loop_covers_every_tap_until_acknowledged_or_expired() {
        let now = Instant::now();
        let mut q = Queue::default();
        assert!(q.push(A, Duration::ZERO, now));
        assert!(q.push(B, TTL - Duration::from_secs(2), now));
        let taps = q.pending(now);
        assert!(q.receipt(taps[0].id, "false"));
        assert!(!q.receipt(taps[1].id, "false"));
        assert!(!q.receipt(taps[0].id, "true"));
        assert!(q.retry_pending(now + Duration::from_secs(1)));
        let later = now + Duration::from_secs(2);
        assert!(!q.retry_pending(later));
        assert!(!q.receipt(taps[1].id, "false"));

        assert!(q.push(B, Duration::ZERO, later));
        let fresh = q.pending(later)[0].id;
        assert!(q.receipt(fresh, "false"));
        assert!(!q.receipt(fresh, "\"discarded\""));
        assert!(!q.retry_pending(later));
    }

    #[test]
    fn only_the_first_known_account_can_bind_each_pending_tap() {
        let mut q = Queue::default();
        let now = Instant::now();
        assert!(q.push(A, Duration::ZERO, now));
        assert!(q.push(B, Duration::ZERO, now));
        let taps = q.pending(now);
        let id = taps[0].id;
        for bad in [
            "pending:42",
            "\"pending:\"",
            "\"pending:0\"",
            "\"pending:042\"",
            "\"pending:+42\"",
            "\"pending:42b\"",
            "\"pending:12345678901234567890\"",
            "\"pending:42\\n\"",
        ] {
            assert!(q.bind(id, bad, now).is_none());
        }
        let bound = q.bind(id, "\"pending:42\"", now).unwrap();
        assert_eq!(bound.id, id);
        assert_eq!(bound.owner, Some(42));
        assert!(q.bind(id, "\"pending:43\"", now).is_none());
        assert_eq!(q.pending(now)[0].owner, Some(42));
        assert_eq!(q.pending(now)[1].owner, None);
        let script = bound.script();
        assert!(script.contains("const expected = '42'"));
        assert!(script.find("expected !== owner").unwrap() < script.find(".abrir(").unwrap());
        q.receipt(id, "\"discarded\"");
        assert!(q.push(A, Duration::ZERO, now));
        assert!(q.bind(id, "\"pending:42\"", now).is_none());
        assert_eq!(q.pending(now)[1].owner, None);
        assert!(q.bind(taps[1].id, "\"pending:42\"", now + TTL).is_none());
    }

    #[test]
    fn a_stale_receipt_cannot_drop_a_later_tap_on_the_same_request() {
        let now = Instant::now();
        let mut q = Queue::default();
        assert!(!q.push(A, TTL, now));
        assert!(q.push(A, TTL - Duration::from_secs(1), now));
        let first = q.pending(now)[0].id;
        let later = now + Duration::from_secs(1);
        assert!(q.pending(later).is_empty());
        assert!(q.push(A, Duration::ZERO, later));
        q.receipt(first, "true");
        assert_eq!(q.pending(later).len(), 1);
    }

    #[test]
    fn the_queue_keeps_the_last_eight_distinct_taps() {
        let now = Instant::now();
        let mut q = Queue::default();
        for n in 1..=9 {
            let path = format!("/aprovacao/00000000-0000-4000-8000-{n:012}");
            assert!(q.push(&path, Duration::ZERO, now));
        }
        let taps = q.pending(now);
        assert_eq!(taps.len(), LIMIT);
        assert_eq!(taps[0].path, B);
    }
}

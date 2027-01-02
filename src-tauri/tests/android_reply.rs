//! Exercise the exact reply paths compiled into the Android looper on every CI host.
mod reply {
    include!("../vendor/wry/src/android/reply.rs");
}

use crossbeam_channel::{bounded, RecvTimeoutError};
use std::time::Duration;

#[test]
fn late_url_does_not_abort_the_looper() {
    let (tx, rx) = bounded(1);
    assert_eq!(
        rx.recv_timeout(Duration::ZERO),
        Err(RecvTimeoutError::Timeout)
    );
    drop(rx);
    reply::send_url(tx, "https://example.org/chat".to_owned());

    // The next request still has its own live receiver.
    let (tx, rx) = bounded(1);
    let original = "https://example.org/chat?test=1#room";
    reply::send_url(tx, original.to_owned());
    assert_eq!(rx.try_recv().unwrap(), original);
}

#[test]
fn unavailable_url_is_an_error_instead_of_a_value_tauri_cannot_parse() {
    for url in ["", "not a URL", "https://"] {
        let (tx, rx) = bounded(1);
        reply::send_url(tx, url.to_owned());
        assert_eq!(rx.recv(), Err(crossbeam_channel::RecvError));
    }
}

#[test]
fn other_timed_getters_can_also_lose_their_receiver() {
    let (tx, rx) = bounded(1);
    drop(rx);
    reply::send(tx, false);
    let (tx, rx) = bounded(1);
    reply::send(tx, true);
    assert_eq!(rx.try_recv(), Ok(true));
}

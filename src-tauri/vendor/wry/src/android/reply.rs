// These one-shot channels have capacity one. The waiting side may have timed out
// while the main looper was busy. Dropping a late reply must not unwind across JNI.
use crossbeam_channel::Sender;

pub(super) fn send<T>(tx: Sender<T>, value: T) {
  let _ = tx.send(value);
}

pub(super) fn send_url(tx: Sender<String>, url: String) {
  // WebView.getUrl() can be null at startup. Disconnect the one-shot sender to
  // report an unavailable URL instead of passing an invalid string to Tauri.
  if url::Url::parse(&url).is_ok() {
    send(tx, url);
  }
}

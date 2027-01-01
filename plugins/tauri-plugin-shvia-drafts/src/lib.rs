//! Private storage for an account vault. The app authorizes each operation and
//! serializes read/modify/write sequences outside the UI thread.

#[cfg(any(mobile, test))]
mod contract;
#[cfg(mobile)]
mod mobile;
#[cfg(mobile)]
pub use mobile::{init, DraftsExt};

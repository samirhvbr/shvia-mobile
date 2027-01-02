use crate::contract::{check_exchange, check_value, checked_read, key};
use serde::{Deserialize, Serialize};
use std::io::{Error, Result};
use tauri::{
    plugin::{Builder, PluginHandle, TauriPlugin},
    Manager, Runtime,
};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_shvia_drafts);

pub struct Drafts<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
struct Request<'a> {
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<&'a str>,
}

#[derive(Deserialize)]
struct Read {
    found: bool,
    value: Option<String>,
}

#[derive(Serialize)]
struct Exchange<'a> {
    origin: &'a str,
    ticket: &'a str,
}

#[derive(Deserialize)]
struct Proof {
    value: String,
}

// Never propagate a native error containing a path or serialized arguments.
fn unavailable(_: tauri::plugin::mobile::PluginInvokeError) -> Error {
    Error::other("Draft storage unavailable")
}

impl<R: Runtime> Drafts<R> {
    pub fn redeem(&self, origin: &str, ticket: &str) -> Result<String> {
        check_exchange(origin, ticket)?;
        let proof: Proof = self
            .0
            .run_mobile_plugin("redeem", Exchange { origin, ticket })
            .map_err(unavailable)?;
        if proof.value.is_empty() || proof.value.len() > 1024 {
            return Err(Error::other("Draft exchange unavailable"));
        }
        Ok(proof.value)
    }

    pub fn read(&self, account: &str) -> Result<Option<String>> {
        let request = Request {
            key: key(account)?,
            value: None,
        };
        let result: Read = self
            .0
            .run_mobile_plugin("read", request)
            .map_err(unavailable)?;
        checked_read(result.found, result.value)
    }

    pub fn write(&self, account: &str, value: &str) -> Result<()> {
        check_value(value)?;
        let request = Request {
            key: key(account)?,
            value: Some(value),
        };
        self.0
            .run_mobile_plugin("write", request)
            .map_err(unavailable)
    }

    pub fn remove(&self, account: &str) -> Result<()> {
        let request = Request {
            key: key(account)?,
            value: None,
        };
        self.0
            .run_mobile_plugin("remove", request)
            .map_err(unavailable)
    }
}

pub trait DraftsExt<R: Runtime> {
    fn drafts(&self) -> &Drafts<R>;
}

impl<R: Runtime, T: Manager<R>> DraftsExt<R> for T {
    fn drafts(&self) -> &Drafts<R> {
        self.state::<Drafts<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("shvia-drafts")
        // Always consume direct webview invocations before native fallback.
        .invoke_handler(|invoke| {
            invoke.resolver.reject("Draft storage is private");
            true
        })
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let handle =
                api.register_android_plugin("cloud.blue3.shvia.drafts", "ShviaDraftsPlugin")?;
            #[cfg(target_os = "ios")]
            let handle = api.register_ios_plugin(init_plugin_shvia_drafts)?;
            app.manage(Drafts(handle));
            Ok(())
        })
        .build()
}

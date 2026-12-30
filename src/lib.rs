pub mod catalog;
pub mod controller;
pub mod json_util;
pub mod media;
pub mod quiz;
pub mod remote;
pub mod settings;

use crate::controller::{Controller, HostEnv};
use crate::remote::{COOKIE_SECRET_NAME, HostTransport};
use openidea_plugin::views::{View, ViewEvent, Viewport, Views};
use openidea_plugin::{
    Context, Error, Invocation, LogLevel, NotificationLevel, Plugin, host, register_plugin,
};
use serde_json::{Value, json};

pub const VIEW_ID: &str = "fenbi";

struct OpenIdeaEnv;

impl HostEnv for OpenIdeaEnv {
    fn signed_in(&self) -> bool {
        host::secret_is_set(COOKIE_SECRET_NAME)
    }

    fn set_cookie(&self, value: &str) -> Result<(), String> {
        host::secret_set(COOKIE_SECRET_NAME, value).map_err(format_env_error)
    }

    fn delete_cookie(&self) -> Result<(), String> {
        host::secret_delete(COOKIE_SECRET_NAME).map_err(format_env_error)
    }

    fn prompt_cookie(&self) -> Result<Option<String>, String> {
        host::input(
            "请输入粉笔 Cookie（将安全保存至系统钥匙串，留空取消）",
            None,
        )
        .map_err(format_env_error)
    }

    fn confirm_clear_cookie(&self) -> Result<bool, String> {
        host::confirm("清除粉笔 Cookie", "确定要删除已保存的粉笔 Cookie 吗？")
            .map_err(format_env_error)
    }

    fn storage_get(&self, key: &str) -> Option<String> {
        host::storage::get(key).ok().flatten()
    }

    fn storage_set(&self, key: &str, value: &str) {
        let _ = host::storage::set(key, value);
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        host::open_url(url).map_err(format_env_error)
    }
}

fn format_env_error(err: Error) -> String {
    match err {
        Error::Denied(cap) => {
            format!("缺少插件权限（{cap}），请在「设置 › 插件 › Fenbi Tools」中启用")
        }
        Error::Cancelled => "操作已取消".to_owned(),
        Error::Invalid(m) | Error::NotFound(m) | Error::Failed(m) => {
            if m.trim().is_empty() {
                "操作失败，请重试".to_owned()
            } else {
                m
            }
        }
        Error::Stale => "状态已过期，请重试".to_owned(),
    }
}

fn needs_network_task(command: &str) -> bool {
    !matches!(
        command,
        "updateSettings"
            | "sidebarShortcutContext"
            | "saveUiState"
            | "checkAccountStatus"
            | "saveCookie"
            | "clearCookieDirect"
            | "accountSettings"
            | "clearCookie"
            | "jumpFenbi"
            | "openInBrowser"
    )
}

#[derive(Default)]
pub struct FenbiPlugin {
    controller: Controller,
}

impl FenbiPlugin {
    fn push_to_view(payload: &Value) {
        if let Ok(serialized) = serde_json::to_string(payload) {
            let _ = host::post_view_message(VIEW_ID, &serialized);
        }
    }
}

impl Plugin for FenbiPlugin {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        let env = OpenIdeaEnv;
        match id {
            "open" => {
                host::reveal_view(VIEW_ID)?;
                Ok(None)
            }
            "set-cookie" => match self.controller.handle_set_cookie(&env) {
                Ok(Some(msg)) => {
                    let signed_in = env.signed_in();
                    Self::push_to_view(&json!({
                        "push": {
                            "command": "accountStatus",
                            "data": { "signedIn": signed_in }
                        }
                    }));
                    Self::push_to_view(&json!({
                        "push": {
                            "command": "cookieUpdated",
                            "data": { "signedIn": signed_in }
                        }
                    }));
                    host::notify(NotificationLevel::Info, "Fenbi Tools", &msg);
                    Ok(Some(msg))
                }
                Ok(None) => Ok(None),
                Err(err) => {
                    host::notify(NotificationLevel::Warning, "Fenbi Tools", &err);
                    Ok(None)
                }
            },
            "clear-cookie" => match self.controller.handle_clear_cookie(&env) {
                Ok(Some(msg)) => {
                    let signed_in = env.signed_in();
                    Self::push_to_view(&json!({
                        "push": {
                            "command": "accountStatus",
                            "data": { "signedIn": signed_in }
                        }
                    }));
                    Self::push_to_view(&json!({
                        "push": {
                            "command": "cookieUpdated",
                            "data": { "signedIn": signed_in }
                        }
                    }));
                    host::notify(NotificationLevel::Info, "Fenbi Tools", &msg);
                    Ok(Some(msg))
                }
                Ok(None) => Ok(None),
                Err(err) => {
                    host::notify(NotificationLevel::Warning, "Fenbi Tools", &err);
                    Ok(None)
                }
            },
            "toggle-disguise" => {
                let _ = host::reveal_view(VIEW_ID);
                Self::push_to_view(&json!({
                    "push": { "action": "toggleDisguise" }
                }));
                Ok(None)
            }
            "toggle-canvas" => {
                let _ = host::reveal_view(VIEW_ID);
                Self::push_to_view(&json!({
                    "push": { "action": "toggleCanvas" }
                }));
                Ok(None)
            }
            _ => Err(Error::NotFound(format!("unknown command: {id}"))),
        }
    }
}

impl Views for FenbiPlugin {
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        _ctx: &Invocation,
    ) -> Result<View, Error> {
        if view != VIEW_ID {
            return Err(Error::NotFound(view.to_owned()));
        }
        Ok(View::message("Fenbi Tools 工作台由内置网页视图渲染。"))
    }

    fn handle(&mut self, view: &str, event: ViewEvent, _ctx: &Invocation) -> Result<(), Error> {
        if view != VIEW_ID {
            return Err(Error::NotFound(view.to_owned()));
        }
        let ViewEvent::Message(raw) = event else {
            return Ok(());
        };
        let message: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => return Ok(()),
        };
        let rpc_id = message.get("rpcId").cloned();
        let command = message
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("");

        // Open a background task for network-bound messages so OpenIDEA extends
        // the per-call execution budget from 5 s to 60 s.
        let _task = needs_network_task(command).then(|| host::begin_task("Fenbi Tools", false));

        let transport = HostTransport;
        let env = OpenIdeaEnv;
        let events = self.controller.dispatch(&transport, &env, &message);
        for evt in &events {
            if evt.get("command").and_then(Value::as_str) == Some("cookieSaveResult") {
                let ok = evt
                    .get("data")
                    .and_then(|d| d.get("ok"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if ok {
                    host::log(LogLevel::Info, "cookie updated in keychain");
                } else {
                    let msg = evt
                        .get("data")
                        .and_then(|d| d.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or("unknown error");
                    host::log(LogLevel::Warn, &format!("cookie update failed: {msg}"));
                }
            }
        }

        let reply = match rpc_id {
            Some(id) => json!({ "rpcId": id, "events": events }),
            None => json!({ "events": events }),
        };
        if let Ok(serialized) = serde_json::to_string(&reply)
            && let Err(err) = host::post_view_message(VIEW_ID, &serialized)
        {
            host::log(
                LogLevel::Warn,
                &format!("post_view_message failed for {command}: {err}"),
            );
        }
        Ok(())
    }
}

register_plugin!(FenbiPlugin, views);

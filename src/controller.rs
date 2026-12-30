use crate::catalog::{self, PRACTICE_PAGES_STORAGE_KEY, PracticeStore};
use crate::json_util::{array, at, clamp_i64, flag, ids, need, number, query, text, url_encode};
use crate::media::{self, ImageCache};
use crate::quiz::{self, api, remove_error_question, user_quiz};
use crate::remote::{NOW, OLD, TIKU, Transport};
use crate::settings::{
    APPEARANCE_STORAGE_KEY, UI_STATE_STORAGE_KEY, load_appearance, merge_appearance,
    normalize_cookie,
};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use url::Url;

pub trait HostEnv {
    fn signed_in(&self) -> bool;
    fn set_cookie(&self, value: &str) -> Result<(), String>;
    fn delete_cookie(&self) -> Result<(), String>;
    fn prompt_cookie(&self) -> Result<Option<String>, String>;
    fn confirm_clear_cookie(&self) -> Result<bool, String>;
    fn storage_get(&self, key: &str) -> Option<String>;
    fn storage_set(&self, key: &str, value: &str);
    fn open_url(&self, url: &str) -> Result<(), String>;
}

pub fn event(command: &str, data: Value) -> Value {
    json!({ "command": command, "data": data })
}

pub struct Controller {
    failed_answers: HashMap<String, HashSet<String>>,
    practice_store: PracticeStore,
    image_cache: ImageCache,
    pages_loaded: bool,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

impl Controller {
    pub fn new() -> Self {
        Self {
            failed_answers: HashMap::new(),
            practice_store: PracticeStore::default(),
            image_cache: ImageCache::default(),
            pages_loaded: false,
        }
    }

    fn ensure_pages_loaded(&mut self, env: &dyn HostEnv) {
        if !self.pages_loaded {
            let raw = env.storage_get(PRACTICE_PAGES_STORAGE_KEY);
            self.practice_store.load_from_json(raw.as_deref());
            self.pages_loaded = true;
        }
    }

    fn persist_pages(&self, env: &dyn HostEnv) {
        if let Some(serialized) = self.practice_store.to_json() {
            env.storage_set(PRACTICE_PAGES_STORAGE_KEY, &serialized);
        }
    }

    pub fn load_settings(&self, env: &dyn HostEnv) -> Value {
        let raw = env.storage_get(APPEARANCE_STORAGE_KEY);
        load_appearance(raw.as_deref())
    }

    pub fn save_settings(&self, env: &dyn HostEnv, update: &Value) -> Value {
        let current = self.load_settings(env);
        let merged = merge_appearance(&current, update);
        if let Ok(serialized) = serde_json::to_string(&merged) {
            env.storage_set(APPEARANCE_STORAGE_KEY, &serialized);
        }
        merged
    }

    pub fn handle_set_cookie(&self, env: &dyn HostEnv) -> Result<Option<String>, String> {
        let Some(raw) = env.prompt_cookie()? else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        let cleaned = normalize_cookie(&raw)?;
        env.set_cookie(&cleaned)?;
        if !env.signed_in() {
            return Err("系统钥匙串未能保存 Cookie，请检查钥匙串访问权限或在「设置 › 插件 › Fenbi Tools」中填写".to_owned());
        }
        Ok(Some("粉笔 Cookie 已安全保存至系统钥匙串".to_owned()))
    }

    pub fn handle_save_cookie_direct(
        &self,
        env: &dyn HostEnv,
        raw: &str,
    ) -> Result<String, String> {
        let cleaned = normalize_cookie(raw)?;
        env.set_cookie(&cleaned)?;
        if !env.signed_in() {
            return Err("系统钥匙串未能保存 Cookie，请检查系统钥匙串权限或在「设置 › 插件 › Fenbi Tools」中填写".to_owned());
        }
        Ok("粉笔 Cookie 已安全保存至系统钥匙串".to_owned())
    }

    pub fn handle_clear_cookie(&self, env: &dyn HostEnv) -> Result<Option<String>, String> {
        if !env.signed_in() {
            return Ok(Some("当前未配置粉笔 Cookie".to_owned()));
        }
        if !env.confirm_clear_cookie()? {
            return Ok(None);
        }
        env.delete_cookie()?;
        Ok(Some("已清除保存的粉笔 Cookie".to_owned()))
    }

    pub fn dispatch(
        &mut self,
        transport: &dyn Transport,
        env: &dyn HostEnv,
        message: &Value,
    ) -> Vec<Value> {
        let mut events = Vec::new();
        let command = text(message, &["command"]);
        let raw_params = at(message, &["postData"]);
        let params = if raw_params.is_object() {
            raw_params.clone()
        } else {
            json!({})
        };
        let token = at(&params, &["requestId"]).clone();

        let result = self.dispatch_inner(transport, env, &command, message, &params, &mut events);
        if let Err(reason) = result {
            let msg = if reason.trim().is_empty() {
                "操作失败，请稍后重试".to_owned()
            } else {
                reason
            };
            let mut err_obj = serde_json::Map::new();
            err_obj.insert("message".into(), Value::String(msg.clone()));
            if !token.is_null() {
                err_obj.insert("requestId".into(), token);
            }
            let err_val = Value::Object(err_obj);
            match command.as_str() {
                "getPaperCatalog" => events.push(event("paperCatalogError", err_val)),
                "getShenlunPaper" => events.push(event("shenlunPaper", err_val)),
                "setQuestionCollection" => {
                    let mut res = params.as_object().cloned().unwrap_or_default();
                    res.insert("error".into(), Value::String(msg));
                    events.push(event("questionCollectionResult", Value::Object(res)));
                }
                "fetchImage" => {
                    let mut res = serde_json::Map::new();
                    if let Some(id) = params.get("requestId") {
                        res.insert("requestId".into(), id.clone());
                    }
                    if let Some(url) = params.get("url") {
                        res.insert("url".into(), url.clone());
                    }
                    res.insert("error".into(), Value::String(msg));
                    events.push(event("imageData", Value::Object(res)));
                }
                "fetchMedia" => {
                    let mut res = serde_json::Map::new();
                    if let Some(id) = params.get("requestId") {
                        res.insert("requestId".into(), id.clone());
                    }
                    if let Some(url) = params.get("url") {
                        res.insert("url".into(), url.clone());
                    }
                    res.insert("error".into(), Value::String(msg));
                    events.push(event("mediaData", Value::Object(res)));
                }
                "saveCookie" | "clearCookieDirect" => {
                    events.push(event(
                        "cookieSaveResult",
                        json!({ "ok": false, "message": msg }),
                    ));
                }
                _ => events.push(event("message", err_val)),
            }
        }
        events
    }

    fn dispatch_inner(
        &mut self,
        transport: &dyn Transport,
        env: &dyn HostEnv,
        command: &str,
        message: &Value,
        params: &Value,
        events: &mut Vec<Value>,
    ) -> Result<(), String> {
        let cat = quiz::category(&text(params, &["category"]))?;
        let course = if cat == "zhyynl" { "sydw" } else { cat };

        match command {
            "pageInit" => {
                let init_cat = quiz::category(&text(params, &["categoryId"]))?;
                events.push(event("setting", self.load_settings(env)));
                events.push(event(
                    "accountStatus",
                    json!({ "signedIn": env.signed_in() }),
                ));
                if let Some(ui_state) = env.storage_get(UI_STATE_STORAGE_KEY)
                    && let Ok(parsed) = serde_json::from_str::<Value>(&ui_state)
                {
                    events.push(event("uiState", parsed));
                }
                let init_data = quiz::init(transport, init_cat, env.signed_in())?;
                let cache_result = at(&init_data, &["cacheResult"]).clone();
                events.push(event("init", init_data));
                events.push(event("pageCache", cache_result));
            }
            "checkAccountStatus" => {
                events.push(event(
                    "accountStatus",
                    json!({ "signedIn": env.signed_in() }),
                ));
            }
            "saveCookie" => {
                let raw = text(params, &["cookie"]);
                let msg = self.handle_save_cookie_direct(env, &raw)?;
                events.push(event(
                    "accountStatus",
                    json!({ "signedIn": env.signed_in() }),
                ));
                events.push(event(
                    "cookieSaveResult",
                    json!({ "ok": true, "signedIn": env.signed_in(), "message": msg }),
                ));
                events.push(event("cookieUpdated", json!({ "signedIn": env.signed_in() })));
            }
            "clearCookieDirect" => {
                env.delete_cookie()?;
                let msg = "已清除保存的粉笔 Cookie";
                events.push(event(
                    "accountStatus",
                    json!({ "signedIn": env.signed_in() }),
                ));
                events.push(event(
                    "cookieSaveResult",
                    json!({ "ok": true, "signedIn": env.signed_in(), "message": msg }),
                ));
                events.push(event("cookieUpdated", json!({ "signedIn": env.signed_in() })));
            }
            "accountSettings" => {
                if let Some(msg) = self.handle_set_cookie(env)? {
                    events.push(event(
                        "accountStatus",
                        json!({ "signedIn": env.signed_in() }),
                    ));
                    events.push(event("cookieUpdated", json!({ "signedIn": env.signed_in() })));
                    events.push(event("message", json!({ "message": msg })));
                }
            }
            "clearCookie" => {
                if let Some(msg) = self.handle_clear_cookie(env)? {
                    events.push(event(
                        "accountStatus",
                        json!({ "signedIn": env.signed_in() }),
                    ));
                    events.push(event("cookieUpdated", json!({ "signedIn": env.signed_in() })));
                    events.push(event("message", json!({ "message": msg })));
                }
            }
            "saveUiState" => {
                if let Ok(serialized) = serde_json::to_string(params)
                    && serialized.len() <= 256 * 1024
                {
                    env.storage_set(UI_STATE_STORAGE_KEY, &serialized);
                }
            }
            "fetchImage" => {
                let url = need(params, "url")?;
                let data_url = media::fetch_image(transport, &mut self.image_cache, &url)?;
                events.push(event(
                    "imageData",
                    json!({
                        "requestId": at(params, &["requestId"]),
                        "url": url,
                        "dataUrl": data_url,
                    }),
                ));
            }
            "fetchMedia" => {
                let url = need(params, "url")?;
                let range_str = text(params, &["range"]);
                let range = if range_str.is_empty() {
                    None
                } else {
                    Some(range_str.as_str())
                };
                let mut data = media::fetch_media(transport, &url, range)?;
                if let Some(map) = data.as_object_mut() {
                    map.insert("requestId".into(), at(params, &["requestId"]).clone());
                }
                events.push(event("mediaData", data));
            }
            "changeCategory" => {
                let target_cat = quiz::category(&text(params, &["categoryId"]))?;
                if env.signed_in() {
                    let prefix = if target_cat == "syzc" {
                        "sydw"
                    } else {
                        target_cat
                    };
                    let url = user_quiz(
                        "courseSetChange",
                        &format!("{}&{OLD}", query(&[("courseSetPrefix", prefix.into())])),
                    );
                    transport.call_json("PUT", &url, Some(&json!({})))?;
                }
            }
            "history" => {
                let records = if env.signed_in() {
                    let count = clamp_i64(number(params, 15, &["count"]), 1, 500);
                    let cat_id = number(params, 4, &["categoryId"]);
                    let url = format!(
                        "{}/category-exercises?{}&{OLD}",
                        api(course)?,
                        query(&[
                            ("cursor", "0".into()),
                            ("count", count.to_string()),
                            ("categoryId", cat_id.to_string()),
                        ])
                    );
                    let res = transport.call_json("GET", &url, None)?;
                    Value::Array(array(&res, &["datas"]).to_vec())
                } else {
                    json!([])
                };
                events.push(event("history", records));
            }
            "getQuestion" | "getSmartQuestion" | "getQuickQuestion" | "getRealQuestion" => {
                let data = quiz::load(transport, command, cat, params)?;
                events.push(event("getQuestion", data));
            }
            "answer" => {
                quiz::answer(
                    transport,
                    &mut self.failed_answers,
                    cat,
                    params,
                    flag(message, &["inc"]),
                )?;
            }
            "getSolution" | "submit" => {
                let is_submit = command == "submit";
                let data =
                    quiz::solution(transport, &self.failed_answers, cat, params, is_submit)?;
                events.push(event("solution", data));
            }
            "getUserTemplateInfo" => {
                let res = transport.call_json("GET", &user_quiz("getUserTemplateInfo", NOW), None)?;
                events.push(event("templateInfo", at(&res, &["data"]).clone()));
            }
            "changeQuestionCount" => {
                let count = number(params, 0, &["questionCount"]);
                if !(1..=100).contains(&count) {
                    return Err("请选择有效的题量".to_owned());
                }
                let info_res =
                    transport.call_json("GET", &user_quiz("getUserQuestionInfo", OLD), None)?;
                let info = at(&info_res, &["data"]);
                let url = user_quiz(
                    "updateUserQuestionInfo",
                    &format!(
                        "{}&{OLD}",
                        query(&[
                            ("questionCount", count.to_string()),
                            ("sheetType", text(info, &["sheetType"])),
                            ("yearScope", text(info, &["yearScope"])),
                            ("correctRatioLow", text(info, &["correctRatioLow"])),
                            ("correctRatioHigh", text(info, &["correctRatioHigh"])),
                        ])
                    ),
                );
                transport.call_json("POST", &url, Some(&json!({})))?;
                events.push(event("message", json!({ "message": "修改成功" })));
            }
            "getPaperCatalog" => {
                let data = catalog::papers(transport, cat, params)?;
                events.push(event("paperCatalog", data));
            }
            "getShenlunPaper" => {
                let data = catalog::essay_paper(transport, params)?;
                events.push(event("shenlunPaper", data));
            }
            "getSydwmsInterviewDetail" => {
                let data = catalog::interview(transport, cat, params)?;
                events.push(event("sydwmsInterviewDetail", data));
            }
            "getErrorKeypointTree" | "getCollectionTree" => {
                let is_collection = command == "getCollectionTree";
                let segment = if is_collection { "collects" } else { "errors" };
                let url = format!(
                    "{}/{segment}/keypoint-tree?timeRange=0&order=desc&{NOW}",
                    api(cat)?
                );
                let data = transport.call_json("GET", &url, None)?;
                events.push(event(
                    if is_collection {
                        "collectionTree"
                    } else {
                        "errorKeypointTree"
                    },
                    data,
                ));
            }
            "getErrorPracticeQuestion"
            | "getCollectionPracticeQuestion"
            | "getErrorPracticeSolution" => {
                self.ensure_pages_loaded(env);
                let review = command == "getErrorPracticeSolution";
                let collection = command == "getCollectionPracticeQuestion";
                let data = catalog::practice(
                    transport,
                    &mut self.practice_store,
                    cat,
                    params,
                    collection,
                    review,
                )?;
                if !review {
                    self.persist_pages(env);
                }
                let out_cmd = if review {
                    "errorPracticeSolution"
                } else if collection {
                    "collectionPracticeQuestion"
                } else {
                    "errorPracticeQuestion"
                };
                events.push(event(out_cmd, data));
            }
            "gradePractice" => {
                self.ensure_pages_loaded(env);
                let result = catalog::grade(transport, &mut self.practice_store, params)?;
                self.persist_pages(env);
                let warning = text(&result, &["cleanupWarning"]);
                events.push(event("practiceGraded", result));
                if !warning.is_empty() {
                    events.push(event("message", json!({ "message": warning })));
                }
            }
            "removeErrorQuestions" => {
                for id in ids(at(params, &["questionIds"])) {
                    remove_error_question(transport, cat, &id)?;
                }
            }
            "setQuestionCollection" => {
                let route = quiz::category(&need(params, "routecs")?)?;
                let id = need(params, "questionKey")?;
                let collect = flag(params, &["collected"]);
                let profile = flag(params, &["profileId"]);
                if profile && !id.chars().all(|c| c.is_ascii_digit()) {
                    return Err("缺少收藏题目 ID".to_owned());
                }
                let url = if profile {
                    format!("{}/collects/{}?{NOW}", api(route)?, id)
                } else {
                    let action = if collect { "collect" } else { "uncollect" };
                    format!(
                        "{TIKU}/combine/collect/{action}?{}&{NOW}",
                        query(&[("questionKey", id), ("routecs", route.to_owned())])
                    )
                };
                let method = if collect { "POST" } else { "DELETE" };
                let body = if collect && !profile {
                    Some(json!({}))
                } else {
                    None
                };
                let res = transport.call_json(method, &url, body.as_ref())?;
                if (!profile || res.is_object()) && number(&res, -1, &["code"]) < 0 {
                    return Err("收藏接口返回异常".to_owned());
                }
                events.push(event("questionCollectionResult", params.clone()));
            }
            "updateSettings" => {
                let updated = self.save_settings(env, params);
                events.push(event("setting", updated));
                events.push(event("settingsUpdated", json!({ "message": "设置已保存" })));
            }
            "jumpFenbi" => {
                let ex_id = need(params, "exerciseId")?;
                let url = format!(
                    "https://www.fenbi.com/spa/tiku/report/exam/solution/{cat}/{cat}/{}/2",
                    url_encode(&ex_id)
                );
                env.open_url(&url)?;
            }
            "openInBrowser" => {
                let raw = need(params, "url")?;
                let parsed = Url::parse(&raw).map_err(|_| "只支持 HTTPS 链接".to_owned())?;
                if parsed.scheme() != "https"
                    || parsed.host_str().is_none()
                    || !parsed.username().is_empty()
                    || parsed.password().is_some()
                {
                    return Err("只支持 HTTPS 链接".to_owned());
                }
                env.open_url(parsed.as_str())?;
            }
            "sidebarShortcutContext" => {}
            _ => return Err("不支持的操作".to_owned()),
        }
        Ok(())
    }
}

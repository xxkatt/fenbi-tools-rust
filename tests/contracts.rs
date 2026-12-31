use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{ViewEvent, Views};
use openidea_plugin::{HttpRequest, HttpResponse, Plugin};
use openidea_plugin_fenbi_tools::controller::{Controller, HostEnv};
use openidea_plugin_fenbi_tools::json_util::{array, at, choice, flag, number, text};
use openidea_plugin_fenbi_tools::media::{self, ImageCache};
use openidea_plugin_fenbi_tools::quiz::CATEGORIES;
use openidea_plugin_fenbi_tools::remote::{RawResponse, Transport, content_uri, image_uri, media_uri};
use openidea_plugin_fenbi_tools::{FenbiPlugin, VIEW_ID};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use url::Url;

#[derive(Clone, Debug)]
struct RecordedCall {
    method: String,
    url: String,
    body: Option<String>,
    with_cookie: bool,
    headers: Vec<(String, String)>,
}

struct Fixture {
    calls: RefCell<Vec<RecordedCall>>,
    signed: RefCell<bool>,
    saved_cookie: RefCell<Option<String>>,
    keychain_drop_write: RefCell<bool>,
    fail_save: RefCell<bool>,
    answer: RefCell<Value>,
    storage: RefCell<BTreeMap<String, String>>,
    opened: RefCell<Vec<String>>,
    prompt_reply: RefCell<Option<String>>,
    confirm_reply: RefCell<bool>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            signed: RefCell::new(true),
            saved_cookie: RefCell::new(None),
            keychain_drop_write: RefCell::new(false),
            fail_save: RefCell::new(false),
            answer: RefCell::new(json!({ "type": 201, "choice": "0" })),
            storage: RefCell::new(BTreeMap::new()),
            opened: RefCell::new(Vec::new()),
            prompt_reply: RefCell::new(None),
            confirm_reply: RefCell::new(true),
        }
    }

    fn call_api(&self, method: &str, url: &str, body_str: Option<String>) -> Result<Value, String> {
        self.calls.borrow_mut().push(RecordedCall {
            method: method.to_owned(),
            url: url.to_owned(),
            body: body_str.clone(),
            with_cookie: true,
            headers: vec![],
        });
        let parsed = Url::parse(url).map_err(|e| e.to_string())?;
        let path = parsed.path();

        if path.ends_with("/categories") {
            return Ok(json!([{
                "id": 1,
                "name": "模拟知识点",
                "count": 1,
                "answerCount": 0,
                "children": []
            }]));
        }
        if path.ends_with("/category-exercises-unfinished") {
            return Ok(json!({}));
        }
        if path.ends_with("/getCourseSetFavoriteQuiz") {
            return Ok(json!({
                "data": {
                    "currentQuizVO": { "quizId": 1231 },
                    "favoriteQuizVO": [{ "id": 1231, "name": "离线测试考区" }],
                    "courseVOList": [{ "prefix": "xingce" }]
                }
            }));
        }
        if path.ends_with("/category-exercises") {
            return Ok(json!({ "datas": [] }));
        }
        if path.ends_with("/getUserQuestionInfo") {
            return Ok(json!({ "data": { "questionCount": 10, "yearScope": 5 } }));
        }
        if path.ends_with("/exercises") {
            return Ok(json!({ "key": "fixture", "sheet": { "difficulty": 4 } }));
        }
        if path.ends_with("/getExercise")
            || path.ends_with("/getSolution")
            || path.ends_with("/getPaperSolution")
        {
            let target = if path.ends_with("getExercise") {
                "questions"
            } else {
                "solutions"
            };
            return Ok(json!({
                "data": {
                    "ancientExerciseId": { "id": 9 },
                    "switchVO": { "requestKey": "rk", "flags": ["collect"] },
                    "staticUrl": {
                        "urls": [format!("https://fixture.fbstatic.cn/{target}")]
                    },
                    "userAnswers": {
                        "100": { "answer": self.answer.borrow().clone(), "time": 7 }
                    }
                }
            }));
        }
        if path == "/questions" || path == "/solutions" || path.ends_with("/auth/solutions") {
            let mut q = json!({
                "id": 10,
                "globalId": 100,
                "type": 1,
                "content": "模拟题：一加一等于几？",
                "accessories": [{ "type": 101, "options": ["一", "二"] }],
                "materialIndexes": [0],
                "correctAnswer": { "type": 201, "choice": "1" }
            });
            if path != "/questions" {
                q["solution"] = json!("一加一等于二。");
            }
            let list_key = if path == "/questions" {
                "questions"
            } else {
                "solutions"
            };
            return Ok(json!({
                list_key: [q],
                "materials": [{ "globalId": 99, "content": "模拟材料" }],
                "card": { "children": [{ "children": [{ "materialKeys": [99] }] }] }
            }));
        }
        if path.ends_with("/getReport") {
            return Ok(json!({
                "data": {
                    "subReports": [
                        { "type": 0, "difficulty": 3 },
                        { "type": 1, "courseReports": [{ "courseStat": { "elapseTime": 13 } }] }
                    ]
                }
            }));
        }
        if path.ends_with("/getCollect") {
            return Ok(json!({ "code": 0, "data": { "ids": [100] } }));
        }
        if path.ends_with("/incrUpdate") {
            if *self.fail_save.borrow() {
                return Err("模拟保存失败".to_owned());
            }
            if let Some(raw) = body_str
                && let Ok(parsed_body) = serde_json::from_str::<Value>(&raw)
            {
                let saved = at(&parsed_body, &[]).as_array().and_then(|a| a.first());
                if let Some(entry) = saved {
                    *self.answer.borrow_mut() = at(entry, &["answer"]).clone();
                }
            }
            return Ok(json!({ "code": 0 }));
        }
        if path.ends_with("/getCurrent") {
            return Ok(json!({ "data": { "examCategoryId": 12 } }));
        }
        if path.contains("/papers/") {
            return Ok(json!({
                "list": [{
                    "paperId": 13,
                    "id": 13,
                    "name": "测试卷",
                    "combineKey": "paper",
                    "encodeCheckInfo": "check"
                }],
                "pageInfo": { "totalItem": 1 }
            }));
        }
        if path.contains("/subLabels") {
            return Ok(json!([{ "id": 4, "name": "真题" }]));
        }
        if path.ends_with("/questionIds") {
            return Ok(json!({ "data": { "ids": [10], "total": 12 } }));
        }
        if path.ends_with("/giants") {
            return Ok(json!([10, 11]));
        }
        if path.ends_with("tiku_episodes_with_multi_type") {
            return Ok(json!({
                "data": { "11": [{ "episode_id": 13, "title": "模拟视频" }] }
            }));
        }
        if path.ends_with("/mediafile/meta") {
            return Ok(json!({
                "datas": [{ "url": "https://vod.fbstatic.cn/test.m3u8", "format": 3 }]
            }));
        }
        if path.ends_with("/keypoint-tree") {
            return Ok(json!([{
                "id": 1,
                "name": "离线知识点",
                "questionIds": [10],
                "count": 1
            }]));
        }
        Ok(json!({ "code": 0 }))
    }
}

impl Transport for Fixture {
    fn call_json(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, String> {
        let body_str = body.map(|v| v.to_string());
        self.call_api(method, url, body_str)
    }

    fn call_form(&self, url: &str, form_body: &str) -> Result<Value, String> {
        self.call_api("FORM", url, Some(form_body.to_owned()))
    }

    fn fetch_raw(
        &self,
        url: &str,
        headers: &[(String, String)],
        with_cookie: bool,
        _timeout_ms: u32,
    ) -> Result<RawResponse, String> {
        self.calls.borrow_mut().push(RecordedCall {
            method: "RAW_GET".to_owned(),
            url: url.to_owned(),
            body: None,
            with_cookie,
            headers: headers.to_vec(),
        });
        if url.ends_with(".png") {
            return Ok(RawResponse {
                status: 200,
                headers: vec![("content-type".into(), "image/png".into())],
                body: b"\x89PNG\r\n\x1a\nFAKEPNG".to_vec(),
            });
        }
        if url.ends_with(".svg") {
            return Ok(RawResponse {
                status: 200,
                headers: vec![("content-type".into(), "image/svg+xml".into())],
                body: b"<svg><script>alert(1)</script></svg>".to_vec(),
            });
        }
        if url.ends_with(".m3u8") {
            return Ok(RawResponse {
                status: 200,
                headers: vec![("content-type".into(), "application/vnd.apple.mpegurl".into())],
                body: b"#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\nseg.ts\n".to_vec(),
            });
        }
        Ok(RawResponse {
            status: 200,
            headers: vec![("content-type".into(), "video/mp2t".into())],
            body: vec![0x47, 0x40, 0x11, 0x10],
        })
    }
}

impl HostEnv for Fixture {
    fn signed_in(&self) -> bool {
        *self.signed.borrow()
    }

    fn set_cookie(&self, value: &str) -> Result<(), String> {
        if !*self.keychain_drop_write.borrow() {
            *self.saved_cookie.borrow_mut() = Some(value.to_owned());
            *self.signed.borrow_mut() = true;
        }
        Ok(())
    }

    fn delete_cookie(&self) -> Result<(), String> {
        *self.saved_cookie.borrow_mut() = None;
        *self.signed.borrow_mut() = false;
        Ok(())
    }

    fn prompt_cookie(&self) -> Result<Option<String>, String> {
        Ok(self.prompt_reply.borrow().clone())
    }

    fn confirm_clear_cookie(&self) -> Result<bool, String> {
        Ok(*self.confirm_reply.borrow())
    }

    fn storage_get(&self, key: &str) -> Option<String> {
        self.storage.borrow().get(key).cloned()
    }

    fn storage_set(&self, key: &str, value: &str) {
        self.storage
            .borrow_mut()
            .insert(key.to_owned(), value.to_owned());
    }

    fn open_url(&self, url: &str) -> Result<(), String> {
        self.opened.borrow_mut().push(url.to_owned());
        Ok(())
    }
}

fn dispatch_expect(
    controller: &mut Controller,
    fixture: &Fixture,
    command: &str,
    data: Value,
    expected: &str,
) -> Value {
    let events = controller.dispatch(
        fixture,
        fixture,
        &json!({ "command": command, "postData": data, "inc": true }),
    );
    for evt in &events {
        if text(evt, &["command"]) == expected {
            return at(evt, &["data"]).clone();
        }
    }
    panic!("expected event {expected:?} for {command:?}, got {events:?}");
}

#[test]
fn offline_contracts_end_to_end() {
    let fixture = Fixture::new();
    let mut controller = Controller::new();
    let params = json!({
        "category": "xingce",
        "combineKey": "fixture",
        "id": 10,
        "globalId": 100,
        "answer": "1",
        "time": 2,
        "exerciseId": 9
    });

    // 1. Anonymous home stays completely offline
    *fixture.signed.borrow_mut() = false;
    let home = dispatch_expect(&mut controller, &fixture, "pageInit", json!({}), "init");
    assert!(array(&home, &["menu"]).is_empty());
    assert!(fixture.calls.borrow().is_empty());

    // 2. All 8 categories initialize and resolve location & gazj prefix
    *fixture.signed.borrow_mut() = true;
    for cat in CATEGORIES {
        let home = dispatch_expect(
            &mut controller,
            &fixture,
            "pageInit",
            json!({ "categoryId": cat }),
            "init",
        );
        assert_eq!(text(&home, &["favoriteQuizLocationName"]), "离线测试考区");
        assert!(
            array(&home, &["favoriteQuizCoursePrefixes"])
                .iter()
                .any(|v| v == "gazj"),
            "quiz 1231 should include gazj for {cat}"
        );
    }

    // 3. Quick, keypoint, real, and smart question loads
    let question = dispatch_expect(
        &mut controller,
        &fixture,
        "getQuickQuestion",
        json!({}),
        "getQuestion",
    );
    let first = &array(&question, &["questions"])[0];
    assert_eq!(text(first, &["materialContent"]), "模拟材料");
    assert_eq!(text(first, &["collectionState"]), "collected");
    assert_eq!(text(first, &["userAnswer", "choice"]), "0");

    for cmd in ["getQuestion", "getRealQuestion", "getSmartQuestion"] {
        let loaded = dispatch_expect(
            &mut controller,
            &fixture,
            cmd,
            json!({ "id": 10, "paperId": 13, "yearScope": 10 }),
            "getQuestion",
        );
        assert_eq!(text(&loaded, &["combineKey"]), "fixture");
    }
    assert!(fixture.calls.borrow().iter().any(|c| {
        c.method == "FORM"
            && c.body
                .as_deref()
                .is_some_and(|b| b.contains("type=2") && b.contains("yearScope=10"))
    }));

    // 4. Unsaved answer guard blocks submit until answer save succeeds
    *fixture.fail_save.borrow_mut() = true;
    dispatch_expect(&mut controller, &fixture, "answer", params.clone(), "message");
    let blocked = dispatch_expect(&mut controller, &fixture, "submit", params.clone(), "message");
    assert!(text(&blocked, &["message"]).contains("未保存"));

    *fixture.fail_save.borrow_mut() = false;
    controller.dispatch(
        &fixture,
        &fixture,
        &json!({ "command": "answer", "postData": params, "inc": true }),
    );
    let result = dispatch_expect(&mut controller, &fixture, "submit", params.clone(), "solution");
    assert_eq!(number(&result, 0, &["correctCount"]), 1);
    assert_eq!(number(&result, 0, &["totalTime"]), 13);
    assert_eq!(number(&result, 0, &["difficulty"]), 3);
    assert!(result.get("leaderboardSubmissionId").is_none());

    // 5. History solution has no leaderboard fields
    let hist_sol = dispatch_expect(
        &mut controller,
        &fixture,
        "getSolution",
        params.clone(),
        "solution",
    );
    assert!(hist_sol.get("leaderboardSubmissionId").is_none());

    // 6. Removed leaderboard & editorPractice commands are cleanly rejected offline
    let before_removed = fixture.calls.borrow().len();
    for removed in [
        "getLeaderboard",
        "reportLeaderboardResult",
        "openEditorPractice",
        "updateEditorPractice",
        "closeEditorPractice",
    ] {
        let msg = dispatch_expect(&mut controller, &fixture, removed, json!({}), "message");
        assert_eq!(text(&msg, &["message"]), "不支持的操作");
    }
    assert_eq!(fixture.calls.borrow().len(), before_removed);

    // 7. Paper catalog (xingce & shenlun) + essay paper
    for cat in ["xingce", "shenlun"] {
        let catalog = dispatch_expect(
            &mut controller,
            &fixture,
            "getPaperCatalog",
            json!({ "category": cat, "requestId": "r" }),
            "paperCatalog",
        );
        assert_eq!(number(&catalog, 0, &["total"]), 1);
        assert!(!flag(&catalog, &["hasMore"]));
        assert_eq!(text(&catalog, &["requestId"]), "r");
    }
    let essay = dispatch_expect(
        &mut controller,
        &fixture,
        "getShenlunPaper",
        json!({ "paperId": "13", "key": "key", "checkId": "check" }),
        "shenlunPaper",
    );
    assert!(at(&essay, &["paper", "solutions"]).is_array());

    // 8. Error practice & collection practice + grading across WASM reclaim
    let practice = dispatch_expect(
        &mut controller,
        &fixture,
        "getErrorPracticeQuestion",
        json!({ "categoryId": 1, "limit": 10 }),
        "errorPracticeQuestion",
    );
    assert_eq!(number(&practice, 0, &["errorPagination", "total"]), 12);
    assert!(array(&practice, &["questions"])[0].get("solution").is_none());

    let collect = dispatch_expect(
        &mut controller,
        &fixture,
        "getCollectionPracticeQuestion",
        json!({ "fallbackQuestionIds": [10] }),
        "collectionPracticeQuestion",
    );
    assert_eq!(
        text(&array(&collect, &["solutions"])[0], &["collectionState"]),
        "collected"
    );

    // Simulate WASM idle reclaim with a fresh Controller restoring from storage
    let mut restored_controller = Controller::new();
    let grade_err = json!({
        "practiceSession": at(&practice, &["practiceSession"]),
        "attempts": { "100": { "choice": "1", "time": 3 } }
    });
    let graded = dispatch_expect(
        &mut restored_controller,
        &fixture,
        "gradePractice",
        grade_err,
        "practiceGraded",
    );
    assert_eq!(number(&graded, 0, &["correctCount"]), 1);
    let last_call = fixture.calls.borrow().last().cloned().unwrap();
    assert_eq!(last_call.method, "DELETE");
    assert!(last_call.url.contains("/errors/100?"));

    // Collection grading must NEVER delete from errors
    let before_collect_grade = fixture.calls.borrow().len();
    let grade_collect = json!({
        "practiceSession": at(&collect, &["practiceSession"]),
        "attempts": { "100": { "choice": "1", "time": 3 } }
    });
    dispatch_expect(
        &mut restored_controller,
        &fixture,
        "gradePractice",
        grade_collect,
        "practiceGraded",
    );
    assert_eq!(fixture.calls.borrow().len(), before_collect_grade);

    // 9. Interview detail & media annotations
    let interview = dispatch_expect(
        &mut restored_controller,
        &fixture,
        "getSydwmsInterviewDetail",
        json!({ "category": "gwyms", "keypointId": 1, "questionIndex": 9 }),
        "sydwmsInterviewDetail",
    );
    assert_eq!(number(&interview, 0, &["questionIndex"]), 1);
    assert_eq!(
        text(
            &array(&array(&interview, &["episodes"])[0], &["media"])[0],
            &["playbackUrl"]
        ),
        "https://vod.fbstatic.cn/test.m3u8"
    );

    // 10. Choice parsing
    assert_eq!(choice(&json!("10"), true), vec![0, 1]);
    assert_eq!(choice(&json!(0), false), vec![0]);

    // 11. Browser link restrictions
    dispatch_expect(
        &mut restored_controller,
        &fixture,
        "openInBrowser",
        json!({ "url": "http://example.com" }),
        "message",
    );
    assert!(fixture.opened.borrow().is_empty());
    restored_controller.dispatch(
        &fixture,
        &fixture,
        &json!({ "command": "openInBrowser", "postData": { "url": "https://www.fenbi.com/" } }),
    );
    assert_eq!(fixture.opened.borrow().as_slice(), ["https://www.fenbi.com/"]);
}

#[test]
fn url_and_media_security_boundaries() {
    for bad in [
        "https://tiku.fenbi.com.evil.invalid/q",
        "file:///tmp/private",
        "https://user@tiku.fenbi.com/q",
        "https://tiku.fenbi.com:8443/q",
    ] {
        assert!(content_uri(bad).is_err(), "content_uri must reject {bad}");
        assert!(image_uri(bad).is_err(), "image_uri must reject {bad}");
        assert!(media_uri(bad).is_err(), "media_uri must reject {bad}");
    }
    assert!(image_uri("https://img.fbcontent.cn/a/b.png").is_ok());
    assert!(media_uri("https://vod.fbstatic.cn/s/list.m3u8").is_ok());
    assert!(media_uri("https://tiku.fenbi.com/s/list.m3u8").is_err());

    let rewritten = media::rewrite_playlist(
        "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\nseg.ts\nhttps://evil.invalid/x.ts\n",
        &Url::parse("https://vod.fbstatic.cn/s/list.m3u8").unwrap(),
    );
    assert!(rewritten.contains("URI=\"https://vod.fbstatic.cn/s/key\""));
    assert!(rewritten.contains("https://vod.fbstatic.cn/s/seg.ts"));
    assert!(rewritten.contains("about:blank"));

    let fixture = Fixture::new();
    let mut cache = ImageCache::default();
    let first = media::fetch_image(&fixture, &mut cache, "https://img.fbstatic.cn/q.png").unwrap();
    assert!(first.starts_with("data:image/png;base64,"));
    let second = media::fetch_image(&fixture, &mut cache, "https://img.fbstatic.cn/q.png").unwrap();
    assert_eq!(first, second);
    // Cached: only 1 network call, never with cookie
    assert_eq!(fixture.calls.borrow().len(), 1);
    assert!(!fixture.calls.borrow()[0].with_cookie);

    // SVG rejected to prevent script injection
    assert!(media::fetch_image(&fixture, &mut cache, "https://img.fbstatic.cn/bad.svg").is_err());

    // Media fetch cookie isolation: live.fenbi.com gets cookie, vod.fbstatic.cn does not
    let live_res = media::fetch_media(&fixture, "https://live.fenbi.com/a/list.m3u8", None).unwrap();
    assert_eq!(live_res["isPlaylist"], true);
    assert!(fixture.calls.borrow().last().unwrap().with_cookie);

    let vod_res = media::fetch_media(
        &fixture,
        "https://vod.fbstatic.cn/a/seg.ts",
        Some("bytes=0-100"),
    )
    .unwrap();
    assert_eq!(vod_res["isPlaylist"], false);
    let vod_call = fixture.calls.borrow().last().unwrap().clone();
    assert!(!vod_call.with_cookie);
    assert!(
        vod_call
            .headers
            .iter()
            .any(|(k, v)| k == "Range" && v == "bytes=0-100")
    );
}

#[test]
fn mock_host_plugin_commands_and_webview_roundtrip() {
    let host = MockHost::install().with_capabilities(&[
        "storage",
        "secrets",
        "net:*.fenbi.com",
        "net:*.fbstatic.cn",
    ]);
    host.declare_secret("cookie");

    let mut plugin = FenbiPlugin::default();

    // Reveal tool window command
    plugin.run_command("open", &host.invocation(), None).unwrap();
    assert_eq!(host.revealed_views(), vec![VIEW_ID.to_owned()]);

    // Set cookie via interactive command
    host.answer_next_prompt(Some(&["sess=abc123"]));
    let msg = plugin
        .run_command("set-cookie", &host.invocation(), None)
        .unwrap();
    assert!(msg.unwrap().contains("钥匙串"));

    // Stub Fenbi HTTP endpoints via MockHost::on_fetch and verify cookie isolation
    host.on_fetch(|req: &HttpRequest| {
        let parsed = Url::parse(&req.url).unwrap();
        let has_cookie = req
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("cookie") && v == "sess=abc123");
        if parsed.host_str() == Some("tiku.fenbi.com") {
            assert!(has_cookie, "tiku.fenbi.com must receive expanded cookie secret");
        } else if parsed.host_str() == Some("static.fbstatic.cn") {
            assert!(!has_cookie, "CDN host must NOT receive cookie");
        }
        let body = if parsed.path().ends_with("/categories") {
            r#"[{"id":1,"name":"言语理解","count":5,"answerCount":1,"children":[]}]"#
        } else if parsed.path().ends_with("/category-exercises-unfinished") {
            r#"{}"#
        } else if parsed.path().ends_with("/getCourseSetFavoriteQuiz") {
            r#"{"data":{"currentQuizVO":{"quizId":1},"favoriteQuizVO":[{"id":1,"name":"国考"}],"courseVOList":[{"prefix":"xingce"}]}}"#
        } else {
            r#"{"code":0}"#
        };
        Ok(HttpResponse {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body: body.as_bytes().to_vec(),
        })
    });

    plugin
        .handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"rpcId":7,"command":"pageInit","postData":{"categoryId":"xingce"}}"#.into()),
            &host.invocation(),
        )
        .unwrap();

    let messages = host.view_messages();
    let (_, last_msg) = messages.last().expect("view reply");
    let reply: Value = serde_json::from_str(last_msg).unwrap();
    assert_eq!(reply["rpcId"], 7);
    let events = reply["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["command"] == "accountStatus" && e["data"]["signedIn"] == true));
    assert!(events.iter().any(|e| {
        e["command"] == "init" && e["data"]["favoriteQuizLocationName"] == "国考"
    }));

    // Toggle disguise command pushes action event
    plugin
        .run_command("toggle-disguise", &host.invocation(), None)
        .unwrap();
    let (_, pushed) = host.view_messages().last().cloned().unwrap();
    let pushed_json: Value = serde_json::from_str(&pushed).unwrap();
    assert_eq!(pushed_json["push"]["action"], "toggleDisguise");
}

#[test]
fn direct_cookie_save_clear_and_status_contracts() {
    let fixture = Fixture::new();
    *fixture.signed.borrow_mut() = false;
    let mut controller = Controller::new();

    // 1. Status check when unsigned
    let status = dispatch_expect(
        &mut controller,
        &fixture,
        "checkAccountStatus",
        json!({}),
        "accountStatus",
    );
    assert!(!flag(&status, &["signedIn"]));

    // 2. Reject empty or non-ASCII cookies without touching signed state
    let empty_res = dispatch_expect(
        &mut controller,
        &fixture,
        "saveCookie",
        json!({ "cookie": "  \r\n  " }),
        "cookieSaveResult",
    );
    assert!(!flag(&empty_res, &["ok"]));
    assert!(text(&empty_res, &["message"]).contains("不能为空"));
    assert!(!*fixture.signed.borrow());

    let bad_res = dispatch_expect(
        &mut controller,
        &fixture,
        "saveCookie",
        json!({ "cookie": "sess=非法字符" }),
        "cookieSaveResult",
    );
    assert!(!flag(&bad_res, &["ok"]));
    assert!(text(&bad_res, &["message"]).contains("非法字符"));

    // 3. Detect silent keychain write failure (signed_in remains false after set_cookie)
    *fixture.keychain_drop_write.borrow_mut() = true;
    let drop_res = dispatch_expect(
        &mut controller,
        &fixture,
        "saveCookie",
        json!({ "cookie": "sess=abc; userid=1" }),
        "cookieSaveResult",
    );
    assert!(!flag(&drop_res, &["ok"]));
    assert!(text(&drop_res, &["message"]).contains("钥匙串"));
    *fixture.keychain_drop_write.borrow_mut() = false;

    // 4. Normalize Cookie: prefix and newlines on save, emit accountStatus + cookieSaveResult + cookieUpdated
    let events = controller.dispatch(
        &fixture,
        &fixture,
        &json!({
            "command": "saveCookie",
            "postData": { "cookie": "  Cookie: sess=abc123;\r\n userid=42 \n" }
        }),
    );
    assert_eq!(
        fixture.saved_cookie.borrow().as_deref(),
        Some("sess=abc123; userid=42")
    );
    assert!(events.iter().any(|e| text(e, &["command"]) == "accountStatus" && flag(e, &["data", "signedIn"])));
    assert!(events.iter().any(|e| text(e, &["command"]) == "cookieSaveResult" && flag(e, &["data", "ok"])));
    assert!(events.iter().any(|e| text(e, &["command"]) == "cookieUpdated" && flag(e, &["data", "signedIn"])));
    assert!(!events.iter().any(|e| text(e, &["command"]) == "message"));

    // 5. Direct clear resets signed state and emits cookieUpdated
    let cleared = controller.dispatch(
        &fixture,
        &fixture,
        &json!({ "command": "clearCookieDirect", "postData": {} }),
    );
    assert!(!*fixture.signed.borrow());
    assert!(cleared.iter().any(|e| text(e, &["command"]) == "accountStatus" && !flag(e, &["data", "signedIn"])));
    assert!(cleared.iter().any(|e| text(e, &["command"]) == "cookieSaveResult" && flag(e, &["data", "ok"])));
    assert!(cleared.iter().any(|e| text(e, &["command"]) == "cookieUpdated" && !flag(e, &["data", "signedIn"])));

    // 6. Full FenbiPlugin ViewEvent::Message roundtrip for saveCookie & clearCookieDirect via MockHost
    let host = MockHost::install().with_capabilities(&["storage", "secrets"]);
    host.declare_secret("cookie");
    let mut plugin = FenbiPlugin::default();

    plugin
        .handle(
            VIEW_ID,
            ViewEvent::Message(
                r#"{"rpcId":21,"command":"saveCookie","postData":{"cookie":"Cookie: sess=mock; userid=9\n"}}"#.into(),
            ),
            &host.invocation(),
        )
        .unwrap();
    let (_, raw_reply) = host.view_messages().last().cloned().expect("saveCookie reply");
    let reply: Value = serde_json::from_str(&raw_reply).unwrap();
    assert_eq!(reply["rpcId"], 21);
    let evts = reply["events"].as_array().unwrap();
    assert!(evts.iter().any(|e| e["command"] == "cookieSaveResult" && e["data"]["ok"] == true));
    assert!(evts.iter().any(|e| e["command"] == "accountStatus" && e["data"]["signedIn"] == true));

    plugin
        .handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"rpcId":22,"command":"clearCookieDirect","postData":{}}"#.into()),
            &host.invocation(),
        )
        .unwrap();
    let (_, raw_clear) = host.view_messages().last().cloned().expect("clearCookieDirect reply");
    let clear_reply: Value = serde_json::from_str(&raw_clear).unwrap();
    assert_eq!(clear_reply["rpcId"], 22);
    let clear_evts = clear_reply["events"].as_array().unwrap();
    assert!(clear_evts.iter().any(|e| e["command"] == "accountStatus" && e["data"]["signedIn"] == false));
}

#[test]
fn home_categories_unwraps_base_keypoint_vos_and_falls_back_to_legacy() {
    struct HomeCategoriesTransport {
        home_response: RefCell<Result<Value, String>>,
        calls: RefCell<Vec<String>>,
    }

    impl Transport for HomeCategoriesTransport {
        fn call_json(
            &self,
            _method: &str,
            url: &str,
            _body: Option<&Value>,
        ) -> Result<Value, String> {
            self.calls.borrow_mut().push(url.to_owned());
            let parsed = Url::parse(url).map_err(|e| e.to_string())?;
            let path = parsed.path();
            if path.ends_with("/getCurrent") {
                return Ok(json!({ "data": { "examCategoryId": 1000187 } }));
            }
            if path.ends_with("/categories/home") {
                return self.home_response.borrow().clone();
            }
            if path.ends_with("/categories") {
                return Ok(json!([{
                    "id": 99,
                    "name": "旧接口知识点",
                    "count": 10,
                    "answerCount": 2,
                    "children": []
                }]));
            }
            if path.ends_with("/category-exercises-unfinished") {
                return Ok(json!({}));
            }
            if path.ends_with("/getCourseSetFavoriteQuiz") {
                return Ok(json!({
                    "data": {
                        "currentQuizVO": { "quizId": 31 },
                        "favoriteQuizVO": [{ "id": 31, "name": "江苏省考（A类）" }],
                        "courseVOList": [{ "prefix": "xingce" }]
                    }
                }));
            }
            Ok(json!({ "code": 0 }))
        }

        fn call_form(&self, _url: &str, _form_body: &str) -> Result<Value, String> {
            Ok(json!({}))
        }

        fn fetch_raw(
            &self,
            _url: &str,
            _headers: &[(String, String)],
            _with_cookie: bool,
            _timeout_ms: u32,
        ) -> Result<RawResponse, String> {
            Err("unused".to_owned())
        }
    }

    let env = Fixture::new();
    let mut controller = Controller::new();

    // 1. Primary path: /categories/home with examcatid returns wrapped data.baseKeypointVOS
    let transport = HomeCategoriesTransport {
        home_response: RefCell::new(Ok(json!({
            "code": 1,
            "data": {
                "baseKeypointVOS": [
                    {
                        "id": 833060,
                        "name": "政治理论",
                        "count": 2515,
                        "answerCount": 0,
                        "children": [
                            {
                                "id": 625954,
                                "name": "马克思主义",
                                "count": 390,
                                "answerCount": 0,
                                "children": null
                            }
                        ]
                    },
                    {
                        "id": 1002,
                        "name": "数量关系",
                        "count": 3971,
                        "answerCount": 30,
                        "children": []
                    }
                ],
                "version": "31_ex_4421216816_35254",
                "showStyle": 0
            },
            "msg": "获取成功"
        }))),
        calls: RefCell::new(Vec::new()),
    };

    let events = controller.dispatch(
        &transport,
        &env,
        &json!({ "command": "pageInit", "postData": { "categoryId": "xingce" } }),
    );
    let init_data = events
        .iter()
        .find(|e| text(e, &["command"]) == "init")
        .map(|e| at(e, &["data"]))
        .expect("init event");
    let menu = array(init_data, &["menu"]);
    assert_eq!(menu.len(), 2);
    assert_eq!(text(&menu[0], &["name"]), "政治理论");
    assert_eq!(text(&menu[1], &["name"]), "数量关系");
    assert_eq!(number(&menu[1], 0, &["answerCount"]), 30);
    assert!(transport.calls.borrow().iter().any(|u| {
        u.contains("/api/xingce/categories/home?")
            && u.contains("filter=keypoint")
            && u.contains("kav=131")
            && u.contains("gav=2")
            && u.contains("examcatid=1000187")
    }));
    assert!(
        !transport
            .calls
            .borrow()
            .iter()
            .any(|u| u.contains("/api/xingce/categories?")),
        "legacy /categories should not be called when /categories/home succeeds"
    );

    // 2. Fallback path: /categories/home returns error or empty list -> falls back to legacy /categories
    *transport.home_response.borrow_mut() = Err("HTTP 404".to_owned());
    transport.calls.borrow_mut().clear();
    let fallback_events = controller.dispatch(
        &transport,
        &env,
        &json!({ "command": "pageInit", "postData": { "categoryId": "xingce" } }),
    );
    let fallback_init = fallback_events
        .iter()
        .find(|e| text(e, &["command"]) == "init")
        .map(|e| at(e, &["data"]))
        .expect("fallback init event");
    let fallback_menu = array(fallback_init, &["menu"]);
    assert_eq!(fallback_menu.len(), 1);
    assert_eq!(text(&fallback_menu[0], &["name"]), "旧接口知识点");
    assert!(
        transport
            .calls
            .borrow()
            .iter()
            .any(|u| u.contains("/api/xingce/categories?filter=keypoint"))
    );
}

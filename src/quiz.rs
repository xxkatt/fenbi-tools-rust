use crate::json_util::{
    array, at, choice, first, ids, need, now_millis, number, text, url_encode, query,
};
use crate::remote::{COMB, HOME, NOW, OLD, TIKU, Transport, content_uri};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const CATEGORIES: &[&str] = &[
    "xingce", "shenlun", "gazj", "syzc", "sydw", "zhyynl", "sydwms", "gwyms",
];

pub fn category(value: &str) -> Result<&'static str, String> {
    if value.is_empty() {
        return Ok("xingce");
    }
    CATEGORIES
        .iter()
        .copied()
        .find(|c| *c == value)
        .ok_or_else(|| "不支持的科目".to_owned())
}

pub fn is_essay(cat: &str) -> bool {
    matches!(cat, "shenlun" | "zhyynl" | "sydwms" | "gwyms")
}

pub fn api(cat: &str) -> Result<String, String> {
    Ok(format!("{TIKU}/api/{}", category(cat)?))
}

pub fn add_query(url: &str, suffix: &str) -> String {
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}{suffix}")
}

pub fn user_quiz(action: &str, suffix: &str) -> String {
    format!("{TIKU}/activity/userquiz/{action}?{suffix}")
}

pub fn selector(cat: &str, key: &str) -> String {
    format!(
        "{}&{COMB}",
        query(&[("key", key.to_owned()), ("routecs", cat.to_owned())])
    )
}

pub fn exercise(action: &str) -> String {
    format!("{TIKU}/combine/exercise/{action}?")
}

pub fn optional_get(transport: &dyn Transport, url: &str) -> Value {
    transport.call_json("GET", url, None).unwrap_or(Value::Null)
}

pub fn init(transport: &dyn Transport, cat: &str, signed_in: bool) -> Result<Value, String> {
    let cat = category(cat)?;
    let mut out = Map::new();
    out.insert("categoryId".into(), json!(cat));
    out.insert("favoriteQuizLocationName".into(), json!(""));
    out.insert("favoriteQuizCoursePrefixes".into(), json!([]));
    out.insert("menu".into(), json!([]));
    out.insert("cacheResult".into(), json!({}));
    if !signed_in {
        return Ok(Value::Object(out));
    }

    let fav = if matches!(cat, "syzc" | "sydw" | "zhyynl" | "sydwms") {
        "sydw"
    } else {
        "xingce"
    };
    let fav_res = optional_get(
        transport,
        &user_quiz("getCourseSetFavoriteQuiz", &format!("courseSetPrefix={fav}&{NOW}")),
    );
    let info = if at(&fav_res, &["data"]).is_object() {
        at(&fav_res, &["data"])
    } else {
        &fav_res
    };
    let quiz_id = text(info, &["currentQuizVO", "quizId"]);
    let fav_exam = first(
        at(info, &["currentQuizVO"]),
        &["examCategoryId", "examCatId"],
    );
    let mut prefixes = Vec::new();
    let mut seen_prefixes = HashSet::new();
    for item in array(info, &["courseVOList"]) {
        let p = text(item, &["prefix"]);
        if !p.is_empty() && seen_prefixes.insert(p.clone()) {
            prefixes.push(p);
        }
    }
    if quiz_id == "1231" && seen_prefixes.insert("gazj".to_owned()) {
        prefixes.push("gazj".to_owned());
    }
    for item in array(info, &["favoriteQuizVO"]) {
        if text(item, &["id"]) == quiz_id {
            out.insert(
                "favoriteQuizLocationName".into(),
                at(item, &["name"]).clone(),
            );
            break;
        }
    }
    out.insert("favoriteQuizCoursePrefixes".into(), json!(prefixes));

    let prefix = if cat == "zhyynl" { "sydw" } else { cat };
    let menu = fetch_menu(transport, cat, &fav_exam)?;
    let cache = transport.call_json(
        "GET",
        &format!("{}/category-exercises-unfinished?{OLD}", api(prefix)?),
        None,
    )?;
    out.insert("menu".into(), Value::Array(menu));
    out.insert("cacheResult".into(), cache);
    Ok(Value::Object(out))
}

fn extract_menu_nodes(value: &Value) -> Vec<Value> {
    if let Some(items) = value.as_array() {
        return items.clone();
    }
    const PATHS: &[&[&str]] = &[
        &["data", "baseKeypointVOS"],
        &["baseKeypointVOS"],
        &["data", "categories"],
        &["data", "datas"],
        &["data", "list"],
        &["data"],
        &["categories"],
        &["datas"],
        &["list"],
    ];
    for path in PATHS {
        let items = array(value, path);
        if !items.is_empty() {
            return items.to_vec();
        }
    }
    Vec::new()
}

fn fetch_menu(
    transport: &dyn Transport,
    cat: &str,
    fallback_exam: &str,
) -> Result<Vec<Value>, String> {
    let base = api(cat)?;
    match cat {
        "shenlun" => {
            let raw = transport.call_json("GET", &format!("{base}/pdpg/categories?{OLD}"), None)?;
            Ok(extract_menu_nodes(&raw))
        }
        "zhyynl" => {
            let raw = transport.call_json(
                "GET",
                &format!("{base}/etRuleQuestion/categories?{OLD}"),
                None,
            )?;
            Ok(extract_menu_nodes(&raw))
        }
        "sydwms" | "gwyms" => {
            let raw = transport.call_json(
                "GET",
                &format!("{base}/categories?filter=giant&{NOW}"),
                None,
            )?;
            Ok(extract_menu_nodes(&raw))
        }
        _ => {
            let current = optional_get(
                transport,
                &format!("{TIKU}/activity/userexamcategory/getCurrent?{NOW}"),
            );
            let mut exam = text(&current, &["data", "examCategoryId"]);
            if exam.is_empty() {
                exam = text(&current, &["examCategoryId"]);
            }
            if exam.is_empty() {
                exam = fallback_exam.to_owned();
            }
            let mut home_url =
                format!("{base}/categories/home?filter=keypoint&{HOME}&deviceId=&gav=2&apcId=0");
            if !exam.is_empty() {
                home_url.push('&');
                home_url.push_str(&query(&[("examcatid", exam)]));
            }
            let home_result = transport.call_json("GET", &home_url, None);
            if let Ok(raw) = &home_result {
                let nodes = extract_menu_nodes(raw);
                if !nodes.is_empty() {
                    return Ok(nodes);
                }
            }
            let legacy_url = format!("{base}/categories?filter=keypoint&{OLD}");
            match transport.call_json("GET", &legacy_url, None) {
                Ok(raw) => Ok(extract_menu_nodes(&raw)),
                Err(legacy_err) => {
                    if home_result.is_ok() {
                        Ok(Vec::new())
                    } else {
                        Err(legacy_err)
                    }
                }
            }
        }
    }
}

pub fn static_doc(
    transport: &dyn Transport,
    envelope: &Value,
    cat: &str,
    extra: &str,
    paper: bool,
) -> Result<Map<String, Value>, String> {
    let source = at(envelope, &["data", "staticUrl"]);
    let mut last_err = "未取得可访问的内容地址，请检查登录或会员权限".to_owned();
    for entry in array(source, &["urls"]) {
        let raw = text(entry, &[]);
        let attempt = (|| -> Result<Map<String, Value>, String> {
            let uri = content_uri(&raw)?;
            let mut url = uri.as_str().to_owned();
            if !paper || number(source, 0, &["type"]) == 1 {
                let tail = if paper { extra } else { COMB };
                url = add_query(&url, &format!("routecs={cat}&type=1&{tail}"));
            }
            let doc = transport.call_json("GET", &url, None)?;
            let Value::Object(map) = doc else {
                return Err("内容中没有题目".to_owned());
            };
            let has_items = map.get("questions").is_some_and(Value::is_array)
                || map.get("solutions").is_some_and(Value::is_array);
            if !has_items {
                return Err("内容中没有题目".to_owned());
            }
            Ok(map)
        })();
        match attempt {
            Ok(doc) => return Ok(doc),
            Err(err) => last_err = err,
        }
    }
    Err(last_err)
}

pub fn load(
    transport: &dyn Transport,
    mode: &str,
    cat: &str,
    params: &Value,
) -> Result<Value, String> {
    let cat = category(cat)?;
    let mut key = text(params, &["combineKey"]);
    let mut difficulty = Value::Null;
    let raw_scope = number(params, 0, &["yearScope"]);
    let scope = if raw_scope == 5 || raw_scope == 10 {
        raw_scope
    } else {
        0
    };
    if mode == "getSmartQuestion" {
        transport.call_json(
            "POST",
            &user_quiz("updateUserTemplateInfo", &format!("yearScope={scope}&{NOW}")),
            Some(&json!({})),
        )?;
    }
    if key.trim().is_empty() {
        let form = match mode {
            "getRealQuestion" => query(&[
                ("type", "1".into()),
                ("exerciseTimeMode", "2".into()),
                ("paperId", need(params, "paperId")?),
            ]),
            "getSmartQuestion" => query(&[
                ("type", "2".into()),
                ("exerciseTimeMode", "2".into()),
                ("yearScope", scope.to_string()),
            ]),
            "getQuickQuestion" => {
                query(&[("type", "3".into()), ("exerciseTimeMode", "2".into())])
            }
            _ => {
                let info_res =
                    transport.call_json("GET", &user_quiz("getUserQuestionInfo", OLD), None)?;
                let info = at(&info_res, &["data"]);
                let limit = if is_essay(cat) {
                    1
                } else {
                    number(info, 15, &["questionCount"])
                };
                query(&[
                    ("type", "3".into()),
                    ("exerciseTimeMode", "2".into()),
                    ("keypointId", need(params, "id")?),
                    ("limit", limit.to_string()),
                    ("yearScope", text(info, &["yearScope"])),
                    ("correctRatioLow", text(info, &["correctRatioLow"])),
                    ("correctRatioHigh", text(info, &["correctRatioHigh"])),
                ])
            }
        };
        let suffix = if mode == "getSmartQuestion" { NOW } else { OLD };
        let res = transport.call_form(&format!("{}/exercises?{suffix}", api(cat)?), &form)?;
        key = need(&res, "key")?;
        difficulty = at(&res, &["sheet", "difficulty"]).clone();
    }

    let envelope = transport.call_json(
        "GET",
        &format!("{}format=html&{}", exercise("getExercise"), selector(cat, &key)),
        None,
    )?;
    let mut doc = static_doc(transport, &envelope, cat, "", false)?;
    enrich(transport, &mut doc, at(&envelope, &["data"]), cat, "questions");
    doc.insert("combineKey".into(), json!(key));
    doc.insert("combinKey".into(), json!(key));
    let ex_id = at(&envelope, &["data", "ancientExerciseId", "id"]);
    if !ex_id.is_null() {
        doc.insert("exerciseId".into(), ex_id.clone());
    }
    let final_diff = if difficulty.is_null() {
        at(&envelope, &["data", "sheet", "difficulty"]).clone()
    } else {
        difficulty
    };
    if !final_diff.is_null() {
        doc.insert("difficulty".into(), final_diff);
    }
    Ok(Value::Object(doc))
}

pub fn enrich(
    transport: &dyn Transport,
    doc: &mut Map<String, Value>,
    data: &Value,
    cat: &str,
    list_key: &str,
) {
    let materials: Vec<Value> = doc
        .get("materials")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut by_key: HashMap<String, Value> = HashMap::new();
    for material in &materials {
        let gid = text(material, &["globalId"]);
        if !gid.is_empty() {
            by_key.insert(gid, material.clone());
        }
    }

    let mut nodes: Vec<Value> = Vec::new();
    if let Some(card) = doc.get("card") {
        for chapter in array(card, &["children"]) {
            for child in array(chapter, &["children"]) {
                nodes.push(child.clone());
            }
        }
    }

    let request_key = text(data, &["switchVO", "requestKey"]);
    let meta = if list_key == "solutions" && !is_essay(cat) && !request_key.trim().is_empty() {
        let url = format!(
            "{TIKU}/combine/question/getMeta?{}&{NOW}",
            query(&[
                ("requestKey", request_key),
                ("routecs", cat.to_owned())
            ])
        );
        at(&optional_get(transport, &url), &["data"]).clone()
    } else {
        Value::Null
    };

    let mut seen = HashSet::new();
    let mut aligned = Vec::new();

    let mut items = doc
        .get(list_key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    for (index, item) in items.iter_mut().enumerate() {
        let Some(obj) = item.as_object_mut() else {
            aligned.push(Value::Null);
            continue;
        };
        let mut keys: Vec<Value> = nodes
            .get(index)
            .map(|n| array(n, &["materialKeys"]).to_vec())
            .unwrap_or_default();
        if keys.is_empty() {
            keys = obj
                .get("materialKeys")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
        }
        let mut parts: Vec<Value> = Vec::new();
        for id in &keys {
            let k = text(id, &[]);
            if let Some(material) = by_key.get(&k) {
                parts.push(material.clone());
            }
        }
        if parts.is_empty()
            && let Some(indexes) = obj.get("materialIndexes").and_then(Value::as_array)
        {
            for idx in indexes {
                let offset = number(idx, -1, &[]);
                if offset >= 0
                    && let Some(m) = materials.get(offset as usize)
                {
                    parts.push(m.clone());
                }
            }
        }
        let content_parts: Vec<String> = parts
            .iter()
            .map(|p| text(p, &["content"]))
            .filter(|s| !s.is_empty())
            .collect();
        let has_existing_content = obj
            .get("materialContent")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty());
        if !has_existing_content && !content_parts.is_empty() {
            obj.insert(
                "materialContent".into(),
                Value::String(content_parts.join("<br>")),
            );
        }
        if let Some(first_part) = parts.first() {
            let dedup_key = format!(
                "{}:{}",
                text(first_part, &["globalId"]),
                text(first_part, &["content"])
            );
            if seen.insert(dedup_key) {
                aligned.push(first_part.clone());
            } else {
                aligned.push(Value::Null);
            }
        } else {
            aligned.push(Value::Null);
        }

        let gid = obj
            .get("globalId")
            .map(|v| text(v, &[]))
            .unwrap_or_default();
        if !gid.is_empty() {
            let ans_entry = at(data, &["userAnswers", &gid]);
            let ans = at(ans_entry, &["answer"]);
            if !ans.is_null() {
                obj.insert("userAnswer".into(), ans.clone());
            }
            let ans_time = at(ans_entry, &["time"]);
            if !ans_time.is_null() {
                obj.insert("answerTime".into(), ans_time.clone());
            }
            let item_meta = at(&meta, &[&gid]);
            if !item_meta.is_null() {
                obj.insert("meta".into(), item_meta.clone());
            }
        }
    }

    collections(transport, &mut items, at(data, &["switchVO"]), cat);
    doc.insert(list_key.to_owned(), Value::Array(items));
    doc.insert("materials".into(), Value::Array(aligned));
}

pub fn collections(
    transport: &dyn Transport,
    items: &mut [Value],
    settings: &Value,
    cat: &str,
) {
    let flags = at(settings, &["flags"]);
    let unsupported = flags.is_array() && !ids(flags).iter().any(|f| f == "collect");
    let request = text(settings, &["requestKey"]);
    let collected = if unsupported || request.trim().is_empty() {
        Value::Null
    } else {
        let url = format!(
            "{TIKU}/combine/collect/getCollect?{}&{NOW}",
            query(&[
                ("requestKey", request),
                ("routecs", cat.to_owned())
            ])
        );
        at(&optional_get(transport, &url), &["data", "ids"]).clone()
    };
    if !unsupported && !collected.is_array() {
        return;
    }
    let collected_set: HashSet<String> = ids(&collected).into_iter().collect();
    for item in items.iter_mut() {
        if let Some(obj) = item.as_object_mut() {
            let state = if unsupported {
                "unsupported"
            } else {
                let gid = obj
                    .get("globalId")
                    .map(|v| text(v, &[]))
                    .unwrap_or_default();
                if collected_set.contains(&gid) {
                    "collected"
                } else {
                    "notCollected"
                }
            };
            obj.insert("collectionState".into(), Value::String(state.to_owned()));
        }
    }
}

pub fn answer(
    transport: &dyn Transport,
    failed_answers: &mut HashMap<String, HashSet<String>>,
    cat: &str,
    params: &Value,
    save: bool,
) -> Result<(), String> {
    let cat = category(cat)?;
    let id = first(params, &["globalId", "id"]);
    let key = text(params, &["combineKey"]);
    let now = now_millis();
    let mut seconds = number(params, 0, &["time"]).max(0);
    if params.get("time").is_none()
        && let Ok(start) = text(params, &["startTime"]).parse::<u64>()
    {
        seconds = (now.saturating_sub(start) / 1000) as i64;
    }

    if save {
        need(params, "combineKey")?;
        need(params, "globalId")?;
        let ans_obj = if is_essay(cat) {
            json!({ "type": 204, "answer": text(params, &["answer"]) })
        } else {
            json!({ "type": 201, "choice": text(params, &["answer"]) })
        };
        let payload = json!([{ "answer": ans_obj, "key": id, "time": seconds }]);
        let url = format!("{}{}", exercise("incrUpdate"), selector(cat, &key));
        match transport.call_json("POST", &url, Some(&payload)) {
            Ok(_) => {
                if let Some(set) = failed_answers.get_mut(&key) {
                    set.remove(&id);
                }
            }
            Err(err) => {
                failed_answers
                    .entry(key.clone())
                    .or_default()
                    .insert(id.clone());
                return Err(err);
            }
        }
    }

    if !id.trim().is_empty() {
        let qid_str = if id.chars().all(|c| c.is_ascii_digit()) {
            id.clone()
        } else {
            first(params, &["id"])
        };
        if let Ok(qid) = qid_str.parse::<i64>() {
            let ex_id = at(params, &["exerciseId"]);
            let ex_val = if ex_id.is_null() {
                json!(0)
            } else {
                ex_id.clone()
            };
            let study_ms = (seconds as u64).saturating_mul(1000);
            let start_ms = now.saturating_sub(study_ms);
            let payload = json!([{
                "exerciseId": ex_val,
                "questionId": qid,
                "startTime": start_ms,
                "studyTime": study_ms,
                "subType": 1,
                "tikuPrefix": cat,
            }]);
            let _ = transport.call_json(
                "POST",
                &format!("{TIKU}/activity/report/studyTime?{COMB}"),
                Some(&payload),
            );
        }
    }
    Ok(())
}

pub fn solution(
    transport: &dyn Transport,
    failed_answers: &HashMap<String, HashSet<String>>,
    cat: &str,
    params: &Value,
    submit: bool,
) -> Result<Value, String> {
    let cat = category(cat)?;
    let key = need(params, "combineKey")?;
    if submit {
        if failed_answers
            .get(&key)
            .is_some_and(|set| !set.is_empty())
        {
            return Err("有答案未保存，请重新选择或保存后再交卷".to_owned());
        }
        let submit_res = transport.call_json(
            "POST",
            &format!("{}{}", exercise("submit"), selector(cat, &key)),
            Some(&json!({})),
        )?;
        if text(&submit_res, &["msg"]) == "needPayment" {
            return Err("此功能需要粉笔会员，请在官网查看权限".to_owned());
        }
    }

    let envelope = transport.call_json(
        "GET",
        &format!("{}format=html&{}", exercise("getSolution"), selector(cat, &key)),
        None,
    )?;
    let mut doc = static_doc(transport, &envelope, cat, "", false)?;
    enrich(transport, &mut doc, at(&envelope, &["data"]), cat, "solutions");

    let mut correct = 0usize;
    let mut answered = 0usize;
    let sol_len = doc
        .get("solutions")
        .and_then(Value::as_array)
        .map_or(0, |items| {
            for item in items {
                let multiple = number(item, 1, &["type"]) == 2;
                let actual = choice(at(item, &["userAnswer", "choice"]), multiple);
                if !actual.is_empty() {
                    answered += 1;
                    if actual == choice(at(item, &["correctAnswer", "choice"]), multiple) {
                        correct += 1;
                    }
                }
            }
            items.len()
        });

    doc.insert("answeredCount".into(), json!(answered));
    doc.insert("questionCount".into(), json!(sol_len));
    doc.insert("correctCount".into(), json!(correct));
    for field in ["totalTime", "difficulty"] {
        if let Some(val) = params.get(field)
            && !val.is_null()
        {
            doc.insert(field.into(), val.clone());
        }
    }

    let report_url = format!(
        "{}format=html&no_toast&{}&{NOW}",
        exercise("getReport"),
        query(&[("key", key), ("routecs", cat.to_owned())])
    );
    let report = optional_get(transport, &report_url);
    for sub in array(&report, &["data", "subReports"]) {
        if number(sub, -1, &["type"]) == 0 {
            let diff = at(sub, &["difficulty"]);
            if !diff.is_null() {
                doc.insert("difficulty".into(), diff.clone());
            }
        }
        if number(sub, -1, &["type"]) == 1 {
            let mut elapsed = 0i64;
            for course in array(sub, &["courseReports"]) {
                elapsed += number(course, 0, &["courseStat", "elapseTime"]);
            }
            doc.insert("totalTime".into(), json!(elapsed));
        }
    }

    Ok(Value::Object(doc))
}

pub fn remove_error_question(transport: &dyn Transport, cat: &str, key: &str) -> Result<(), String> {
    let url = format!("{}/errors/{}?{NOW}", api(cat)?, url_encode(key));
    transport.call_json("DELETE", &url, None)?;
    Ok(())
}

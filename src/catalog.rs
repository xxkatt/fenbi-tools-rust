use crate::json_util::{
    array, at, choice, clamp_i64, first, ids, need, now_millis, number, query, records, text,
    total, url_encode,
};
use crate::quiz::{self, api, collections, exercise, optional_get, remove_error_question, static_doc};
use crate::remote::{KE, NOW, TIKU, Transport, VIDEO, media_uri};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

pub const PRACTICE_PAGES_STORAGE_KEY: &str = "fenbi.practice_pages";
const MAX_STORED_PAGES: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReviewPage {
    pub session: String,
    pub category: String,
    pub collection: bool,
    pub document: Value,
}

#[derive(Default)]
pub struct PracticeStore {
    pages: VecDeque<ReviewPage>,
    seq: u64,
}

impl PracticeStore {
    pub fn load_from_json(&mut self, raw: Option<&str>) {
        if let Some(s) = raw
            && let Ok(list) = serde_json::from_str::<Vec<ReviewPage>>(s)
        {
            self.pages = list.into_iter().take(MAX_STORED_PAGES).collect();
        }
    }

    pub fn to_json(&self) -> Option<String> {
        serde_json::to_string(&self.pages).ok()
    }

    pub fn next_session_id(&mut self) -> String {
        self.seq = self.seq.wrapping_add(1);
        format!("ps-{}-{}", now_millis(), self.seq)
    }

    pub fn insert(&mut self, page: ReviewPage) {
        self.pages.retain(|p| p.session != page.session);
        while self.pages.len() >= MAX_STORED_PAGES {
            self.pages.pop_front();
        }
        self.pages.push_back(page);
    }

    pub fn get(&self, session: &str) -> Option<&ReviewPage> {
        self.pages.iter().find(|p| p.session == session)
    }

    pub fn remove(&mut self, session: &str) {
        self.pages.retain(|p| p.session != session);
    }
}

fn fallback_get(transport: &dyn Transport, first_url: &str, second_url: &str) -> Result<Value, String> {
    match transport.call_json("GET", first_url, None) {
        Ok(v) => Ok(v),
        Err(_) => transport.call_json("GET", second_url, None),
    }
}

pub fn papers(transport: &dyn Transport, cat: &str, params: &Value) -> Result<Value, String> {
    let cat = quiz::category(cat)?;
    let page = number(params, 1, &["page"]).max(1);
    let size = clamp_i64(number(params, 12, &["pageSize"]), 1, 50);
    let mut label = text(params, &["labelId"]);
    let mut exam = text(params, &["examCatId"]);
    let base = api(if cat == "zhyynl" { "sydw" } else { cat })?;

    let mut labels = Vec::new();
    let mut paper_items = Vec::new();
    let result: Value;

    if cat == "shenlun" {
        if exam.is_empty() {
            let current = optional_get(
                transport,
                &format!("{TIKU}/activity/userexamcategory/getCurrent?{NOW}"),
            );
            exam = text(&current, &["data", "examCategoryId"]);
        }
        if label.is_empty() {
            label = "0".to_owned();
        }
        let extra = format!("{NOW}&{}", query(&[("examcatid", exam.clone())]));
        labels.push(json!({ "id": "0", "name": "推荐" }));
        let raw_labels = transport.call_json("GET", &format!("{base}/subLabels/v2?{extra}"), None)?;
        for node in essay_labels(array(&raw_labels, &[])) {
            if text(&node, &["id"]) != "0" {
                labels.push(node);
            }
        }
        let endpoint = if label == "0" { "recommend" } else { "v2" };
        let q = query(&[
            ("toPage", (page - 1).to_string()),
            ("pageSize", size.to_string()),
            ("labelId", label),
        ]);
        result = transport.call_json(
            "GET",
            &format!("{base}/papers/{endpoint}?{q}&{extra}"),
            None,
        )?;
        if !at(&result, &["list"]).is_array() {
            return Err("申论试卷目录加载失败".to_owned());
        }
        for item in array(&result, &["list"]) {
            let mut obj = item.as_object().cloned().unwrap_or_default();
            let name = first(item, &["content", "name", "paperName", "sheetName"]);
            obj.insert("name".into(), Value::String(name));
            paper_items.push(Value::Object(obj));
        }
    } else {
        let raw_labels = fallback_get(
            transport,
            &format!("{base}/subLabels?{NOW}"),
            &format!("{base}/subLabels/v2?{NOW}"),
        )?;
        for mut item in records(&raw_labels, &["id", "labelId", "name", "title"]) {
            if !item.contains_key("id")
                && let Some(lid) = item.get("labelId").cloned()
            {
                item.insert("id".into(), lid);
            }
            let val = Value::Object(item.clone());
            let name = first(&val, &["name", "title", "labelName"]);
            item.insert("name".into(), Value::String(name));
            labels.push(Value::Object(item));
        }
        let q = query(&[
            ("toPage", (page - 1).to_string()),
            ("pageSize", size.to_string()),
            ("labelId", label),
        ]);
        result = fallback_get(
            transport,
            &format!("{base}/papers/?{q}"),
            &format!("{base}/papers/v2?{q}"),
        )?;
        for mut item in records(&result, &["id", "paperId", "name", "title", "paperName"]) {
            if !item.contains_key("id")
                && let Some(pid) = item.get("paperId").cloned()
            {
                item.insert("id".into(), pid);
            }
            let val = Value::Object(item.clone());
            let name = first(&val, &["name", "title", "paperName"]);
            item.insert("name".into(), Value::String(name));
            paper_items.push(Value::Object(item));
        }
    }

    let count = total(&result, -1);
    let has_more = if count < 0 {
        paper_items.len() as i64 >= size
    } else {
        page.saturating_mul(size) < count
    };
    let mut out = Map::new();
    let req_id = at(params, &["requestId"]);
    if !req_id.is_null() {
        out.insert("requestId".into(), req_id.clone());
    }
    out.insert("examCatId".into(), json!(exam));
    out.insert("page".into(), json!(page));
    out.insert("pageSize".into(), json!(size));
    if count >= 0 {
        out.insert("total".into(), json!(count));
    }
    out.insert("hasMore".into(), json!(has_more));
    out.insert("labels".into(), Value::Array(labels));
    out.insert("papers".into(), Value::Array(paper_items));
    Ok(Value::Object(out))
}

fn essay_labels(nodes: &[Value]) -> Vec<Value> {
    let mut result = Vec::new();
    for node in nodes {
        let meta = at(node, &["labelMeta"]);
        let id = if !at(node, &["id"]).is_null() {
            at(node, &["id"])
        } else {
            at(meta, &["id"])
        };
        let mut name = first(node, &["name"]);
        if name.is_empty() {
            name = text(meta, &["name"]);
        }
        if !id.is_null() && !name.is_empty() {
            let children_key = if at(node, &["childrenLabels"]).is_array() {
                "childrenLabels"
            } else {
                "children"
            };
            result.push(json!({
                "id": id,
                "name": name,
                "children": essay_labels(array(node, &[children_key])),
            }));
        }
    }
    result
}

pub fn essay_paper(transport: &dyn Transport, params: &Value) -> Result<Value, String> {
    let extra = format!("{NOW}&{}", query(&[("examcatid", text(params, &["examCatId"]))]));
    let url = format!(
        "{}{}&{extra}",
        exercise("getPaperSolution"),
        query(&[
            ("format", "html".into()),
            ("routecs", "shenlun".into()),
            ("key", need(params, "key")?),
            ("paperId", need(params, "paperId")?),
            ("checkId", need(params, "checkId")?),
        ])
    );
    let envelope = transport.call_json("GET", &url, None)?;
    let mut doc = static_doc(transport, &envelope, "shenlun", &extra, true)?;
    if let Some(Value::Array(solutions)) = doc.get_mut("solutions") {
        collections(transport, solutions, at(&envelope, &["data", "switchVO"]), "shenlun");
    }
    let mut out = Map::new();
    let req_id = at(params, &["requestId"]);
    if !req_id.is_null() {
        out.insert("requestId".into(), req_id.clone());
    }
    out.insert("paper".into(), Value::Object(doc));
    Ok(Value::Object(out))
}

pub fn practice(
    transport: &dyn Transport,
    store: &mut PracticeStore,
    cat: &str,
    params: &Value,
    collection: bool,
    review: bool,
) -> Result<Value, String> {
    let cat = quiz::category(cat)?;
    let page = number(params, 1, &["page"]).max(1) as usize;
    let limit = clamp_i64(number(params, 10, &["limit"]), 1, 100) as usize;
    let offset = (page - 1).saturating_mul(limit);

    let mut selected = ids(at(params, &["questionIds"]));
    let fallback = ids(at(params, &["fallbackQuestionIds"]));
    let mut total_count = number(params, 0, &["total"]);
    if total_count <= 0 {
        total_count = fallback.len().max(selected.len()) as i64;
    }
    if selected.is_empty() && offset < fallback.len() {
        let end = (offset + limit).min(fallback.len());
        selected = fallback[offset..end].to_vec();
    }
    if selected.is_empty() && !collection {
        let url = format!(
            "{}/questionIds?{}&{NOW}",
            api(cat)?,
            query(&[
                ("type", "errors".into()),
                ("categoryId", need(params, "categoryId")?),
                ("offset", offset.to_string()),
                ("limit", limit.to_string()),
                ("order", "desc".into()),
                ("timeRange", "0".into()),
            ])
        );
        let res = transport.call_json("GET", &url, None)?;
        selected = ids(&res);
        total_count = total_count.max(total(&res, selected.len() as i64));
        if selected.len() > limit {
            let start = offset.min(selected.len());
            let end = (offset + limit).min(selected.len());
            selected = selected[start..end].to_vec();
        }
    }
    if selected.is_empty() {
        return Err("本页没有可练习的题目，请返回刷新目录".to_owned());
    }

    let mut solutions: Vec<Map<String, Value>> = Vec::new();
    let mut materials: Vec<Value> = Vec::new();
    let mut shown: HashSet<String> = HashSet::new();

    for chunk in selected.chunks(100) {
        let batch = chunk.join(",");
        let sol_url = format!(
            "{}/universal/auth/solutions?{}&{NOW}",
            api(cat)?,
            query(&[
                ("type", if collection { "2" } else { "1" }.into()),
                ("questionIds", batch.clone()),
            ])
        );
        let payload = transport.call_json("GET", &sol_url, None)?;
        let local = array(&payload, &["materials"]).to_vec();
        materials.extend(local.iter().cloned());

        let mut metadata: HashMap<String, Value> = HashMap::new();
        if collection || review {
            let meta_url = format!(
                "{}/question/meta?{}&{NOW}",
                api(cat)?,
                query(&[("ids", batch)])
            );
            let meta_res = optional_get(transport, &meta_url);
            for entry in array(&meta_res, &[]) {
                let id = text(entry, &["id"]);
                if !id.is_empty() {
                    metadata.insert(id, entry.clone());
                }
            }
        }

        for mut item in records(
            &payload,
            &["content", "solution", "globalId", "questionId"],
        ) {
            let item_val = Value::Object(item.clone());
            let id = first(&item_val, &["id", "globalId", "questionId", "idStr"]);
            if let Some(m) = metadata.get(&id) {
                item.insert("meta".into(), m.clone());
            }
            if collection {
                item.insert("collectionState".into(), json!("collected"));
            }
            let indexes = array(&item_val, &["materialIndexes"]);
            if let Some(first_idx) = indexes.first() {
                let idx = number(first_idx, -1, &[]);
                if idx >= 0
                    && let Some(mat) = local.get(idx as usize)
                {
                    let content = text(mat, &["content"]);
                    if !content.is_empty() && shown.insert(content.clone()) {
                        item.insert("materialContent".into(), Value::String(content));
                    }
                }
            }
            solutions.push(item);
        }
    }

    if solutions.is_empty() {
        return Err("未能取得题目内容".to_owned());
    }

    let order: HashMap<&str, usize> = selected
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    solutions.sort_by_key(|item| {
        let val = Value::Object(item.clone());
        let key = first(&val, &["id", "globalId", "questionId", "idStr"]);
        order.get(key.as_str()).copied().unwrap_or(usize::MAX)
    });

    let sol_values: Vec<Value> = solutions.into_iter().map(Value::Object).collect();
    let mut pagination = Map::new();
    let cat_id = at(params, &["categoryId"]);
    if !cat_id.is_null() {
        pagination.insert("categoryId".into(), cat_id.clone());
    }
    pagination.insert("page".into(), json!(page));
    pagination.insert("limit".into(), json!(limit));
    pagination.insert("total".into(), json!(total_count));
    pagination.insert("questionIds".into(), json!(selected));

    let mut out = Map::new();
    out.insert("materials".into(), Value::Array(materials));
    out.insert("questionCount".into(), json!(total_count));
    out.insert("errorPagination".into(), Value::Object(pagination));

    if collection || review {
        out.insert("solutions".into(), Value::Array(sol_values.clone()));
    }
    if review {
        out.insert("correctCount".into(), json!(0));
        let total_time = at(params, &["totalTime"]);
        if !total_time.is_null() {
            out.insert("totalTime".into(), total_time.clone());
        }
    } else {
        let questions: Vec<Value> = sol_values
            .iter()
            .map(|sol| {
                let mut q = sol.as_object().cloned().unwrap_or_default();
                q.remove("solution");
                q.remove("userAnswer");
                Value::Object(q)
            })
            .collect();
        out.insert("questions".into(), Value::Array(questions));
        let session = store.next_session_id();
        out.insert("practiceSession".into(), Value::String(session.clone()));

        let mut snapshot = out.clone();
        snapshot.insert("solutions".into(), Value::Array(sol_values));
        store.insert(ReviewPage {
            session,
            category: cat.to_owned(),
            collection,
            document: Value::Object(snapshot),
        });
    }

    Ok(Value::Object(out))
}

pub fn grade(
    transport: &dyn Transport,
    store: &mut PracticeStore,
    params: &Value,
) -> Result<Value, String> {
    let session = need(params, "practiceSession")?;
    let page = store
        .get(&session)
        .cloned()
        .ok_or_else(|| "此练习已过期，请返回目录重试".to_owned())?;
    let mut doc = page.document.as_object().cloned().unwrap_or_default();
    let attempts = at(params, &["attempts"]);

    let mut answered = 0usize;
    let mut correct = 0usize;
    let mut failed_removals = Vec::new();
    let mut total_solutions = 0usize;

    if let Some(Value::Array(items)) = doc.get_mut("solutions") {
        total_solutions = items.len();
        for item in items.iter_mut() {
            let key = first(item, &["globalId", "id"]);
            let attempt = at(attempts, &[&key]);
            let Some(entry) = item.as_object_mut() else {
                continue;
            };
            entry.remove("userAnswer");
            entry.remove("answerTime");
            let attempt_choice = at(attempt, &["choice"]);
            if attempt_choice.is_null() {
                continue;
            }
            entry.insert(
                "userAnswer".into(),
                json!({ "choice": attempt_choice, "type": 201 }),
            );
            entry.insert(
                "answerTime".into(),
                json!(number(attempt, 0, &["time"])),
            );

            let item_snapshot = Value::Object(entry.clone());
            let multiple = number(&item_snapshot, 1, &["type"]) == 2;
            let actual = choice(attempt_choice, multiple);
            if actual.is_empty() {
                continue;
            }
            answered += 1;
            let expected = choice(at(&item_snapshot, &["correctAnswer", "choice"]), multiple);
            if actual == expected {
                correct += 1;
                if !page.collection
                    && remove_error_question(transport, &page.category, &key).is_err()
                {
                    failed_removals.push(key);
                }
            }
        }
    }

    doc.insert("correctCount".into(), json!(correct));
    doc.insert("questionCount".into(), json!(total_solutions));
    doc.insert("answeredCount".into(), json!(answered));
    doc.insert("totalTime".into(), json!(number(params, 0, &["totalTime"]).max(0)));
    if !failed_removals.is_empty() {
        doc.insert(
            "cleanupWarning".into(),
            json!(format!("{} 道题未能移出错题本", failed_removals.len())),
        );
    }
    store.remove(&session);
    Ok(Value::Object(doc))
}

pub fn interview(transport: &dyn Transport, cat: &str, params: &Value) -> Result<Value, String> {
    let cat = quiz::category(cat)?;
    if !matches!(cat, "sydwms" | "gwyms") {
        return Err("请选择面试科目".to_owned());
    }
    let giants_url = format!(
        "{}/giants?{}&{VIDEO}",
        api(cat)?,
        query(&[("keypointId", need(params, "keypointId")?)])
    );
    let giants_val = transport.call_json("GET", &giants_url, None)?;
    let giants = array(&giants_val, &[]);
    if giants.is_empty() {
        return Err("未获取到面试题目".to_owned());
    }
    let idx = clamp_i64(
        number(params, 0, &["questionIndex"]),
        0,
        (giants.len() - 1) as i64,
    ) as usize;
    let id = text(&giants[idx], &[]);

    let sol_url = format!(
        "{}/universal/auth/solutions?type=9&{}&{VIDEO}",
        api(cat)?,
        query(&[("questionIds", id.clone())])
    );
    let result = transport.call_json("GET", &sol_url, None)?;
    let questions: Vec<Value> = records(
        &result,
        &["content", "solution", "stem", "globalId", "questionId"],
    )
    .into_iter()
    .map(Value::Object)
    .collect();

    let mut materials = at(&result, &["materials"]).clone();
    for outer in ["data", "datas", "solutions"] {
        if materials.is_null() {
            materials = at(&result, &[outer, "materials"]).clone();
        }
    }
    if materials.is_null() {
        materials = json!([]);
    }

    let ep_url = format!(
        "{KE}/api/gwy/v3/episodes/tiku_episodes_with_multi_type?{}&{VIDEO}",
        query(&[
            ("tiku_ids", id.clone()),
            ("tiku_prefix", cat.to_owned()),
            ("tiku_type", "5".into()),
        ])
    );
    let ep_res = transport.call_json("GET", &ep_url, None)?;
    let table = if at(&ep_res, &["data"]).is_null() {
        &ep_res
    } else {
        at(&ep_res, &["data"])
    };
    let mut episodes: Vec<Value> = Vec::new();
    for mut episode in records(at(table, &[&id]), &["episodeId", "episode_id", "id", "title"]) {
        let ep_val = Value::Object(episode.clone());
        let episode_id = first(&ep_val, &["episodeId", "episode_id", "id"]);
        if !episode_id.is_empty() {
            let meta_url = format!(
                "{KE}/api/gwy/v3/episodes/{}/mediafile/meta?content_id=0&biz_type=100&{VIDEO}",
                url_encode(&episode_id)
            );
            let meta = optional_get(transport, &meta_url);
            let mut media = if !at(&meta, &["datas"]).is_null() {
                at(&meta, &["datas"]).clone()
            } else if !at(&meta, &["data"]).is_null() {
                at(&meta, &["data"]).clone()
            } else {
                meta.clone()
            };
            annotate_media_urls(&mut media);
            episode.insert("media".into(), media);
            episode.insert("meta".into(), meta);
        }
        episodes.push(Value::Object(episode));
    }

    let notes_url = format!(
        "{}/notes?{}&{VIDEO}",
        api(cat)?,
        query(&[("questionIds", id)])
    );
    let notes_res = optional_get(transport, &notes_url);
    let mut note = Value::Null;
    for field in ["data", "datas", "notes"] {
        if note.is_null() {
            note = at(&notes_res, &[field]).clone();
        }
    }

    Ok(json!({
        "category": cat,
        "materials": materials,
        "questions": questions,
        "solutions": questions,
        "episodes": episodes,
        "notes": note,
        "questionId": giants[idx],
        "questionIndex": idx,
        "questionCount": giants.len(),
        "questionIds": giants,
    }))
}

fn annotate_media_urls(node: &mut Value) {
    match node {
        Value::Array(items) => {
            for item in items {
                annotate_media_urls(item);
            }
        }
        Value::Object(map) => {
            if let Some(raw_url) = map.get("url").and_then(Value::as_str).map(str::to_owned) {
                let normalized = if raw_url.starts_with("//") {
                    format!("https:{raw_url}")
                } else {
                    raw_url
                };
                if let Ok(valid) = media_uri(&normalized) {
                    let valid_str = valid.as_str().to_owned();
                    map.insert("originalUrl".into(), Value::String(valid_str.clone()));
                    let is_hls = map
                        .get("format")
                        .and_then(Value::as_i64)
                        .is_some_and(|f| f == 3)
                        || valid_str.to_ascii_lowercase().contains("m3u8");
                    if is_hls {
                        map.insert("playbackUrl".into(), Value::String(valid_str));
                    }
                }
            } else {
                for value in map.values_mut() {
                    annotate_media_urls(value);
                }
            }
        }
        _ => {}
    }
}

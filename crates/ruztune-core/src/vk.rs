use super::*;
use std::collections::HashSet;
pub const UA: &str = "KateMobileAndroid/56 lite-460 (Android 4.4.2; SDK 19; x86; unknown Android SDK built for x86; en)";
const ALT: &str = "VKAndroidApp/7.26-12345 (Android 12; SDK 31; arm64-v8a; Pixel 6; ru)";
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    token: String,
}

fn token(raw: &str) -> &str {
    let s = raw.trim();
    s.split_once("access_token=")
        .map_or(s, |(_, r)| r.split('&').next().unwrap_or(""))
}

async fn call(a: &App, key: &str, method: &str, args: Value) -> Api<Value> {
    if key.is_empty() {
        return Err(bad("Сначала войдите в аккаунт ВКонтакте"));
    }
    let mut agent = UA;
    let mut retries = 0;
    loop {
        let res = a
            .client
            .get(format!("{}{method}", a.vk_base))
            .header(header::USER_AGENT, agent)
            .query(&args)
            .query(&[("access_token", key), ("v", "5.131")])
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        if let Some(response) = res.get("response") {
            return Ok(response.clone());
        }
        let e = &res["error"];
        if agent == UA && matches!(e["error_code"].as_i64(), Some(15 | 25)) {
            agent = ALT;
            continue;
        }
        if method == "audio.get" && e["error_code"] == 6 && retries < 3 {
            retries += 1;
            tokio::time::sleep(Duration::from_millis(600)).await;
            continue;
        }
        return Err(bad(e["error_msg"].as_str().unwrap_or("Ошибка VK Audio")));
    }
}

fn cover(v: &Value) -> Value {
    ["photo_300", "photo_270", "photo_135", "photo_68"]
        .iter()
        .find_map(|k| v[*k].as_str().filter(|s| !s.is_empty()))
        .map_or(Value::Null, Value::from)
}

fn track(t: &Value) -> Value {
    let id = &t["id"];
    let owner = &t["owner_id"];
    let raw = t["url"].as_str().unwrap_or("");
    let url = if raw.is_empty() {
        String::new()
    } else {
        format!("/api/vk/stream?url={}", library::encode(raw))
    };
    let img = cover(&t["album"]["thumb"]);
    json!({
        "id": format!("vk_{owner}_{id}"),
        "source": "vk",
        "filename": null,
        "vkOwnerId": owner,
        "vkAudioId": id,
        "artist": t["artist"],
        "title": t["title"],
        "album": t["album"]["title"].as_str().unwrap_or("VK Музыка"),
        "cover": if img.is_null(){cover(&t["thumb"])}else{img},
        "duration": t["duration"],
        "rawUrl": raw,
        "url": url
    })
}

fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], Vec::as_slice)
}

fn tracks(v: &Value) -> Vec<Value> {
    items(v).iter().map(track).collect()
}

async fn library(a: &App, key: &str, mut params: Value) -> Api<(Vec<Value>, u64)> {
    let mut out = vec![];
    loop {
        params["count"] = json!(1000);
        params["offset"] = json!(out.len());
        let page = call(a, key, "audio.get", params.clone()).await?;
        let count = page["count"].as_u64().unwrap_or(items(&page).len() as u64);
        out.extend(tracks(&page));
        if items(&page).len() < 50 || out.len() as u64 >= count {
            return Ok((out, count));
        }
        tokio::time::sleep(Duration::from_millis(340)).await;
    }
}

fn list(p: &Value) -> Value {
    let owner = &p["owner_id"];
    let id = &p["id"];
    let mut img = cover(&p["photo"]);
    if img.is_null() {
        img = cover(&p["thumbs"][0])
    }
    json!({
        "id": format!("vkpl_{owner}_{id}"),
        "source": "vk",
        "vkOwnerId": owner,
        "vkPlaylistId": id,
        "accessKey": p["access_key"].as_str().unwrap_or(""),
        "title": p["title"].as_str().unwrap_or("Плейлист"),
        "description": p["description"],
        "count": p["count"],
        "cover": img
    })
}

pub async fn connect(State(a): State<Shared>, Json(req): Json<Token>) -> Api {
    let key = token(&req.token);
    if key.is_empty() {
        return Err(bad("Укажите access_token ВКонтакте"));
    }
    let users = call(
        &a,
        key,
        "users.get",
        json!({"fields":"photo_100,screen_name"}),
    )
    .await?;
    let u = users.get(0).ok_or_else(|| bad("Ошибка авторизации VK"))?;
    let user = json!({
        "id": u["id"],
        "firstName": u["first_name"],
        "lastName": u["last_name"],
        "photo": u["photo_100"],
        "screenName": u["screen_name"]
    });
    let _ = a.update(|s| s["vkToken"] = json!(key)).await?;
    let (tracks, count, warning) = match library(&a, key, json!({})).await {
        Ok((t, n)) => (t, n, None),
        Err(e) => (vec![], 0, Some(e.1)),
    };
    let lists = call(
        &a,
        key,
        "audio.getPlaylists",
        json!({"owner_id":u["id"],"count":100,"offset":0}),
    )
    .await
    .unwrap_or_default();
    Ok(Json(json!({
        "user": user,
        "tracks": tracks,
        "totalCount": count,
        "audio_warning": warning,
        "playlists": items(&lists).iter().map(list).collect::<Vec<_>>()
    })))
}

pub async fn disconnect(State(a): State<Shared>) -> Api {
    a.update(|s| {
        s["vkToken"] = json!("");
        s["mixHistory"] = json!({})
    })
    .await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    token: String,
    owner_id: i64,
    playlist_id: i64,
    #[serde(default)]
    access_key: String,
}

pub async fn playlist(State(a): State<Shared>, Json(p): Json<Playlist>) -> Api {
    let mut args = json!({"owner_id":p.owner_id,"album_id":p.playlist_id});
    if !p.access_key.is_empty() {
        args["access_key"] = json!(p.access_key)
    }
    let (t, n) = library(&a, token(&p.token), args).await?;
    Ok(Json(json!({"tracks":t,"totalCount":n})))
}

#[derive(Deserialize)]
pub struct Search {
    token: String,
    q: String,
}

pub async fn search(State(a): State<Shared>, Json(r): Json<Search>) -> Api {
    let v = call(
        &a,
        token(&r.token),
        "audio.search",
        json!({"q":r.q,"count":60,"auto_complete":1,"sort":2}),
    )
    .await?;
    Ok(Json(json!({"tracks":tracks(&v),"totalCount":v["count"]})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Audio {
    token: String,
    owner_id: i64,
    audio_id: i64,
}

pub async fn modify(
    State(a): State<Shared>,
    Path(action): Path<String>,
    Json(r): Json<Audio>,
) -> Api {
    if !matches!(action.as_str(), "add" | "delete") {
        return Err(Error(StatusCode::NOT_FOUND, "Not found".into()));
    }
    let v = call(
        &a,
        token(&r.token),
        &format!("audio.{action}"),
        json!({"owner_id":r.owner_id,"audio_id":r.audio_id}),
    )
    .await?;
    Ok(if action == "add" {
        Json(json!({"ok":true,"newAudioId":v}))
    } else {
        ok()
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Played {
    track_id: String,
}

fn history(s: &mut Value) -> &mut Value {
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    if s["mixHistory"]["date"] != date || !s["mixHistory"]["playedIds"].is_array() {
        s["mixHistory"] = json!({"date":date,"playedIds":[],"seedNonce":0})
    }
    &mut s["mixHistory"]
}

pub async fn played(State(a): State<Shared>, Json(p): Json<Played>) -> Api {
    a.update(|s| {
        let ids = history(s)["playedIds"].as_array_mut().unwrap();
        if !ids.contains(&json!(p.track_id)) {
            ids.push(json!(p.track_id))
        }
    })
    .await
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Mix {
    token: String,
    force_refresh: bool,
}

pub async fn mixes(State(a): State<Shared>, Json(r): Json<Mix>) -> Api {
    let key = token(&r.token);
    let mut pool = vec![];
    if !key.is_empty() {
        if let Ok(v) = call(
            &a,
            key,
            "audio.getRecommendations",
            json!({"count":150,"shuffle":1}),
        )
        .await
        {
            pool.extend(tracks(&v))
        }
        if let Ok((t, _)) = library(&a, key, json!({})).await {
            pool.extend(t)
        }
    }
    let mut hist = Value::Null;
    let _ = a
        .update(|s| {
            let h = history(s);
            if r.force_refresh {
                h["seedNonce"] = json!(h["seedNonce"].as_u64().unwrap_or(0) + 1)
            }
            hist = h.clone();
        })
        .await?;
    let s = a.state.lock().await;
    pool.extend(s["localTracks"].as_array().unwrap().iter().cloned());
    pool.extend(s["likedTracksCache"].as_object().unwrap().values().cloned());
    drop(s);
    Ok(Json(json!({"mixes":build(pool,&hist)})))
}

fn build(mut pool: Vec<Value>, h: &Value) -> Value {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut seen: HashSet<_> = h["playedIds"].as_array().unwrap().iter().cloned().collect();
    pool.retain(|t| {
        t["url"].as_str().is_some_and(|u| !u.is_empty()) && seen.insert(t["id"].clone())
    });
    let section = |id: &str, title: &str, subtitle: &str, badge: &str, gradient: &str| {
        let mut sorted: Vec<_> = pool.iter().collect();
        sorted.sort_by_cached_key(|t| {
            let mut hash = DefaultHasher::new();
            (id, &h["date"], &h["seedNonce"], &t["id"]).hash(&mut hash);
            hash.finish()
        });
        sorted.truncate(if id == "mix_daily" { 45 } else { 30 });
        let covers: Vec<_> = sorted
            .iter()
            .filter_map(|t| t["cover"].as_str())
            .take(4)
            .collect();
        json!({
            "id": id,
            "title": title,
            "subtitle": format!("{} треков • {subtitle}",sorted.len()),
            "badge": badge,
            "gradient": gradient,
            "covers": covers,
            "trackCount": sorted.len(),
            "tracks": sorted
        })
    };
    let hero = section(
        "mix_daily",
        "Специально для вас",
        "Без повторов",
        &format!("МИКС ДНЯ • {}", h["date"].as_str().unwrap_or("")),
        "linear-gradient(125deg, #101614 0%, #1d3314 55%, #84cc16 100%)",
    );
    let sections = [
        section(
            "mix_night",
            "Ночной вайб",
            "Атмосфера",
            "ВЕЧЕР И НОЧЬ",
            "linear-gradient(145deg, #365314 0%, #1a2e05 45%, #090d0a 100%)",
        ),
        section(
            "mix_energy",
            "Энергия и драйв",
            "Ритм дня",
            "ЗАРЯД",
            "linear-gradient(145deg, #9a3412 0%, #431407 52%, #140b08 100%)",
        ),
        section(
            "mix_focus",
            "Фокус и поток",
            "Для работы",
            "КОНЦЕНТРАЦИЯ",
            "linear-gradient(145deg, #075985 0%, #0c4a6e 50%, #08121c 100%)",
        ),
        section(
            "mix_discover",
            "Открытия дня",
            "Новое из VK",
            "НОВИНКИ",
            "linear-gradient(145deg, #6b21a8 0%, #3b0764 52%, #13091c 100%)",
        ),
        section(
            "mix_artists",
            "Любимые артисты",
            "По вашему вкусу",
            "ХИТЫ",
            "linear-gradient(145deg, #854d0e 0%, #422006 52%, #141008 100%)",
        ),
    ];
    json!({"date":h["date"],"hero":hero,"sections":sections})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mapping() {
        let t = track(
            &json!({"id":42,"owner_id":-5,"url":"https://a.com/music?id=a&b=1","album":{"thumb":{"photo_270":"cover"}}}),
        );
        assert_eq!(t["id"], "vk_-5_42");
        assert_eq!(t["cover"], "cover");
        assert!(t["url"].as_str().unwrap().contains("%26"));
        assert_eq!(
            token("https://oauth.vk.com/blank.html#access_token=test&expires_in=0"),
            "test"
        );
    }
    #[test]
    fn daily() {
        let h = json!({"date":"2026-12-12","playedIds":["b"],"seedNonce":0});
        let a = json!({"id":"a","url":"x"});
        let m = build(vec![a.clone(), a, json!({"id":"b","url":"y"})], &h);
        assert_eq!(m["hero"]["trackCount"], 1);
        assert_eq!(m["sections"].as_array().unwrap().len(), 5)
    }
}

#[cfg(test)]
mod provider {
    use super::*;
    use std::collections::HashMap;
    async fn upstream(
        Path(method): Path<String>,
        headers: HeaderMap,
        Query(q): Query<HashMap<String, String>>,
    ) -> Json<Value> {
        assert_eq!(q["access_token"], "fixture");
        assert_eq!(q["v"], "5.131");
        let track = json!({"owner_id":5,"id":22,"title":"Test","artist":"Artist","url":"https://music.example/x.mp3"});
        let data = match method.as_str() {
            "users.get" => {
                assert_eq!(q["fields"], "photo_100,screen_name");
                json!([{"id":5,"first_name":"Test"}])
            }
            "audio.getPlaylists" => {
                assert_eq!(q["count"], "100");
                json!({"items":[{"id":1,"owner_id":5,"access_key":"key"}]})
            }
            "audio.get" => {
                assert_eq!(q["count"], "1000");
                if q.contains_key("album_id") {
                    assert_eq!(q["access_key"], "key");
                    assert_eq!(q["album_id"], "1")
                }
                let offset = q["offset"].parse::<usize>().unwrap();
                let rows: Vec<_> = (offset..51)
                    .take(50)
                    .map(|i| {
                        let mut t = track.clone();
                        t["id"] = json!(22 + i);
                        t
                    })
                    .collect();
                json!({"count":51,"items":rows})
            }
            "audio.search" => {
                if headers[header::USER_AGENT] == UA {
                    return Json(json!({"error":{"error_code":15}}));
                }
                assert_eq!(headers[header::USER_AGENT], ALT);
                assert_eq!(q["q"], "a + b");
                assert_eq!(q["sort"], "2");
                assert_eq!(q["auto_complete"], "1");
                assert_eq!(q["count"], "60");
                json!({"count":1,"items":[track]})
            }
            "audio.add" => {
                assert_eq!(q["audio_id"], "22");
                json!(23)
            }
            "audio.delete" => json!(1),
            "audio.getRecommendations" => {
                assert_eq!(q["shuffle"], "1");
                assert_eq!(q["count"], "150");
                json!({"items":[track]})
            }
            _ => panic!("Unexpected VK method"),
        };
        Json(json!({"response":data}))
    }
    #[tokio::test]
    async fn account_to_playback() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let root = format!("http://{}/", listener.local_addr().unwrap());
        let mock = tokio::spawn(async move {
            axum::serve(listener, Router::new().route("/{method}", get(upstream)))
                .await
                .unwrap()
        });
        let dir =
            tempfile::tempdir_in(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target")).unwrap();
        let server = serve(
            CoreConfig {
                data_dir: dir.path().into(),
                ..Default::default()
            },
            Arc::new(Headless),
            root,
        )
        .await
        .unwrap();
        let client = reqwest::Client::new();
        let post = |name: &str, mut args: Value| {
            args["token"] = json!("fixture");
            let req = client
                .post(format!("http://{}/api/vk/{name}", server.addr))
                .json(&args);
            async move {
                req.send()
                    .await
                    .unwrap()
                    .error_for_status()
                    .unwrap()
                    .json::<Value>()
                    .await
                    .unwrap()
            }
        };
        let v = post("connect", json!({})).await;
        assert_eq!(v["user"]["firstName"], "Test");
        assert_eq!(v["tracks"][1]["id"], "vk_5_23");
        assert_eq!(v["playlists"][0]["id"], "vkpl_5_1");
        let v = post(
            "playlist_tracks",
            json!({"playlistId":1,"ownerId":5,"accessKey":"key"}),
        )
        .await;
        assert_eq!(v["totalCount"], 51);
        assert_eq!(v["tracks"][50]["id"], "vk_5_72");
        let v = post("search", json!({"q":"a + b"})).await;
        assert_eq!(v["tracks"][0]["title"], "Test");
        let args = json!({"audioId":22,"ownerId":5});
        assert_eq!(post("audio/add", args.clone()).await["newAudioId"], 23);
        assert_eq!(post("audio/delete", args).await["ok"], true);
        assert_eq!(
            post("mixes", json!({})).await["mixes"]["hero"]["trackCount"],
            45
        );
        let state = || {
            serde_json::from_slice::<Value>(&std::fs::read(dir.path().join("state.json")).unwrap())
                .unwrap()
        };
        assert_eq!(state()["vkToken"], "fixture");
        post("disconnect", json!({})).await;
        assert_eq!(state()["vkToken"], "");
        mock.abort();
    }
}

use super::{Api, Res, Track};
use serde_json::Value;

impl Api {
    pub fn smart_tracks(&self, ids: &[String], limit: bool) -> Res<Vec<Track>> {
        let mut out = Vec::new();
        for chunk in ids.chunks(100) {
            let mut rows: std::collections::HashMap<_, _> = self
                .tracks(chunk)?
                .into_iter()
                .filter(|t| !t.is_nonmusic() && (!t.explicit || super::allow_explicit()))
                .map(|t| (t.id.clone(), t))
                .collect();
            out.extend(chunk.iter().filter_map(|id| rows.remove(id)));
            if limit && out.len() >= 50 {
                out.truncate(50);
                break;
            }
        }
        Ok(out)
    }
}

#[derive(Default, Clone)]
pub struct PlaylistCopy {
    pub tracks: Vec<Track>,
    pub current: usize,
    pub kind: Option<String>,
    pub saved: usize,
}
impl PlaylistCopy {
    pub fn select(&self, tail: bool, unique: bool) -> Self {
        let mut ids = std::collections::HashSet::new();
        let tracks = self
            .tracks
            .iter()
            .skip(if tail { self.current } else { 0 })
            .filter(|t| !unique || ids.insert(&t.id))
            .cloned()
            .collect();
        Self {
            tracks,
            ..Default::default()
        }
    }

    fn reconcile(&mut self, v: &Value) -> Res<()> {
        let ids: Vec<_> = v["tracks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| super::types::s(t.get("id")).or_else(|| super::types::s(t.pointer("/track/id"))))
            .collect();
        if v["trackCount"].as_u64() != Some(ids.len() as u64) || !v["revision"].is_u64() {
            return Err("Неполный ответ сервера".into());
        }
        if ids.len() > self.tracks.len() || !ids.iter().zip(&self.tracks).all(|(id, t)| *id == t.id) {
            return Err("Порядок на сервере изменился".into());
        }
        self.saved = ids.len();
        Ok(())
    }

    // В новый плейлист всегда дописываем в конец, даже при вставке в начало обычных списков.
    pub fn save(&mut self, api: &Api, uid: &str, title: &str) -> Res<()> {
        if title.trim().is_empty() || self.tracks.is_empty() {
            return Err("Пустой список или название".into());
        }
        if self.kind.is_none() {
            self.kind = Some(api.create_playlist(uid, title.trim())?.kind);
        }
        let kind = self.kind.clone().unwrap();
        let query = || api.get(&format!("/users/{uid}/playlists/{kind}"), &[]);
        let mut v = query()?;
        self.reconcile(&v)?;
        while self.saved < self.tracks.len() {
            let end = (self.saved + 100).min(self.tracks.len());
            if let Err(e) = api.insert_tracks(uid, &kind, &self.tracks[self.saved..end], &v, true) {
                if let Ok(v) = query() {
                    self.reconcile(&v)?;
                    if self.saved == self.tracks.len() {
                        return Ok(());
                    }
                }
                return Err(e);
            }
            self.saved = end;
            v = query()?;
            self.reconcile(&v)?;
            if self.saved != end {
                return Err("Сервер подтвердил не все треки".into());
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn ambiguous_write_keeps_duplicates() {
        let mut copy = PlaylistCopy {
            tracks: ["3", "1", "1", "2"]
                .map(|id| crate::api::parse_track(&json!({"id":id,"title":"t"})).unwrap())
                .to_vec(),
            current: 1,
            ..Default::default()
        };
        assert_eq!(copy.select(true, true).tracks.len(), 2);
        copy.reconcile(&json!({"revision":2,"trackCount":2,"tracks":[{"id":3},{"track":{"id":1}}]}))
            .unwrap();
        assert_eq!(
            copy.tracks[copy.saved..].iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["1", "2"]
        );
        assert!(copy.reconcile(&json!({"revision":3,"trackCount":1,"tracks":[{"id":1}]})).is_err());
    }
}

#[cfg(test)]
#[test]
fn retry_second_batch_on_the_same_playlist() {
    use serde_json::json;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let api = Api::local_server(format!("http://{}", server.local_addr().unwrap()));
    let mut tracks: Vec<_> = (0..108)
        .map(|id| crate::api::parse_track(&json!({"id":id%71+1,"title":"fixture"})).unwrap())
        .collect();
    crate::player::shuffle_tracks(&mut tracks);
    let ids: Vec<_> = tracks.iter().map(|t| t.id.clone()).collect();
    let worker = std::thread::spawn(move || {
        let mut saved = 0;
        for step in 0..9 {
            let (mut client, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&client);
            let mut path = String::new();
            reader.read_line(&mut path).unwrap();
            let mut len = 0;
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                    break;
                }
                if let Some(n) = header.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let response = match step {
                0 => {
                    assert!(path.contains("/create"));
                    json!({"uid":1,"kind":9,"title":"copy"})
                }
                2 | 4 | 7 => {
                    assert!(path.contains("/9/change-relative"));
                    let mut form = String::from_utf8(body).unwrap();
                    for (key, ch) in [
                        ("%7B", "{"),
                        ("%7D", "}"),
                        ("%22", "\""),
                        ("%3A", ":"),
                        ("%5B", "["),
                        ("%5D", "]"),
                        ("%2C", ","),
                    ] {
                        form = form.replace(key, ch);
                    }
                    let raw = form.split("diff=").nth(1).unwrap().split('&').next().unwrap();
                    let diff: Value = serde_json::from_str(raw).unwrap();
                    assert_eq!(diff[0]["at"], saved);
                    let batch = diff[0]["tracks"].as_array().unwrap();
                    for (i, t) in batch.iter().enumerate() {
                        assert_eq!(t["id"], ids[saved + i]);
                    }
                    if step == 4 {
                        continue;
                    }
                    saved += batch.len();
                    json!({})
                }
                _ => {
                    assert!(path.contains("/playlists/9"));
                    json!({"trackCount":saved,"revision":saved+1,"tracks":ids[..saved].iter().map(|id|json!({"id":id})).collect::<Vec<_>>()})
                }
            };
            let text = json!({"result":response}).to_string();
            write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                text.len(),
                text
            )
            .unwrap();
        }
        assert_eq!(saved, 108);
    });
    let mut copy = PlaylistCopy {
        tracks,
        ..Default::default()
    };
    assert!(copy.save(&api, "1", "copy").is_err());
    assert_eq!(copy.saved, 100);
    copy.save(&api, "1", "copy").unwrap();
    assert_eq!(copy.saved, 108);
    worker.join().unwrap();
}

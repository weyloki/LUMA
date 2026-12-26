use super::*;
use crate::i18n::tr;
use yamusic_core::api::{snapshot::PlaylistCopy, target};
use yamusic_core::player::{journal::Report, After, ListKind, Source};

#[derive(Default)]
pub(super) struct Library {
    uid: String,
    generation: u64,
    revision: (u64, i32, bool),
    report: Report,
    mix: Vec<Track>,
    snapshot: PlaylistCopy,
    pending: Option<PlaylistCopy>,
    refresh: Option<std::time::Instant>,
}
fn strings(items: impl Iterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::from(Rc::new(VecModel::from(items.map(SharedString::from).collect::<Vec<_>>())))
}
fn deliver(uid: String, job: impl FnOnce(&Rc<Ctx>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with_ctx(|c| {
            if c.player.state().uid == uid {
                job(c)
            }
        })
    });
}
pub(super) fn bind(app: &App) {
    app.on_library_action(|action, index| with_ctx(|c| c.library_action(&action, index)));
}

impl Ctx {
    pub(super) fn library_sync(self: &Rc<Self>, app: &App, s: &yamusic_core::player::Shared) {
        app.set_wave_empty(s.wave_exhausted);
        let mut l = self.library.borrow_mut();
        if l.uid != s.uid {
            *l = Library {
                uid: s.uid.clone(),
                ..Default::default()
            };
            app.set_library_panel(0);
            app.set_copy_busy(false);
            app.set_mix_rows(Default::default());
            app.set_rank_tracks(Default::default());
            app.set_rank_artists(Default::default());
            app.set_activity(Default::default());
            app.set_stat_time(Default::default());
            app.set_stat_dates(Default::default());
            app.set_stat_since(Default::default());
            app.set_stat_count(0);
        }
        let rev = (s.journal_revision, s.likes_revision, app.get_allow_explicit());
        let visible = matches!(app.get_library_panel(), 1 | 2);
        let time = app.get_library_panel() == 1 && s.playing && l.refresh.is_some_and(|t| t.elapsed().as_secs() >= 10);
        if !visible {
            l.revision = rev;
        }
        if visible && (l.revision != rev || time) {
            l.revision = rev;
            drop(l);
            self.review(app);
        }
    }

    fn review(&self, app: &App) {
        let mut l = self.library.borrow_mut();
        l.refresh = Some(std::time::Instant::now());
        l.generation += 1;
        let generation = l.generation;
        let uid = l.uid.clone();
        let mix = app.get_library_panel() == 2;
        let tab = app.get_library_tab();
        let net = self.st.borrow().net.clone();
        if mix {
            app.set_mix_loading(true);
        }
        self.player.send(Cmd::Review(
            if mix { 0 } else { tab },
            Box::new(move |report| {
                let finish = move |report: Report, tracks: Result<Vec<Track>, String>| {
                    deliver(uid, move |c| {
                        let mut l = c.library.borrow_mut();
                        if generation != l.generation {
                            return;
                        }
                        let ui = c.ui();
                        let a = ui.global::<App>();
                        if mix {
                            a.set_mix_loading(false);
                            a.set_mix_error(tracks.is_err());
                            l.mix = tracks.unwrap_or_default();
                            a.set_mix_rows(strings(l.mix.iter().map(|t| format!("{}  ·  {}", t.title, t.artists))));
                        } else {
                            a.set_stat_dates(report.period.as_str().into());
                            a.set_stat_since(report.since.as_str().into());
                            let s = report.ms / 1000;
                            a.set_stat_time(format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60).into());
                            a.set_stat_count(report.distinct as i32);
                            a.set_activity(ModelRc::from(Rc::new(VecModel::from(report.activity.clone()))));
                            a.set_rank_tracks(strings(
                                report.tracks.iter().map(|(t, n)| format!("{}  ·  {}   ×{}", t.title, t.artists, n)),
                            ));
                            a.set_rank_artists(strings(report.artists.iter().map(|(_, a, n)| format!("{a}   ×{n}"))));
                        }
                        l.report = report;
                    })
                };
                if mix {
                    std::thread::spawn(move || {
                        let ids = &report.mixes[tab as usize];
                        let rows = net
                            .ok_or_else(|| "offline".to_string())
                            .and_then(|net| net.api.smart_tracks(ids, tab == 0));
                        finish(report, rows);
                    });
                } else {
                    finish(report, Ok(vec![]));
                }
            }),
        ));
    }

    fn copy_dialog(&self, snapshot: PlaylistCopy, title: &str) {
        let ui = self.ui();
        let a = ui.global::<App>();
        a.set_copy_count(snapshot.tracks.len() as i32);
        a.set_copy_title(title.into());
        a.set_copy_tail(false);
        a.set_copy_unique(false);
        a.set_copy_locked(false);
        a.set_copy_saved(0);
        a.set_copy_success(false);
        a.set_copy_failed(false);
        a.set_copy_has_history(snapshot.current > 0);
        let mut l = self.library.borrow_mut();
        l.snapshot = snapshot;
        l.pending = None;
        a.set_library_panel(3);
    }
    fn save_copy(&self, a: &App) {
        if a.get_copy_busy() || a.get_copy_title().trim().is_empty() {
            return;
        }
        let Some(net) = self.st.borrow().net.clone() else { return };
        let mut l = self.library.borrow_mut();
        let mut copy = l
            .pending
            .take()
            .unwrap_or_else(|| l.snapshot.select(a.get_copy_tail(), a.get_copy_unique()));
        if copy.tracks.is_empty() {
            return;
        }
        let title = a.get_copy_title().to_string();
        a.set_copy_busy(true);
        a.set_copy_locked(true);
        std::thread::spawn(move || {
            let result = copy.save(&net.api, &net.uid, &title);
            deliver(net.uid.clone(), move |c| {
                let ui = c.ui();
                let a = ui.global::<App>();
                a.set_copy_busy(false);
                a.set_copy_saved(copy.saved as i32);
                a.set_copy_success(result.is_ok());
                a.set_copy_failed(result.is_err());
                c.library.borrow_mut().pending = Some(copy);
                if result.is_ok() {
                    net.refresh("playlists");
                }
            });
        });
    }
    fn library_action(self: &Rc<Self>, action: &str, index: i32) {
        let ui = self.ui();
        let a = ui.global::<App>();
        match action {
            "stats" | "mix" => {
                a.set_library_panel(if action == "stats" { 1 } else { 2 });
                a.set_library_tab(index);
                a.set_clear_ask(false);
                self.review(&a);
            }
            "clear" => {
                self.player.send(Cmd::ClearJournal);
                a.set_clear_ask(false);
                self.review(&a);
            }
            "avoid" => {
                let mut st = self.st.borrow_mut();
                st.cfg.no_repeats = index == 1;
                a.set_no_repeats(st.cfg.no_repeats);
                self.player.send(Cmd::NoRepeats(st.cfg.no_repeats));
                st.cfg.save();
            }
            "artist" => {
                let id = self.library.borrow().report.artists.get(index as usize).map(|p| p.0.clone());
                if let Some(id) = id {
                    a.set_library_panel(0);
                    self.open_target(&target::artist(id), "");
                }
            }
            "track" | "listen" | "random" => {
                let mut rows = if action == "track" {
                    self.library
                        .borrow()
                        .report
                        .tracks
                        .get(index as usize)
                        .map(|p| p.0.clone())
                        .into_iter()
                        .collect()
                } else {
                    self.library.borrow().mix.clone()
                };
                if rows.is_empty() {
                    return;
                }
                if action == "random" {
                    yamusic_core::player::shuffle_tracks(&mut rows);
                }
                let title = if action == "track" {
                    tr("Моя статистика")
                } else {
                    a.get_mix_name().to_string()
                };
                self.player.send(Cmd::PlayList {
                    source: Source::List {
                        kind: ListKind::Tracks,
                        id: "luma".into(),
                        title,
                    },
                    tracks: rows,
                    start: if action == "listen" { index as usize } else { 0 },
                    after: After::Wave(Source::Wave),
                });
                self.start();
                a.set_library_panel(0);
            }
            "queue" => {
                let uid = self.player.state().uid;
                self.player.send(Cmd::Snapshot(Box::new(move |snapshot| {
                    deliver(uid, move |c| c.copy_dialog(snapshot, &tr("Очередь")))
                })));
            }
            "save-mix" => {
                let tracks = self.library.borrow().mix.clone();
                self.copy_dialog(
                    PlaylistCopy {
                        tracks,
                        ..Default::default()
                    },
                    &a.get_mix_name(),
                );
            }
            "count" => a.set_copy_count(
                self.library
                    .borrow()
                    .snapshot
                    .select(a.get_copy_tail(), a.get_copy_unique())
                    .tracks
                    .len() as i32,
            ),
            "save" => self.save_copy(&a),
            "open" => {
                let key = self.library.borrow().pending.as_ref().and_then(|p| p.kind.clone());
                if let Some(kind) = key {
                    a.set_library_panel(0);
                    a.set_fullscreen(false);
                    ui.global::<Classic>().set_queue_open(false);
                    self.open_target(&target::playlist(self.player.state().uid, kind), &a.get_copy_title());
                }
            }
            _ => {}
        }
    }
}

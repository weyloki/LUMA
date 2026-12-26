//! Неофициальный API Яндекс Музыки.

pub mod auth;
pub mod catalog;
pub mod client;
pub mod collection;
pub mod snapshot;
pub mod history;
pub mod landing;
pub mod links;
pub mod target;
pub mod types;
pub mod wave;
pub mod ynison;

pub mod landing_classic;

pub use catalog::genre_names;
pub use client::{iso_now, set_lang, Api, StreamUrl, CLASSIC, QUALITY, STOPPED};
pub use collection::{Upload, ADD_TO_END, UPLOAD_LIMIT};
pub use types::{
    album_card, album_kind_word, artist_card, pic, pic_wide, playlist_card, Account, Album, AlbumAbout, Artist, ArtistFull, Batch, Card, Collection,
    Lyrics, Mood, Named, Pin, Playlist, RadioStation, Res, Search, SearchHistoryEntry, SearchLanding, SyncLine, Track, TrackInfo, VibeRoom, WaveSession, WaveSettingGroup, WheelItem,
    WAVE,
};
pub use wave::{allow_explicit, session_event, wave_key, ALLOW_EXPLICIT, LESS_AI};

pub(crate) use types::parse_artist;

pub use types::parse_track;

pub fn active_line(lines:&[SyncLine],pos:f32)->Option<usize>{
    let i=lines.partition_point(|l|l.from<=pos).checked_sub(1)?;
    (lines[i].from>=0. && lines[i].to.is_none_or(|to|pos<=to)).then_some(i)
}

#[cfg(test)]
#[test]
fn lyric_seek_and_gaps(){
    let row=|from,to| SyncLine{from,to,text:"test".into()};
    let lines=[row(0.,None),row(3.,Some(4.)),row(6.,None)];
    assert_eq!(active_line(&lines,3.5),Some(1));
    assert_eq!(active_line(&lines,5.),None);
    assert_eq!(active_line(&lines,1.),Some(0));
    assert_eq!(active_line(&[],0.),None);
    assert_eq!(active_line(&[row(-1.,None)],1.),None);
}

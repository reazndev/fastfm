//! Extension: a user's whole history in one streamed response, as NDJSON.
//!
//! `GET /2.0/export?user=<name>&api_key=<key>[&from=<uts>&to=<uts>]` answers
//! `application/x-ndjson`, one scrobble per line, newest first, `from` inclusive and `to`
//! exclusive as in `user.getRecentTracks`. Last.fm has no such endpoint, so no Last.fm request
//! changes. A 1.5M-scrobble history is one request instead of 1,500 pages of 1000.

use bytes::Bytes;
use lfm_core::{ApiError, Format, ImageSize, Node, Output, Params, Text, image_url, json};
use lfm_store::{AccountId, HistoryCursor, RecentTrack, Store, StoreError, TimeRange};

use crate::dispatch::Dispatcher;
use crate::methods::shared::{OrFailed, artist_of, history_range};
use crate::reply::{CLASSIC, Reply, error_reply};

/// Scrobbles per store read: one read takes a few milliseconds and about 2 MB of output.
const CHUNK: u32 = 5000;

/// The content type of an export.
pub const NDJSON: &str = "application/x-ndjson";

/// One export in progress. Each [`Export::next_chunk`] reads one page of the history.
#[derive(Debug)]
pub struct Export {
    store: Store,
    cursor: Option<HistoryCursor>,
}

impl Dispatcher {
    /// Starts an export after checking the key and the user, or returns the error reply
    /// (in JSON, Last.fm's codes) to send instead.
    ///
    /// # Errors
    /// A missing or invalid key, or a user this instance does not mirror.
    pub async fn export(&self, params: &Params) -> Result<Export, Reply> {
        self.export_with_owner(params).await.0
    }

    /// Identifies the key owner even when the requested profile is unavailable.
    pub async fn export_with_owner(
        &self,
        params: &Params,
    ) -> (Result<Export, Reply>, Option<AccountId>) {
        let key = match params.required("api_key") {
            Ok(key) => key,
            Err(error) => return (Err(export_error(&error)), None),
        };
        let owner = match self.api_key(key).await {
            Ok(owner) => owner,
            Err(error) => return (Err(export_error(&error)), None),
        };
        let result = self.start_export(params).await;
        if result.is_ok()
            && let Some(user) = params.optional("user")
        {
            self.note_read(&owner, user);
        }
        (result, Some(AccountId(owner.account_id)))
    }

    async fn start_export(&self, params: &Params) -> Result<Export, Reply> {
        let not_found = || export_error(&ApiError::not_found("User not found"));
        let name = params.optional("user").ok_or_else(not_found)?;
        let store = &self.services().store;
        let user = store
            .user_by_name(name)
            .await
            .or_failed()
            .map_err(|error| export_error(&error))?;
        let user = user.ok_or_else(not_found)?;
        // Exclude plays dated after the export request.
        let now = i64::try_from(self.services().clock.now()).unwrap_or(i64::MAX);
        let range = history_range(params);
        Ok(Export {
            store: store.clone(),
            cursor: Some(HistoryCursor::new(
                user.id,
                TimeRange::new(range.from, range.to.min(now.saturating_add(1))),
            )),
        })
    }
}

fn export_error(error: &ApiError) -> Reply {
    error_reply(&Output::plain(Format::Json), error, CLASSIC)
}

impl Export {
    /// The next lines of the export, or `None` when it is complete.
    pub async fn next_chunk(&mut self) -> Option<Result<Bytes, StoreError>> {
        let cursor = self.cursor.take()?;
        let items = match self.store.history_chunk(cursor, CHUNK).await {
            Ok((items, next)) => {
                self.cursor = next;
                items
            }
            Err(error) => return Some(Err(error)),
        };
        if items.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(items.len() * 320);
        for scrobble in &items {
            json::render_value(&line(scrobble), &mut out);
            out.push(b'\n');
        }
        Some(Ok(Bytes::from(out)))
    }
}

/// One scrobble as an export line, with the names as scrobbled and the cover's largest URL.
fn line(scrobble: &RecentTrack) -> Node {
    let track = &scrobble.track;
    let artist = artist_of(track);
    let album = scrobble.album.as_ref();
    let text = |value: Option<&String>| value.cloned().unwrap_or_default();
    let cover = album
        .and_then(|a| a.image.as_deref())
        .map(|file| image_url(file, ImageSize::ExtraLarge));
    Node::new("scrobble")
        .child(Node::leaf("uts", Text::number(scrobble.uts)))
        .child(Node::leaf("artist", artist.name.clone()))
        .child(Node::leaf("artist_mbid", text(artist.mbid.as_ref())))
        .child(Node::leaf("album", text(album.map(|a| &a.name))))
        .child(Node::leaf(
            "album_mbid",
            text(album.and_then(|a| a.mbid.as_ref())),
        ))
        .child(Node::leaf("track", track.name.clone()))
        .child(Node::leaf("track_mbid", text(track.mbid.as_ref())))
        .child(Node::leaf("image", cover.unwrap_or_default()))
        .child(Node::leaf("loved", Text::number(i64::from(scrobble.loved))))
}

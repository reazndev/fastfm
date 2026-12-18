//! SQLite storage for the Last.fm mirror.
//!
//! [`Store`] is the only way in. It is `Clone + Send + Sync`, and every query runs on the
//! store's own threads behind an async method. This crate is the only one that contains SQL.
#![expect(
    clippy::missing_errors_doc,
    reason = "every method fails only with StoreError, whose variants are documented once"
)]

mod accounts;
mod backup;
mod buckets;
mod cache;
mod collate;
mod compact;
mod counts;
mod db;
mod delta;
mod dims;
mod error;
mod follows;
mod ingest;
mod jobs;
mod keys;
mod library;
mod local_writes;
mod lookup;
mod loved;
mod memo;
mod names;
mod outbox;
mod periods;
mod pool;
mod queue;
mod range;
mod recent;
mod reconcile;
mod requests;
mod sessions;
mod settings;
mod text;
mod top;
mod track_blocks;
mod types;
mod users;
mod weekly;

pub use accounts::{Account, AccountStatus, LastfmCredentials, Role};
pub use backup::{compact_copy, restore_backup};
pub use cache::CachedResponse;
pub use collate::collation_key;
pub use db::Tuning;
pub use dims::artist_url_of;
pub use error::{Result, StoreError};
pub use jobs::{Job, JobStatus, JobUpdate};
pub use keys::{ApiKey, KeyScope, NewApiKey};
pub use library::{LibAlbum, LibMove, LibTrack, Library, LibraryInputs, Scrobbled};
pub use lookup::{Lookup, TrackDuration, UserPlays};
pub use loved::{Love, LovedTrack};
pub use names::{fold, image_key};
pub use outbox::{NewOutboxEntry, OutboxEntry, OutboxStatus, OutboxSummary};
pub use pool::{Store, default_readers};
pub use recent::HistoryCursor;
pub use reconcile::UpstreamMismatch;
pub use requests::{ProfileRequests, Traffic, valid_profile_name};
pub use sessions::{ApiSession, AuthToken, WebSession};
pub use settings::SignupMode;
pub use top::TopQuery;
pub use types::{
    AccountId, Entity, JobId, Kind, Listing, MAX_LIMIT, Named, Page, Period, Ranked, RecentTrack,
    Scrobble, TimeRange, UserId, UserStats,
};
pub use users::{MirroredUser, Profile, ProfileExtras};

/// Space reserved for the write log and ordinary sync when imports or caching can wait.
pub const DISK_RESERVE_BYTES: u64 = 64 * 1024 * 1024;

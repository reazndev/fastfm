//! Personal and instance-wide public mirrors. Tracking never grants an account or a Last.fm session.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lfm_store::{AccountId, Role, UserId};
use serde::Serialize;

use super::lastfm::{ImportView, LinkBody, import_view, lastfm_username};
use crate::error::WebError;
use crate::link;
use crate::session::{Admin, Member};
use crate::state::{AppState, unix_now};

const HOURLY_LIMIT: u32 = 5;

#[derive(Serialize)]
pub(super) struct Profile {
    id: i64,
    username: String,
    scrobbles: u64,
    cursor: i64,
    import: Option<ImportView>,
}

pub(super) async fn list(
    State(state): State<AppState>,
    _: Admin,
) -> Result<Json<Vec<Profile>>, WebError> {
    profiles(&state, None).await
}

pub(super) async fn mine(
    State(state): State<AppState>,
    Member(account): Member,
) -> Result<Json<Vec<Profile>>, WebError> {
    profiles(&state, Some(account.id)).await
}

async fn profiles(
    state: &AppState,
    owner: Option<AccountId>,
) -> Result<Json<Vec<Profile>>, WebError> {
    let users = state.store.tracked_profiles(owner).await?;
    let mut progress = state
        .sync
        .progress_for(users.iter().map(|u| u.id).collect())
        .await?;
    let mut profiles = Vec::with_capacity(users.len());
    for user in users {
        let import = progress
            .remove(&user.id)
            .map(|progress| import_view(progress, state.sync.is_private(user.id)));
        profiles.push(Profile {
            id: user.id.0,
            username: user.name,
            scrobbles: user.stats.playcount,
            cursor: user.sync_cursor,
            import,
        });
    }
    Ok(Json(profiles))
}

pub(super) async fn add(
    State(state): State<AppState>,
    Admin(requester): Admin,
    Json(body): Json<LinkBody>,
) -> Result<Response, WebError> {
    follow(&state, requester, None, false, body).await
}

pub(super) async fn track(
    State(state): State<AppState>,
    Member(account): Member,
    Json(body): Json<LinkBody>,
) -> Result<Response, WebError> {
    follow(
        &state,
        account.id,
        Some(account.id),
        account.role != Role::Admin,
        body,
    )
    .await
}

async fn follow(
    state: &AppState,
    requester: AccountId,
    owner: Option<AccountId>,
    limited: bool,
    body: LinkBody,
) -> Result<Response, WebError> {
    let name = lastfm_username(&body.username)?;
    if state.config.key_pool_size == 0 {
        return Err(WebError::conflict(
            "no_pool",
            "Set a shared Last.fm API key on this server first.",
        ));
    }
    if limited && let Some(response) = reserve_lookup(state, requester).await? {
        return Ok(response);
    }
    let id = state.sync.resolve_profile(name).await?;
    let user = state
        .store
        .user(id)
        .await?
        .ok_or_else(WebError::not_found)?;
    if !state.store.track_profile(owner, id, true).await? {
        return Err(WebError::conflict(
            "already_tracked",
            "This profile is already tracked.",
        ));
    }
    state.sync.follow_resolved(id, &user.name);
    state
        .store
        .note_profile_read(requester, &user.name, unix_now());
    Ok(StatusCode::CREATED.into_response())
}

pub(super) async fn remove(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    unfollow(&state, None, UserId(id)).await
}

pub(super) async fn untrack(
    State(state): State<AppState>,
    Member(account): Member,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    unfollow(&state, Some(account.id), UserId(id)).await
}

async fn unfollow(
    state: &AppState,
    owner: Option<AccountId>,
    id: UserId,
) -> Result<StatusCode, WebError> {
    if !state.store.track_profile(owner, id, false).await? {
        return Err(WebError::not_found());
    }
    if let Some(user) = state.store.user(id).await? {
        link::stop_if_unused(state, id, &user.name).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Reserve shared capacity before either route can start an import.
pub(super) async fn reserve_lookup(
    state: &AppState,
    account: AccountId,
) -> Result<Option<Response>, WebError> {
    let Some(wait) = state
        .store
        .reserve_profile_lookup(account, unix_now(), HOURLY_LIMIT)
        .await?
    else {
        return Ok(None);
    };
    let minutes = (wait + 59) / 60;
    let unit = if minutes == 1 { "minute" } else { "minutes" };
    let error = WebError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "rate_limited",
        format!(
            "Limit of {HOURLY_LIMIT} profile attempts per hour. Try again in {minutes} {unit}."
        ),
    );
    Ok(Some(
        ([(axum::http::header::RETRY_AFTER, wait.to_string())], error).into_response(),
    ))
}

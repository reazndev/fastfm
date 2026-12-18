//! Admin endpoints: accounts and instance settings.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use lfm_store::{AccountId, AccountStatus, Role, SignupMode};
use serde::{Deserialize, Serialize};

use crate::error::WebError;
use crate::routes::lastfm::{OWN_KEY_REQUIRED, own_key_required};
use crate::session::Admin;
use crate::state::AppState;
use crate::views::AccountView;

/// `?status=pending|active|disabled`.
#[derive(Debug, Deserialize)]
pub(crate) struct StatusFilter {
    status: Option<String>,
}

/// Account totals and cross-profile requests for the admin tables.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountList {
    storage_bytes: u64,
    #[serde(flatten)]
    profiles: ProfilePage,
    accounts: Vec<AdminAccount>,
}

#[derive(Debug, Serialize)]
struct RequestCount {
    requester: String,
    profile: String,
    requests: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AdminAccount {
    #[serde(flatten)]
    account: AccountView,
    scrobbles: u64,
    requests: u64,
    ingress_bytes: u64,
    egress_bytes: u64,
}

/// `GET /admin/accounts?status=`: oldest first.
pub(crate) async fn list(
    State(state): State<AppState>,
    _: Admin,
    Query(filter): Query<StatusFilter>,
) -> Result<Json<AccountList>, WebError> {
    let status = filter
        .status
        .map(|s| s.parse::<AccountStatus>())
        .transpose()
        .map_err(|_| WebError::invalid("invalid_status", "Use pending, active or disabled."))?;
    let accounts = state.store.account_totals(status).await?;
    let now = crate::state::unix_now();
    let profiles = page(&state, now, 0).await?;
    let traffic = state.store.traffic(now).await?;
    Ok(Json(AccountList {
        storage_bytes: state.store.database_bytes().await?,
        profiles,
        accounts: accounts
            .iter()
            .map(|(account, scrobbles)| {
                let totals = traffic.get(&account.id).copied().unwrap_or_default();
                AdminAccount {
                    requests: totals.requests,
                    ingress_bytes: totals.ingress,
                    egress_bytes: totals.egress,
                    account: account.into(),
                    scrobbles: *scrobbles,
                }
            })
            .collect(),
    }))
}

/// `POST /admin/accounts/{id}/approve`: activates a pending account.
pub(crate) async fn approve(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    state.store.approve_account(AccountId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /admin/accounts/{id}/reject`: deletes a pending account.
pub(crate) async fn reject(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    state.store.reject_account(AccountId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /admin/accounts/{id}/disable`: stops the account's sync and rejects its API keys and
/// session keys at once. The last active admin cannot be disabled.
pub(crate) async fn disable(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    let id = AccountId(id);
    state.store.disable_account(id).await?;
    state.refresh_keys().await;
    for user in state.store.tracked_profiles(Some(id)).await? {
        crate::link::stop_if_unused(&state, user.id, &user.name).await?;
    }
    if let Some(name) = linked_user(&state, id).await?
        && let Some(user) = state.store.user_by_name(&name).await?
    {
        state.sync.use_key(&name, None);
        crate::link::stop_if_unused(&state, user.id, &name).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /admin/accounts/{id}/enable`: re-activates a disabled account and resumes its sync.
pub(crate) async fn enable(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
) -> Result<StatusCode, WebError> {
    let id = AccountId(id);
    state.store.enable_account(id).await?;
    state.refresh_keys().await;
    if let Some(name) = linked_user(&state, id).await? {
        state.sync.follow(&name).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn linked_user(state: &AppState, id: AccountId) -> Result<Option<String>, WebError> {
    Ok(state
        .store
        .account(id)
        .await?
        .and_then(|account| account.lastfm_user))
}

/// `{"role": "admin" | "user"}`.
#[derive(Debug, Deserialize)]
pub(crate) struct RoleBody {
    role: String,
}

/// `PUT /admin/accounts/{id}/role`. The last active admin cannot be demoted.
pub(crate) async fn set_role(
    State(state): State<AppState>,
    _: Admin,
    Path(id): Path<i64>,
    Json(body): Json<RoleBody>,
) -> Result<StatusCode, WebError> {
    let role: Role = body
        .role
        .parse()
        .map_err(|_| WebError::invalid("invalid_role", "Use admin or user."))?;
    state.store.set_role(AccountId(id), role).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Instance settings. Keys are never shown, only how many there are.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    signup_mode: &'static str,
    /// Whether accounts must save their own Last.fm API key before linking a user.
    require_own_key: bool,
    lastfm_key_pool: KeyPool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyPool {
    /// Keys in the instance pool.
    keys: usize,
    /// Whether a shared secret is set, which web auth and forwarded writes need.
    can_sign: bool,
}

/// `GET /admin/settings`.
pub(crate) async fn settings(
    State(state): State<AppState>,
    _: Admin,
) -> Result<Json<Settings>, WebError> {
    current(&state).await.map(Json)
}

/// `{"signupMode": "approval" | "open" | "closed", "requireOwnKey": bool}`; either may be
/// left out to keep it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsBody {
    signup_mode: Option<String>,
    require_own_key: Option<bool>,
}

/// `PUT /admin/settings`.
pub(crate) async fn update_settings(
    State(state): State<AppState>,
    _: Admin,
    Json(body): Json<SettingsBody>,
) -> Result<Json<Settings>, WebError> {
    if let Some(mode) = body.signup_mode {
        let mode: SignupMode = mode.parse().map_err(|_| {
            WebError::invalid("invalid_signup_mode", "Use approval, open or closed.")
        })?;
        state.store.set_signup_mode(mode).await?;
    }
    if let Some(required) = body.require_own_key {
        let value = if required { "true" } else { "false" };
        state.store.set_setting(OWN_KEY_REQUIRED, value).await?;
    }
    current(&state).await.map(Json)
}

async fn current(state: &AppState) -> Result<Settings, WebError> {
    Ok(Settings {
        signup_mode: state.store.signup_mode().await?.as_str(),
        require_own_key: own_key_required(&state.store).await?,
        lastfm_key_pool: KeyPool {
            keys: state.config.key_pool_size,
            can_sign: state.config.lastfm_app.is_some(),
        },
    })
}

#[derive(Debug, Deserialize)]
pub(crate) struct ProfileOffset {
    offset: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfilePage {
    profile_requests: Vec<RequestCount>,
    next_offset: Option<u32>,
}

/// Returns the next rows without fetching the accounts again.
pub(crate) async fn profile_requests(
    State(state): State<AppState>,
    _: Admin,
    Query(query): Query<ProfileOffset>,
) -> Result<Json<ProfilePage>, WebError> {
    Ok(Json(
        page(&state, crate::state::unix_now(), query.offset).await?,
    ))
}

async fn page(state: &AppState, now: i64, offset: u32) -> Result<ProfilePage, WebError> {
    const SIZE: u32 = 50;
    let reads = state.store.profile_page(now, offset, SIZE + 1).await?;
    let limit = usize::try_from(SIZE).unwrap_or(usize::MAX);
    let next_offset = if reads.len() > limit {
        offset.checked_add(SIZE)
    } else {
        None
    };
    let profile_requests = reads
        .into_iter()
        .take(limit)
        .map(|row| RequestCount {
            requester: row.requester,
            profile: row.profile,
            requests: row.requests,
        })
        .collect();
    Ok(ProfilePage {
        profile_requests,
        next_offset,
    })
}

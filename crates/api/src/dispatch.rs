//! Turns parsed parameters into a rendered reply, checking in the order Last.fm does.

use std::sync::Arc;

use bytes::Bytes;
use lfm_core::{ApiError, ErrorCode, Output, Params, verify_signature};
use lfm_store::MirroredUser;

use crate::auth::{ApiKey, Scope, Session};
use crate::body::Body;
use crate::cache::CacheKey;
use crate::flight::Flights;
use crate::method::{Access, Context, Method, Services};
use crate::methods::shared::OrFailed;
use crate::now_playing::NowPlayingSource;
use crate::passthrough::{Forwarded, Passthrough, forwarded};
use crate::registry::Registry;
use crate::reply::{CLASSIC, Shape, error_reply, text_reply};

pub use crate::reply::{Reply, Source};

/// Where a request goes: a local method, or Last.fm through the read-through cache.
enum Target {
    Local(Arc<dyn Method>),
    Forward(&'static Forwarded),
}

/// Routes requests to local methods, and the rest to Last.fm when a [`Passthrough`] is set.
#[derive(Debug, Clone)]
pub struct Dispatcher {
    registry: Registry,
    services: Services,
    renders: Arc<Flights<CacheKey, Result<Body, ApiError>>>,
    pub(crate) passthrough: Option<Passthrough>,
    now_playing: Option<Arc<dyn NowPlayingSource>>,
}

impl Dispatcher {
    /// A dispatcher over these methods and services. Methods it does not have are unknown
    /// (error 3) until [`Dispatcher::with_passthrough`] sets an upstream.
    #[must_use]
    pub fn new(registry: Registry, services: Services) -> Self {
        Self {
            registry,
            services,
            renders: Arc::default(),
            passthrough: None,
            now_playing: None,
        }
    }

    /// Forwards the read methods the registry lacks, and local `user.*` and `library.*`
    /// requests for users this instance does not mirror, through `passthrough`.
    #[must_use]
    pub fn with_passthrough(self, passthrough: Passthrough) -> Self {
        Self {
            passthrough: Some(passthrough),
            ..self
        }
    }

    /// Shows what `source` says users are playing as the first item of recent tracks.
    #[must_use]
    pub fn with_now_playing(self, source: Arc<dyn NowPlayingSource>) -> Self {
        Self {
            now_playing: Some(source),
            ..self
        }
    }

    /// The services the methods share.
    #[must_use]
    pub fn services(&self) -> &Services {
        &self.services
    }

    /// Handles one request. Never fails: errors become Last.fm error replies.
    pub async fn dispatch(&self, params: &Params) -> Reply {
        self.dispatch_with_owner(params).await.0
    }

    /// Returns the admitted key owner so HTTP can count bytes after content negotiation.
    pub async fn dispatch_with_owner(
        &self,
        params: &Params,
    ) -> (Reply, Option<lfm_store::AccountId>) {
        let output = match Output::from_params(params) {
            Ok(output) => output,
            Err(error) => return (error_reply(&Output::xml(), &error, CLASSIC), None),
        };
        let (target, api_key) = match self.admit(params).await {
            Ok(admitted) => admitted,
            Err(error) => return (error_reply(&output, &error, CLASSIC), None),
        };
        let reply = match target {
            Target::Local(method) => self.local(method.as_ref(), &api_key, params, &output).await,
            Target::Forward(method) => self.forward(method, &api_key, params, &output).await,
        };
        (reply, Some(lfm_store::AccountId(api_key.account_id)))
    }

    // Observed order: a missing api_key (6) comes before an unknown method (3), which comes
    // before an invalid key (10).
    async fn admit(&self, params: &Params) -> Result<(Target, ApiKey), ApiError> {
        let key = params.required("api_key")?;
        let name = params.optional("method").unwrap_or_default();
        let target = match self.registry.get(name) {
            Some(method) => Target::Local(Arc::clone(method)),
            None => self
                .forwardable(name)
                .map(Target::Forward)
                .ok_or(ErrorCode::InvalidMethod)?,
        };
        let api_key = self.api_key(key).await?;
        Ok((target, api_key))
    }

    fn forwardable(&self, name: &str) -> Option<&'static Forwarded> {
        self.passthrough.as_ref().and(forwarded(name))
    }

    async fn local(
        &self,
        method: &dyn Method,
        api_key: &ApiKey,
        params: &Params,
        output: &Output,
    ) -> Reply {
        let shape = Shape::of(method);
        if method.access() == Access::Session
            && params.optional("api_sig").is_none()
            && let Some(text) = method.unsigned_answer()
        {
            return text_reply(text);
        }
        let session = match self.authorize(method.access(), params, api_key).await {
            Ok(session) => session,
            Err(error) => return error_reply(output, &error, shape),
        };
        let user_name = method.cache_user(params);
        let user = match self.mirrored(user_name).await {
            Ok(user) => user,
            Err(error) => return error_reply(output, &error, shape),
        };
        if user_name.is_some()
            && user.is_none()
            && let Some(method) = self.forwardable(method.name())
        {
            return self.forward(method, api_key, params, output).await;
        }
        let call = Call {
            method,
            api_key,
            session: session.as_ref(),
            user: user.as_ref(),
        };
        match self.run(&call, params, output).await {
            Ok(body) => {
                if let Some(user) = user.as_ref() {
                    self.note_read(api_key, &user.name);
                }
                shape.reply(output, 200, body)
            }
            Err(error) => error_reply(output, &error, shape),
        }
    }

    pub(crate) fn note_read(&self, key: &ApiKey, name: &str) {
        let now = i64::try_from(crate::clock::system_now()).unwrap_or(i64::MAX);
        self.services
            .store
            .note_profile_read(lfm_store::AccountId(key.account_id), name, now);
    }

    async fn run(
        &self,
        call: &Call<'_>,
        params: &Params,
        output: &Output,
    ) -> Result<Body, ApiError> {
        let method = call.method;
        let now = self.services.clock.now();
        let cache_key = self.cache_key(call, params, output, now);
        if let Some(body) = cache_key.as_ref().and_then(|k| self.services.cache.get(k)) {
            return Ok(body);
        }
        let ctx = Context {
            params,
            api_key: call.api_key,
            session: call.session,
            services: &self.services,
            now,
            user: call.user,
            now_playing: cache_key.as_ref().and_then(|key| key.playing.as_deref()),
        };
        let render = || async {
            let response = method.call(&ctx).await?.style(method.style());
            Ok::<_, ApiError>(Bytes::from(output.render(&response)))
        };
        let Some(key) = cache_key.as_ref() else {
            return render().await.map(Body::hashed);
        };
        self.renders
            .run(key, || async {
                // A previous render may have finished between the first miss and joining this call.
                if let Some(body) = self.services.cache.get(key) {
                    return Ok(body);
                }
                let body = Body::tagged(render().await?, key);
                self.services.cache.insert(key.clone(), body.clone());
                Ok(body)
            })
            .await
    }

    // Read playback once. A track change between lookup and rendering must never put the new
    // song under the old key, including the key for silence.
    fn cache_key(
        &self,
        call: &Call<'_>,
        params: &Params,
        output: &Output,
        now: u64,
    ) -> Option<CacheKey> {
        let user_name = call.method.cache_user(params)?;
        let version = call.user.map_or(0, |u| u.version);
        let mut key = CacheKey::new(user_name, call.method.name(), params, output)
            .at_version(version)
            .at_time(params, now);
        if call.method.name() == "user.getRecentTracks"
            && let (Some(user), Some(source)) = (call.user, &self.now_playing)
        {
            key.playing = source.now_playing(user.id).map(Box::new);
        }
        Some(key)
    }

    async fn mirrored(&self, name: Option<&str>) -> Result<Option<MirroredUser>, ApiError> {
        match name {
            Some(name) => self.services.store.user_by_name(name).await.or_failed(),
            None => Ok(None),
        }
    }

    pub(crate) async fn api_key(&self, key: &str) -> Result<ApiKey, ApiError> {
        match self.services.api_keys.api_key(key).await? {
            Some(record) if record.active => Ok(record),
            Some(_) => Err(ErrorCode::ApiKeySuspended.into()),
            None => Err(ErrorCode::InvalidApiKey.into()),
        }
    }

    // For writes, a missing sk or api_sig (6) comes before a bad signature (13), which comes
    // before checking the session key.
    async fn authorize(
        &self,
        access: Access,
        params: &Params,
        api_key: &ApiKey,
    ) -> Result<Option<Session>, ApiError> {
        let signed = params.optional("api_sig").is_some();
        let session_key = params.optional("sk");
        match access {
            Access::Read if !(signed && session_key.is_some()) => return Ok(None),
            Access::Signed if !signed => return Err(ApiError::missing_parameter()),
            Access::Session if !signed || session_key.is_none() => {
                return Err(ApiError::missing_parameter());
            }
            _ => {}
        }
        if !verify_signature(params, &api_key.secret) {
            return Err(ErrorCode::InvalidSignature.into());
        }
        let Some(session_key) = session_key else {
            return Ok(None);
        };
        let session = self.services.sessions.session(session_key).await?;
        let issued_to = params.optional("api_key");
        let session = session
            .filter(|session| issued_to == Some(session.api_key.as_str()))
            .ok_or(ErrorCode::InvalidSessionKey)?;
        if access == Access::Session && api_key.scope != Scope::ReadWrite {
            return Err(ErrorCode::AuthenticationFailed.into());
        }
        Ok(Some(session))
    }
}

/// A local method call that passed the key and session checks.
struct Call<'a> {
    method: &'a dyn Method,
    api_key: &'a ApiKey,
    session: Option<&'a Session>,
    user: Option<&'a MirroredUser>,
}

use crate::backend::{ApiError, AppState};
use crate::cache::BotGuildInfo;
use crate::utils::now_unix;
use axum::{
    Json,
    extract::{FromRef, FromRequestParts, Query, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Redirect, Response},
};
use hmac::{Hmac, KeyInit, Mac};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::HashSet;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE_NAME: &str = "vexora_session";
const SESSION_TTL_SECS: i64 = 7 * 86_400;
const OAUTH_STATE_COOKIE_NAME: &str = "vexora_oauth_state";
const OAUTH_STATE_TTL_SECS: i64 = 1800;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionUser {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub avatar: Option<String>,
    pub exp: i64,
}

#[derive(Clone, Debug)]
pub struct AuthUser(pub SessionUser);

#[derive(Clone, Debug)]
pub struct AdminUser(pub SessionUser);

pub fn sign_session(secret: &[u8], user: &SessionUser) -> Result<String, ApiError> {
    let payload_json = serde_json::to_vec(user)
        .map_err(|e| ApiError::internal(format!("Failed to serialize session: {e}")))?;
    let payload_hex = hex::encode(payload_json);
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| ApiError::internal(format!("HMAC init failed: {e}")))?;
    mac.update(payload_hex.as_bytes());
    let sig_hex = hex::encode(mac.finalize().into_bytes());
    Ok(format!("{payload_hex}.{sig_hex}"))
}

pub fn verify_session(secret: &[u8], token: &str) -> Option<SessionUser> {
    let (payload_hex, sig_hex) = token.split_once('.')?;
    let sig_bytes = hex::decode(sig_hex).ok()?;
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(payload_hex.as_bytes());
    mac.verify_slice(&sig_bytes).ok()?;
    let payload_bytes = hex::decode(payload_hex).ok()?;
    let user: SessionUser = serde_json::from_slice(&payload_bytes).ok()?;
    if user.exp <= now_unix() {
        return None;
    }
    Some(user)
}

fn extract_cookie_from_headers(headers: &HeaderMap, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    let cookie_hdr = headers.get(header::COOKIE).and_then(|v| v.to_str().ok())?;
    for part in cookie_hdr.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix(&prefix) {
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        let trimmed = auth.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    extract_cookie_from_headers(headers, SESSION_COOKIE_NAME)
}

fn sign_oauth_state(secret: &[u8], csrf: &str, exp: i64) -> Result<String, ApiError> {
    let payload = format!("{csrf}.{exp}");
    let mut mac = HmacSha256::new_from_slice(secret)
        .map_err(|e| ApiError::internal(format!("HMAC init failed: {e}")))?;
    mac.update(payload.as_bytes());
    let sig_hex = hex::encode(mac.finalize().into_bytes());
    Ok(format!("{payload}.{sig_hex}"))
}

fn verify_oauth_state_cookie(secret: &[u8], headers: &HeaderMap, expected_csrf: &str) -> bool {
    let Some(raw) = extract_cookie_from_headers(headers, OAUTH_STATE_COOKIE_NAME) else {
        return false;
    };
    let mut parts = raw.splitn(3, '.');
    let (Some(csrf), Some(exp_str), Some(sig_hex)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if csrf != expected_csrf {
        return false;
    }
    let Ok(exp) = exp_str.parse::<i64>() else {
        return false;
    };
    if exp <= now_unix() {
        return false;
    }
    let Ok(sig_bytes) = hex::decode(sig_hex) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret) else {
        return false;
    };
    mac.update(format!("{csrf}.{exp_str}").as_bytes());
    mac.verify_slice(&sig_bytes).is_ok()
}

fn oauth_cookie_attrs(state: &AppState) -> &'static str {
    if state.discord_redirect_uri.starts_with("https://")
        || state.frontend_url.starts_with("https://")
    {
        "HttpOnly; Secure; SameSite=Lax; Path=/"
    } else {
        "HttpOnly; SameSite=Lax; Path=/"
    }
}

fn clear_oauth_state_cookie(resp: &mut Response, state: &AppState) {
    let clear = format!(
        "{OAUTH_STATE_COOKIE_NAME}=; {}; Max-Age=0",
        oauth_cookie_attrs(state)
    );
    if let Ok(hv) = header::HeaderValue::from_str(&clear) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
}

fn redirect_auth_error(state: &AppState, msg: &str) -> Response {
    tracing::warn!(error = %msg, "Discord OAuth2 callback error");
    let target = format!(
        "{}/dashboard?auth_error={}",
        state.frontend_url.trim_end_matches('/'),
        urlencoding_minimal(msg)
    );
    let mut resp = Redirect::temporary(&target).into_response();
    clear_oauth_state_cookie(&mut resp, state);
    resp
}

impl<S> FromRequestParts<S> for AuthUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let token = extract_token_from_headers(&parts.headers)
            .ok_or_else(|| ApiError::unauthorized("Silakan login dengan Discord OAuth2 terlebih dahulu."))?;
        let user = verify_session(&app_state.session_secret, &token)
            .ok_or_else(|| ApiError::unauthorized("Sesi login tidak valid atau telah kedaluwarsa."))?;
        Ok(AuthUser(user))
    }
}

impl<S> FromRequestParts<S> for AdminUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let AuthUser(user) = AuthUser::from_request_parts(parts, state).await?;
        if !app_state.is_admin(&user.user_id) {
            return Err(ApiError::forbidden(
                "Akses Admin Dashboard ditolak. User ID tidak terdaftar di ADMIN_USER_IDS.",
            ));
        }
        Ok(AdminUser(user))
    }
}

#[derive(Deserialize)]
pub struct LoginQuery {
    pub json: Option<bool>,
}

fn random_state_token() -> String {
    let mut bytes = [0u8; 24];
    rand::rng().fill(&mut bytes);
    hex::encode(bytes)
}

pub async fn oauth_login(
    State(state): State<AppState>,
    Query(q): Query<LoginQuery>,
) -> Result<Response, ApiError> {
    let client_id = state.discord_client_id.clone().ok_or_else(|| {
        ApiError::service_unavailable("DISCORD_APPLICATION_ID belum dikonfigurasi pada server.")
    })?;
    if state.discord_client_secret.is_none() {
        return Err(ApiError::service_unavailable(
            "DISCORD_CLIENT_SECRET belum diatur di .env untuk Discord OAuth2 login.",
        ));
    }

    let csrf = random_state_token();
    state.cache.store_csrf(&csrf);
    let signed_cookie = sign_oauth_state(&state.session_secret, &csrf, now_unix() + OAUTH_STATE_TTL_SECS)?;
    tracing::info!(state_prefix = %&csrf[..8], "Discord OAuth2 login initiated");

    let url = format!(
        "https://discord.com/api/oauth2/authorize?client_id={}&redirect_uri={}&response_type=code&scope=identify%20guilds%20guilds.join&state={}",
        urlencoding_minimal(&client_id),
        urlencoding_minimal(&state.discord_redirect_uri),
        urlencoding_minimal(&csrf),
    );

    let mut resp = if q.json.unwrap_or(false) {
        Json(serde_json::json!({ "url": url, "state": csrf })).into_response()
    } else {
        Redirect::temporary(&url).into_response()
    };
    let oauth_cookie = format!(
        "{OAUTH_STATE_COOKIE_NAME}={signed_cookie}; {}; Max-Age={OAUTH_STATE_TTL_SECS}",
        oauth_cookie_attrs(&state)
    );
    if let Ok(hv) = header::HeaderValue::from_str(&oauth_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

#[derive(Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct DiscordTokenResp {
    access_token: String,
    expires_in: i64,
}

#[derive(Deserialize)]
struct DiscordMeResp {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct DiscordGuildSummary {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub owner: Option<bool>,
    pub permissions: Option<String>,
    #[serde(default)]
    pub bot_joined: bool,
}

pub async fn oauth_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<OAuthCallbackQuery>,
) -> Result<Response, ApiError> {
    if let Some(err) = q.error {
        return Ok(redirect_auth_error(&state, &format!("Discord OAuth dibatalkan: {err}")));
    }
    let Some(code) = q.code.filter(|c| !c.is_empty()) else {
        return Ok(redirect_auth_error(&state, "Parameter OAuth code tidak ditemukan."));
    };
    let Some(csrf_state) = q.state.filter(|s| !s.is_empty()) else {
        return Ok(redirect_auth_error(&state, "Parameter OAuth state tidak ditemukan."));
    };

    let csrf_valid = state.cache.consume_csrf(&csrf_state)
        || (verify_oauth_state_cookie(&state.session_secret, &headers, &csrf_state)
            && state.cache.try_mark_csrf_cookie_consumed(&csrf_state));
    if !csrf_valid {
        return Ok(redirect_auth_error(
            &state,
            "Sesi login kedaluwarsa atau halaman callback dimuat ulang. Silakan klik Login lagi.",
        ));
    }

    let Some(client_id) = state.discord_client_id.clone() else {
        return Ok(redirect_auth_error(&state, "DISCORD_APPLICATION_ID belum dikonfigurasi."));
    };
    let Some(client_secret) = state.discord_client_secret.clone() else {
        return Ok(redirect_auth_error(&state, "DISCORD_CLIENT_SECRET belum dikonfigurasi."));
    };

    let token_res = match state
        .http_client
        .post("https://discord.com/api/v10/oauth2/token")
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", state.discord_redirect_uri.as_str()),
        ])
        .send()
        .await
    {
        Ok(res) => res,
        Err(e) => {
            return Ok(redirect_auth_error(
                &state,
                &format!("Gagal menghubungi Discord OAuth2: {e}"),
            ));
        }
    };

    if !token_res.status().is_success() {
        let status = token_res.status();
        let body = token_res.text().await.unwrap_or_default();
        tracing::warn!(status = %status, body = %body, "Discord OAuth2 token exchange rejected");
        return Ok(redirect_auth_error(
            &state,
            "Kode login Discord tidak valid atau sudah kedaluwarsa. Silakan login ulang.",
        ));
    }
    let token_body: DiscordTokenResp = match token_res.json().await {
        Ok(t) => t,
        Err(e) => {
            return Ok(redirect_auth_error(
                &state,
                &format!("Respon token Discord tidak valid: {e}"),
            ));
        }
    };

    let me_res = match state
        .http_client
        .get("https://discord.com/api/v10/users/@me")
        .bearer_auth(&token_body.access_token)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return Ok(redirect_auth_error(
                &state,
                &format!("Gagal mengambil profil Discord: {e}"),
            ));
        }
    };
    let me: DiscordMeResp = match me_res.json().await {
        Ok(m) => m,
        Err(e) => {
            return Ok(redirect_auth_error(
                &state,
                &format!("Format profil Discord tidak valid: {e}"),
            ));
        }
    };

    let guilds: Vec<DiscordGuildSummary> = match state
        .http_client
        .get("https://discord.com/api/v10/users/@me/guilds")
        .bearer_auth(&token_body.access_token)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let display_name = me
        .global_name
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| me.username.clone());
    let avatar_url = me.avatar.as_ref().map(|h| {
        format!(
            "https://cdn.discordapp.com/avatars/{}/{h}.png?size=256",
            me.id
        )
    });

    state
        .db
        .ensure_player(&me.id, &me.username, &display_name, avatar_url.as_deref())
        .await?;

    let now = now_unix();
    let guilds_json = serde_json::to_string(&guilds).unwrap_or_else(|_| "[]".into());
    sqlx::query(
        r#"
        INSERT INTO oauth_accounts (user_id, username, display_name, avatar_url, guilds_json, expires_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(user_id) DO UPDATE SET
            username = excluded.username,
            display_name = excluded.display_name,
            avatar_url = excluded.avatar_url,
            guilds_json = excluded.guilds_json,
            expires_at = excluded.expires_at,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(&me.id)
    .bind(&me.username)
    .bind(&display_name)
    .bind(&avatar_url)
    .bind(&guilds_json)
    .bind(now + token_body.expires_in)
    .bind(now)
    .execute(&state.db.pool)
    .await?;

    let session = SessionUser {
        user_id: me.id,
        username: me.username,
        display_name,
        avatar: avatar_url,
        exp: now + SESSION_TTL_SECS,
    };
    tracing::info!(user_id = %session.user_id, "Discord OAuth2 login berhasil");
    tokio::spawn(auto_join_support_guild(
        state.clone(),
        session.user_id.clone(),
        token_body.access_token.clone(),
        guilds,
    ));
    let cookie_val = sign_session(&state.session_secret, &session)?;
    let set_cookie = format!(
        "{SESSION_COOKIE_NAME}={cookie_val}; {}; Max-Age={SESSION_TTL_SECS}",
        state.cookie_attrs()
    );

    let redirect_target = format!("{}/dashboard", state.frontend_url.trim_end_matches('/'));
    let mut resp = Redirect::temporary(&redirect_target).into_response();
    if let Ok(hv) = header::HeaderValue::from_str(&set_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    clear_oauth_state_cookie(&mut resp, &state);
    Ok(resp)
}

pub async fn oauth_logout(State(state): State<AppState>) -> Response {
    let mut resp = Json(serde_json::json!({ "ok": true })).into_response();
    let clear = format!("{SESSION_COOKIE_NAME}=; {}; Max-Age=0", state.cookie_attrs());
    if let Ok(hv) = header::HeaderValue::from_str(&clear) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}

#[derive(Deserialize)]
pub struct DevLoginReq {
    pub user_id: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
}

/// Optional explicit dev session helper, active ONLY when `DEV_AUTH_ENABLED=true`.
pub async fn dev_login(
    State(state): State<AppState>,
    Json(req): Json<DevLoginReq>,
) -> Result<Response, ApiError> {
    if !state.dev_auth_enabled {
        return Err(ApiError::forbidden(
            "Dev auth dinonaktifkan. Gunakan Discord OAuth2 (/api/auth/login).",
        ));
    }
    let uid = req.user_id.trim().to_string();
    if uid.is_empty() || uid.len() > 64 {
        return Err(ApiError::bad_request("user_id tidak valid."));
    }
    let uname = req
        .username
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("player_{uid}"));
    let dname = req
        .display_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| uname.clone());

    state.db.ensure_player(&uid, &uname, &dname, None).await?;
    let session = SessionUser {
        user_id: uid,
        username: uname,
        display_name: dname,
        avatar: None,
        exp: now_unix() + SESSION_TTL_SECS,
    };
    let cookie_val = sign_session(&state.session_secret, &session)?;
    let set_cookie = format!(
        "{SESSION_COOKIE_NAME}={cookie_val}; {}; Max-Age={SESSION_TTL_SECS}",
        state.cookie_attrs()
    );
    let mut resp = (
        StatusCode::OK,
        Json(serde_json::json!({ "ok": true, "user": session, "token": cookie_val })),
    )
        .into_response();
    if let Ok(hv) = header::HeaderValue::from_str(&set_cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    Ok(resp)
}

const BOT_GUILDS_SYNC_TTL_SECS: i64 = 60;

/// Membaca daftar server Discord tempat bot benar-benar join (gateway cache + REST sync berkala).
pub async fn sync_and_list_bot_guilds(state: &AppState) -> Vec<BotGuildInfo> {
    let cached = state.cache.list_bot_guilds();
    let age = now_unix() - state.cache.bot_guilds_synced_at();
    if !cached.is_empty() && age < BOT_GUILDS_SYNC_TTL_SECS {
        return cached;
    }

    let Some(discord_http) = state.discord_http.as_ref() else {
        return cached;
    };

    let mut fetched = Vec::new();
    let mut after: Option<twilight_model::id::Id<twilight_model::id::marker::GuildMarker>> = None;

    for _page in 0..5 {
        let mut req = discord_http.current_user_guilds().limit(200);
        if let Some(after_id) = after {
            req = req.after(after_id);
        }
        let Ok(resp) = req.await else {
            return cached;
        };
        let Ok(page_guilds) = resp.models().await else {
            return cached;
        };
        let count = page_guilds.len();
        after = page_guilds.last().map(|g| g.id);
        for g in page_guilds {
            fetched.push(BotGuildInfo {
                id: g.id.to_string(),
                name: g.name,
                icon: g.icon.map(|i| i.to_string()),
            });
        }
        if count < 200 || after.is_none() {
            break;
        }
    }

    state.cache.replace_bot_guilds(fetched);
    state.cache.list_bot_guilds()
}

pub async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let oauth_configured = state.discord_client_id.is_some() && state.discord_client_secret.is_some();
    let Some(token) = extract_token_from_headers(&headers) else {
        return Ok(Json(serde_json::json!({
            "authenticated": false,
            "user": null,
            "is_admin": false,
            "oauth_configured": oauth_configured,
            "dev_auth_enabled": state.dev_auth_enabled,
            "guilds": [],
            "managed_guilds": [],
            "bot_guilds": []
        })));
    };
    let Some(user) = verify_session(&state.session_secret, &token) else {
        return Ok(Json(serde_json::json!({
            "authenticated": false,
            "user": null,
            "is_admin": false,
            "oauth_configured": oauth_configured,
            "dev_auth_enabled": state.dev_auth_enabled,
            "guilds": [],
            "managed_guilds": [],
            "bot_guilds": []
        })));
    };

    let guilds_raw: Option<(String,)> =
        sqlx::query_as("SELECT guilds_json FROM oauth_accounts WHERE user_id = ?")
            .bind(&user.user_id)
            .fetch_optional(&state.db.pool)
            .await?;

    let all_bot_guilds = sync_and_list_bot_guilds(&state).await;
    let bot_guild_ids: HashSet<&str> = all_bot_guilds.iter().map(|g| g.id.as_str()).collect();
    let is_admin = state.is_admin(&user.user_id);

    let mut all_guilds: Vec<DiscordGuildSummary> = guilds_raw
        .and_then(|(raw,)| serde_json::from_str::<Vec<DiscordGuildSummary>>(&raw).ok())
        .unwrap_or_default();

    for g in &mut all_guilds {
        g.bot_joined = bot_guild_ids.contains(g.id.as_str());
    }

    let managed_guilds: Vec<DiscordGuildSummary> = all_guilds
        .iter()
        .filter(|g| has_manage_guild_perm(g))
        .cloned()
        .collect();

    let bot_guilds_out: Vec<BotGuildInfo> = if is_admin {
        all_bot_guilds
    } else {
        all_guilds
            .iter()
            .filter(|g| g.bot_joined)
            .map(|g| BotGuildInfo {
                id: g.id.clone(),
                name: g.name.clone(),
                icon: g.icon.clone(),
            })
            .collect()
    };

    Ok(Json(serde_json::json!({
        "authenticated": true,
        "is_admin": is_admin,
        "oauth_configured": oauth_configured,
        "dev_auth_enabled": state.dev_auth_enabled,
        "user": user,
        "guilds": all_guilds,
        "managed_guilds": managed_guilds,
        "bot_guilds": bot_guilds_out,
    })))
}

pub fn has_manage_guild_perm(g: &DiscordGuildSummary) -> bool {
    if g.owner.unwrap_or(false) {
        return true;
    }
    if let Some(perms_str) = g.permissions.as_deref() {
        if let Ok(bits) = perms_str.parse::<u64>() {
            // ADMINISTRATOR (0x8) or MANAGE_GUILD (0x20)
            return (bits & 0x28) != 0;
        }
    }
    false
}

pub async fn user_can_manage_guild(state: &AppState, user_id: &str, guild_id: &str) -> bool {
    if state.is_admin(user_id) {
        return true;
    }
    let guilds_raw: Option<(String,)> =
        sqlx::query_as("SELECT guilds_json FROM oauth_accounts WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&state.db.pool)
            .await
            .unwrap_or(None);

    if let Some((raw,)) = guilds_raw {
        if let Ok(guilds) = serde_json::from_str::<Vec<DiscordGuildSummary>>(&raw) {
            return guilds
                .into_iter()
                .any(|g| g.id == guild_id && has_manage_guild_perm(&g));
        }
    }
    false
}

pub fn parse_admin_ids(raw: &str) -> HashSet<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn extract_discord_invite_code(raw: &str) -> Option<&str> {
    let trimmed = raw.trim().split(['?', '#']).next()?.trim_end_matches('/');
    let code = trimmed.rsplit('/').next()?.trim();
    if code.is_empty() || code.contains('.') {
        None
    } else {
        Some(code)
    }
}

#[derive(Deserialize)]
struct DiscordInviteResp {
    guild: Option<DiscordInviteGuild>,
}

#[derive(Deserialize)]
struct DiscordInviteGuild {
    id: String,
}

async fn resolve_support_guild_id(state: &AppState) -> Option<String> {
    if let Some(cached) = state.cache.get_json::<String>("support_guild_id").await {
        return Some(cached);
    }
    let invite_url = std::env::var("SUPPORT_DISCORD_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| crate::commands::views::DEFAULT_SUPPORT_DISCORD_URL.to_string());
    let code = extract_discord_invite_code(&invite_url)?;
    let endpoint = format!("https://discord.com/api/v10/invites/{code}");
    let resp = state.http_client.get(&endpoint).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed: DiscordInviteResp = resp.json().await.ok()?;
    let guild_id = parsed.guild?.id;
    state
        .cache
        .set_json("support_guild_id", &guild_id, 3600)
        .await;
    Some(guild_id)
}

async fn auto_join_support_guild(
    state: AppState,
    user_id: String,
    access_token: String,
    user_guilds: Vec<DiscordGuildSummary>,
) {
    let Some(guild_id) = resolve_support_guild_id(&state).await else {
        tracing::warn!("Gagal menentukan Guild ID dari SUPPORT_DISCORD_URL untuk auto-join.");
        return;
    };
    if user_guilds.iter().any(|g| g.id == guild_id) {
        return;
    }
    let (Ok(gid_num), Ok(uid_num)) = (guild_id.parse::<u64>(), user_id.parse::<u64>()) else {
        return;
    };
    let Some(discord_http) = state.discord_http.as_ref() else {
        return;
    };
    let gid = twilight_model::id::Id::new(gid_num);
    let uid = twilight_model::id::Id::new(uid_num);
    match discord_http.add_guild_member(gid, uid, &access_token).await {
        Ok(_) => {
            tracing::info!(
                user_id = %user_id,
                guild_id = %guild_id,
                "User otomatis dimasukkan ke server support Discord setelah login web."
            );
        }
        Err(err) => {
            tracing::warn!(
                user_id = %user_id,
                guild_id = %guild_id,
                error = ?err,
                "Gagal auto-join user ke server support Discord (pastikan bot ada di server tersebut dengan izin Create Invite)."
            );
        }
    }
}

fn urlencoding_minimal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::CacheService;
    use crate::database::Database;
    use dashmap::DashMap;
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn test_signed_oauth_state_cookie_roundtrip() {
        let secret = b"test_secret_at_least_16_bytes";
        let csrf = "abc123state";
        let signed = sign_oauth_state(secret, csrf, now_unix() + 300).unwrap();

        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            header::HeaderValue::from_str(&format!("{OAUTH_STATE_COOKIE_NAME}={signed}")).unwrap(),
        );
        assert!(verify_oauth_state_cookie(secret, &headers, csrf));
        assert!(!verify_oauth_state_cookie(secret, &headers, "wrong_state"));

        let expired = sign_oauth_state(secret, csrf, now_unix() - 10).unwrap();
        let mut expired_hdrs = HeaderMap::new();
        expired_hdrs.insert(
            header::COOKIE,
            header::HeaderValue::from_str(&format!("{OAUTH_STATE_COOKIE_NAME}={expired}")).unwrap(),
        );
        assert!(!verify_oauth_state_cookie(secret, &expired_hdrs, csrf));
    }

    #[tokio::test]
    async fn test_oauth_csrf_replay_and_error_redirect() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let cache = CacheService::connect(None).await;
        cache.store_csrf("s1");
        assert!(cache.consume_csrf("s1"));
        assert!(!cache.consume_csrf("s1"));
        assert!(!cache.try_mark_csrf_cookie_consumed("s1"));

        // Simulates restart recovery via signed cookie once
        assert!(cache.try_mark_csrf_cookie_consumed("s_restarted"));
        assert!(!cache.try_mark_csrf_cookie_consumed("s_restarted"));

        let db = Database::connect_and_migrate("sqlite::memory:").await.unwrap();
        let state = AppState {
            db,
            cache,
            http_client: reqwest::Client::new(),
            discord_http: None,
            proof_channel_guild_id: None,
            session_secret: Arc::new(b"test_secret_at_least_16_bytes".to_vec()),
            discord_client_id: Some("12345".into()),
            discord_client_secret: Some("secret".into()),
            discord_redirect_uri: "https://api.vxora.my.id/api/auth/callback".into(),
            frontend_url: "https://vxora.my.id".into(),
            cors_origins: Arc::new(vec![]),
            admin_ids: Arc::new(HashSet::new()),
            backup_webhook_url: None,
            dev_auth_enabled: false,
            started_at: Instant::now(),
            rate_limits: Arc::new(DashMap::new()),
        };

        let resp = oauth_callback(
            State(state),
            HeaderMap::new(),
            Query(OAuthCallbackQuery {
                code: Some("dummy_code".into()),
                state: Some("missing_state".into()),
                error: None,
            }),
        )
        .await
        .unwrap();

        assert_eq!(resp.status(), StatusCode::TEMPORARY_REDIRECT);
        let loc = resp
            .headers()
            .get(header::LOCATION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(loc.starts_with("https://vxora.my.id/dashboard?auth_error="));
    }

    #[test]
    fn test_extract_discord_invite_code() {
        assert_eq!(
            extract_discord_invite_code("https://discord.gg/Nu4a9ytera"),
            Some("Nu4a9ytera")
        );
        assert_eq!(
            extract_discord_invite_code("https://discord.com/invite/Nu4a9ytera/?utm=web"),
            Some("Nu4a9ytera")
        );
        assert_eq!(extract_discord_invite_code("https://discord.gg/"), None);
    }
}

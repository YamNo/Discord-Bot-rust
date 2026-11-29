use crate::backend::{ApiError, AppState};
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
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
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

    let url = format!(
        "https://discord.com/api/oauth2/authorize?client_id={}&redirect_uri={}&response_type=code&scope=identify%20guilds&state={}",
        urlencoding_minimal(&client_id),
        urlencoding_minimal(&state.discord_redirect_uri),
        urlencoding_minimal(&csrf),
    );

    if q.json.unwrap_or(false) {
        return Ok(Json(serde_json::json!({ "url": url, "state": csrf })).into_response());
    }
    Ok(Redirect::temporary(&url).into_response())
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

#[derive(Deserialize, Serialize)]
pub struct DiscordGuildSummary {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub owner: Option<bool>,
    pub permissions: Option<String>,
}

pub async fn oauth_callback(
    State(state): State<AppState>,
    Query(q): Query<OAuthCallbackQuery>,
) -> Result<Response, ApiError> {
    if let Some(err) = q.error {
        return Ok(Redirect::temporary(&format!(
            "{}/dashboard?auth_error={}",
            state.frontend_url.trim_end_matches('/'),
            urlencoding_minimal(&err)
        ))
        .into_response());
    }
    let code = q
        .code
        .filter(|c| !c.is_empty())
        .ok_or_else(|| ApiError::bad_request("Parameter OAuth `code` tidak ditemukan."))?;
    let csrf_state = q
        .state
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::bad_request("Parameter OAuth `state` tidak ditemukan."))?;

    if !state.cache.consume_csrf(&csrf_state) {
        return Err(ApiError::forbidden(
            "CSRF OAuth state tidak valid atau sudah digunakan.",
        ));
    }

    let client_id = state.discord_client_id.clone().ok_or_else(|| {
        ApiError::service_unavailable("DISCORD_APPLICATION_ID belum dikonfigurasi.")
    })?;
    let client_secret = state.discord_client_secret.clone().ok_or_else(|| {
        ApiError::service_unavailable("DISCORD_CLIENT_SECRET belum dikonfigurasi.")
    })?;

    let token_res = state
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
        .map_err(|e| ApiError::internal(format!("Gagal menukar token Discord OAuth2: {e}")))?;

    if !token_res.status().is_success() {
        return Err(ApiError::unauthorized(
            "Discord OAuth2 menolak authorization code.",
        ));
    }
    let token_body: DiscordTokenResp = token_res
        .json()
        .await
        .map_err(|e| ApiError::internal(format!("Respon token Discord tidak valid: {e}")))?;

    let me: DiscordMeResp = state
        .http_client
        .get("https://discord.com/api/v10/users/@me")
        .bearer_auth(&token_body.access_token)
        .send()
        .await
        .map_err(|e| ApiError::internal(format!("Gagal mengambil profil Discord: {e}")))?
        .json()
        .await
        .map_err(|e| ApiError::internal(format!("Format profil Discord tidak valid: {e}")))?;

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
    let cookie_val = sign_session(&state.session_secret, &session)?;
    let set_cookie = format!(
        "{SESSION_COOKIE_NAME}={cookie_val}; {}; Max-Age={SESSION_TTL_SECS}",
        state.cookie_attrs()
    );

    let redirect_target = format!("{}/dashboard", state.frontend_url.trim_end_matches('/'));
    let mut resp = Redirect::temporary(&redirect_target).into_response();
    if let Ok(hv) = header::HeaderValue::from_str(&set_cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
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
            "managed_guilds": []
        })));
    };
    let Some(user) = verify_session(&state.session_secret, &token) else {
        return Ok(Json(serde_json::json!({
            "authenticated": false,
            "user": null,
            "is_admin": false,
            "oauth_configured": oauth_configured,
            "dev_auth_enabled": state.dev_auth_enabled,
            "managed_guilds": []
        })));
    };

    let guilds_raw: Option<(String,)> =
        sqlx::query_as("SELECT guilds_json FROM oauth_accounts WHERE user_id = ?")
            .bind(&user.user_id)
            .fetch_optional(&state.db.pool)
            .await?;

    let managed_guilds: Vec<DiscordGuildSummary> = guilds_raw
        .and_then(|(raw,)| serde_json::from_str::<Vec<DiscordGuildSummary>>(&raw).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|g| has_manage_guild_perm(g))
        .collect();

    Ok(Json(serde_json::json!({
        "authenticated": true,
        "is_admin": state.is_admin(&user.user_id),
        "oauth_configured": oauth_configured,
        "dev_auth_enabled": state.dev_auth_enabled,
        "user": user,
        "managed_guilds": managed_guilds,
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

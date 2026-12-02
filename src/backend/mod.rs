pub mod auth;
pub mod routes;

use crate::cache::CacheService;
use crate::database::Database;
use crate::models::VexoraError;
use axum::{
    Json, Router,
    extract::{
        Request, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
};
use dashmap::DashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    set_header::SetResponseHeaderLayer,
    trace::TraceLayer,
};
use tracing::info;

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub cache: CacheService,
    pub http_client: reqwest::Client,
    pub discord_http: Option<Arc<twilight_http::Client>>,
    pub proof_channel_guild_id: Option<String>,
    pub session_secret: Arc<Vec<u8>>,
    pub discord_client_id: Option<String>,
    pub discord_client_secret: Option<String>,
    pub discord_redirect_uri: String,
    pub frontend_url: String,
    pub cors_origins: Arc<Vec<String>>,
    pub admin_ids: Arc<HashSet<String>>,
    pub backup_webhook_url: Option<String>,
    pub dev_auth_enabled: bool,
    pub started_at: Instant,
    pub rate_limits: Arc<DashMap<String, (Instant, u32)>>,
}

impl AppState {
    pub fn is_admin(&self, user_id: &str) -> bool {
        self.admin_ids.contains(user_id)
    }

    pub fn cookie_attrs(&self) -> &'static str {
        if self.frontend_url.starts_with("https://")
            || self.discord_redirect_uri.starts_with("https://")
        {
            "HttpOnly; Secure; SameSite=None; Path=/"
        } else {
            "HttpOnly; SameSite=Lax; Path=/"
        }
    }
}

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::BAD_REQUEST, message: msg.into() }
    }
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::UNAUTHORIZED, message: msg.into() }
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::FORBIDDEN, message: msg.into() }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::NOT_FOUND, message: msg.into() }
    }
    pub fn service_unavailable(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::SERVICE_UNAVAILABLE, message: msg.into() }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self { status: StatusCode::INTERNAL_SERVER_ERROR, message: msg.into() }
    }
}

impl From<VexoraError> for ApiError {
    fn from(err: VexoraError) -> Self {
        let status = match &err {
            VexoraError::InsufficientFunds { .. } | VexoraError::Validation(_) => {
                StatusCode::BAD_REQUEST
            }
            VexoraError::CooldownActive { .. } | VexoraError::RateLimited => {
                StatusCode::TOO_MANY_REQUESTS
            }
            VexoraError::UnauthorizedAction => StatusCode::FORBIDDEN,
            VexoraError::NotFound(_) | VexoraError::SessionEnded => StatusCode::NOT_FOUND,
            VexoraError::Database(_) | VexoraError::Internal(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        Self {
            status,
            message: err.to_string(),
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: format!("Database error: {err}"),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(serde_json::json!({ "error": self.message }))).into_response()
    }
}

async fn api_rate_limit(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let key = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("local")
        .to_string();

    let now = Instant::now();
    let mut entry = state.rate_limits.entry(key).or_insert((now, 0));
    if now.duration_since(entry.0) >= Duration::from_secs(10) {
        *entry = (now, 1);
    } else {
        entry.1 += 1;
        if entry.1 > 120 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
    }
    drop(entry);
    Ok(next.run(req).await)
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: AppState) {
    let mut rx = state.cache.subscribe();
    let hello = serde_json::json!({
        "type": "Connected",
        "payload": {
            "service": "VEXORA Realtime Hub",
            "studio": "Nusa Studios"
        }
    })
    .to_string();
    if socket.send(Message::Text(hello.into())).await.is_err() {
        return;
    }

    let mut heartbeat = tokio::time::interval(Duration::from_secs(25));
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            ev = rx.recv() => {
                match ev {
                    Ok(event) => {
                        if let Ok(text) = serde_json::to_string(&event) {
                            if socket.send(Message::Text(text.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}

async fn api_root(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if accept.contains("text/html") {
        let frontend = state.frontend_url.trim_end_matches('/');
        let html = format!(
            r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>VEXORA API — Nusa Studios</title>
  <style>
    body {{ margin:0; font-family:system-ui,-apple-system,sans-serif; background:#05050a; color:#f1f5f9; display:flex; min-height:100vh; align-items:center; justify-content:center; padding:24px; background-image:radial-gradient(circle at 20% 20%,rgba(147,51,234,.22),transparent 40%); }}
    .card {{ max-width:560px; width:100%; background:rgba(13,11,24,.85); border:1px solid rgba(168,85,247,.35); border-radius:20px; padding:28px; box-shadow:0 0 32px rgba(168,85,247,.2); }}
    h1 {{ margin:0 0 6px; font-size:26px; color:#d8b4fe; }}
    p {{ color:#cbd5e1; font-size:14px; line-height:1.55; }}
    .links {{ display:flex; flex-wrap:wrap; gap:10px; margin-top:18px; }}
    a {{ text-decoration:none; padding:10px 16px; border-radius:10px; font-size:13px; font-weight:700; }}
    .primary {{ background:linear-gradient(90deg,#9333ea,#6366f1); color:#fff; }}
    .sec {{ border:1px solid rgba(168,85,247,.35); color:#e2e8f0; background:rgba(255,255,255,.04); }}
    code {{ background:rgba(0,0,0,.45); padding:2px 6px; border-radius:6px; color:#c084fc; font-size:12px; }}
  </style>
</head>
<body>
  <div class="card">
    <h1>VEXORA REST API &amp; WebSocket</h1>
    <p>Powered by <strong>Nusa Studios</strong> • Status: <code>ONLINE</code> • WebSocket: <code>/ws</code></p>
    <p>This port serves the VEXORA backend API. Open the Web Dashboard to browse games, leaderboards, marketplace, guilds, and player controls:</p>
    <div class="links">
      <a class="primary" href="{frontend}">Open VEXORA Web ({frontend})</a>
      <a class="sec" href="/health">/health</a>
      <a class="sec" href="/api/public/stats">/api/public/stats</a>
      <a class="sec" href="/api/public/games">/api/public/games</a>
    </div>
  </div>
</body>
</html>"#
        );
        return Html(html).into_response();
    }
    Json(serde_json::json!({
        "status": "ok",
        "service": "VEXORA API",
        "studio": "Nusa Studios",
        "frontend_url": state.frontend_url,
        "endpoints": ["/health", "/ws", "/api/public/stats", "/api/public/games", "/api/public/leaderboard", "/api/public/market", "/api/auth/login"]
    }))
    .into_response()
}

async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "VEXORA API",
        "studio": "Nusa Studios",
    }))
}

async fn qris_image() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        crate::commands::views::QRIS_PNG,
    )
        .into_response()
}

async fn paypal_image() -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        crate::commands::views::PAYPAL_PNG,
    )
        .into_response()
}

async fn public_support(State(state): State<AppState>) -> Json<serde_json::Value> {
    let (discord_url, _) = crate::commands::views::support_urls();
    let frontend = state.frontend_url.trim_end_matches('/');
    let (paypal_me_url, paypal_email) = crate::premium::paypal_info();
    Json(serde_json::json!({
        "discord_invite": discord_url,
        "web_support_url": format!("{frontend}/support"),
        "qris_path": "/assets/qris.png",
        "paypal_path": "/assets/paypal.png",
        "paypal_me_url": paypal_me_url,
        "paypal_email": paypal_email,
        "merchant": "FAHPS",
        "nmid": "ID1026576996890",
        "terminal": "A01",
    }))
}

pub fn build_router(state: AppState) -> Router {
    let mut origin_values: Vec<HeaderValue> = Vec::new();
    let default_origins = [
        state.frontend_url.as_str(),
        "http://localhost:3000",
        "https://vxora.my.id",
        "https://www.vxora.my.id",
    ];
    for raw in state
        .cors_origins
        .iter()
        .map(String::as_str)
        .chain(default_origins.into_iter())
    {
        if let Ok(hv) = HeaderValue::from_str(raw.trim().trim_end_matches('/')) {
            if !hv.is_empty() && !origin_values.contains(&hv) {
                origin_values.push(hv);
            }
        }
    }

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origin_values))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::ACCEPT])
        .allow_credentials(true);

    Router::new()
        .route("/", get(api_root))
        .route("/health", get(health_check))
        .route("/assets/qris.png", get(qris_image))
        .route("/assets/paypal.png", get(paypal_image))
        .route("/ws", get(ws_handler))
        // Auth & Discord OAuth2
        .route("/api/auth/login", get(auth::oauth_login))
        .route("/api/auth/callback", get(auth::oauth_callback))
        .route("/api/auth/logout", post(auth::oauth_logout))
        .route("/api/auth/dev-login", post(auth::dev_login))
        .route("/api/auth/me", get(auth::auth_me))
        // Public Website Data
        .route("/api/public/stats", get(routes::public_stats))
        .route("/api/public/support", get(public_support))
        .route("/api/public/games", get(routes::public_games))
        .route("/api/public/leaderboard", get(routes::public_leaderboard))
        .route("/api/public/events", get(routes::public_events))
        .route("/api/public/tournaments", get(routes::public_tournaments))
        .route("/api/public/guilds", get(routes::public_guilds))
        .route("/api/public/market", get(routes::public_market))
        .route("/api/public/cards/banners", get(routes::public_card_banners))
        .route("/api/public/premium/tiers", get(routes::public_premium_tiers))
        .route("/api/webhooks/topgg", post(routes::topgg_vote_webhook))
        // Authenticated Player Dashboard
        .route("/api/me/overview", get(routes::me_overview))
        .route("/api/me/profile", get(routes::me_profile))
        .route("/api/me/inventory", get(routes::me_inventory))
        .route("/api/me/inventory/use", post(routes::me_use_item))
        .route("/api/me/shop/buy", post(routes::me_shop_buy))
        .route("/api/me/pets", get(routes::me_pets))
        .route("/api/me/pets/action", post(routes::me_pets_action))
        .route("/api/me/characters", get(routes::me_characters))
        .route("/api/me/characters/action", post(routes::me_characters_action))
        .route("/api/me/guild", get(routes::me_guild))
        .route("/api/me/guild/action", post(routes::me_guild_action))
        .route("/api/me/achievements", get(routes::me_achievements))
        .route("/api/me/achievements/claim", post(routes::me_achievements_claim))
        .route("/api/me/tournaments", get(routes::me_tournaments))
        .route("/api/me/tournaments/action", post(routes::me_tournaments_action))
        .route("/api/me/quests", get(routes::me_quests))
        .route("/api/me/quests/action", post(routes::me_quests_action))
        .route("/api/me/economy", get(routes::me_economy))
        .route("/api/me/economy/action", post(routes::me_economy_action))
        .route("/api/me/transactions", get(routes::me_transactions))
        .route("/api/me/battlepass", get(routes::me_battlepass))
        .route("/api/me/battlepass/action", post(routes::me_battlepass_action))
        .route("/api/me/cards", get(routes::me_cards))
        .route("/api/me/cards/action", post(routes::me_cards_action))
        .route("/api/me/prestige", get(routes::me_prestige))
        .route("/api/me/prestige/confirm", post(routes::me_prestige_confirm))
        .route("/api/me/settings", get(routes::me_get_settings).put(routes::me_update_settings))
        .route("/api/me/reminders", get(routes::me_get_reminders).put(routes::me_update_reminders))
        .route("/api/me/premium", get(routes::me_premium))
        .route("/api/me/premium/create", post(routes::me_premium_create))
        .route(
            "/api/me/premium/proof",
            post(routes::me_premium_submit_proof)
                .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/api/me/premium/claim-vote", post(routes::me_premium_claim_vote))
        // Marketplace Trading
        .route("/api/market/create", post(routes::market_create))
        .route("/api/market/buy", post(routes::market_buy))
        .route("/api/market/cancel", post(routes::market_cancel))
        // Server Management
        .route("/api/servers/{guild_id}/overview", get(routes::server_overview))
        .route("/api/servers/{guild_id}/config", put(routes::server_update_config))
        // Admin Dashboard
        .route("/api/admin/overview", get(routes::admin_overview))
        .route("/api/admin/events", post(routes::admin_create_event))
        .route("/api/admin/backup", post(routes::admin_trigger_backup))
        .route("/api/admin/tournaments/{tournament_id}/start", post(routes::admin_start_tournament))
        .route("/api/admin/tournaments/{tournament_id}/cancel", post(routes::admin_cancel_tournament))
        .route("/api/admin/premium/purchases", get(routes::admin_premium_purchases))
        .route("/api/admin/premium/grant", post(routes::admin_premium_grant))
        .route("/api/admin/premium/{purchase_id}/approve", post(routes::admin_premium_approve))
        .route("/api/admin/premium/{purchase_id}/reject", post(routes::admin_premium_reject))
        .layer(middleware::from_fn_with_state(state.clone(), api_rate_limit))
        .layer(cors)
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn serve(state: AppState, bind_addr: &str) -> anyhow::Result<()> {
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    info!(addr = %bind_addr, "VEXORA Axum Web API + WebSocket listening...");
    axum::serve(listener, app).await?;
    Ok(())
}

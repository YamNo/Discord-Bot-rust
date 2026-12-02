use dashmap::DashMap;
use dotenvy::dotenv;
use rand::RngExt;
use vexora_bot::backend::{self, AppState, auth::parse_admin_ids};
use vexora_bot::cache::CacheService;
use vexora_bot::database::Database;
use vexora_bot::games::session::GameManager;
use vexora_bot::handlers::{BotContext, handle_event};
use vexora_bot::rpg::RpgBattleManager;
use vexora_bot::systems::{AntiSpamGuard, MultiplayerManager};
use std::env;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::OnceCell;
use tracing::{error, info, warn};
use twilight_gateway::{ConfigBuilder, EventTypeFlags, Intents, Shard, ShardId, StreamExt};
use twilight_http::Client as HttpClient;
use twilight_model::{
    gateway::{
        payload::outgoing::update_presence::UpdatePresencePayload,
        presence::{ActivityType, MinimalActivity, Status},
    },
    id::{Id, marker::{ApplicationMarker, GuildMarker}},
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    if let Err(err) = dotenv() {
        eprintln!("Warning reading .env: {err}");
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,vexora_bot=debug".into()),
        )
        .with_target(true)
        .init();

    let token = env::var("DISCORD_TOKEN")
        .map_err(|_| anyhow::anyhow!("DISCORD_TOKEN belum diatur di .env atau environment!"))?;
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://vexora_bot.db?mode=rwc".to_string());

    let db = Database::connect_and_migrate(&database_url).await?;
    let redis_url = env::var("REDIS_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let cache = CacheService::connect(redis_url.as_deref()).await;

    let app_id_from_env: Option<Id<ApplicationMarker>> = env::var("DISCORD_APPLICATION_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(Id::new);

    let dev_guild_id: Option<Id<GuildMarker>> = env::var("DISCORD_GUILD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(Id::new);

    let http = Arc::new(
        HttpClient::builder()
            .token(token.clone())
            .timeout(std::time::Duration::from_secs(20))
            .build(),
    );

    let mut admin_ids = parse_admin_ids(&env::var("ADMIN_USER_IDS").unwrap_or_default());
    let resolved_app_id = match app_id_from_env {
        Some(id) => id,
        None => {
            let app = http.current_user_application().await?.model().await?;
            if let Some(owner) = app.owner {
                admin_ids.insert(owner.id.get().to_string());
            }
            app.id
        }
    };

    let session_secret = match env::var("SESSION_SECRET") {
        Ok(s) if s.len() >= 16 => s.into_bytes(),
        _ => {
            let mut bytes = vec![0u8; 32];
            rand::rng().fill(bytes.as_mut_slice());
            warn!("SESSION_SECRET belum diatur/pendek; menggunakan random secret sementara per proses.");
            bytes
        }
    };

    let api_addr = env::var("API_ADDR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "0.0.0.0:3001".to_string());
    let frontend_url = env::var("FRONTEND_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://localhost:3000".to_string());
    let cors_origins: Vec<String> = env::var("CORS_ORIGINS")
        .ok()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let discord_redirect_uri = env::var("DISCORD_REDIRECT_URI")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://localhost:3001/api/auth/callback".to_string());
    let discord_client_secret = env::var("DISCORD_CLIENT_SECRET")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let dev_auth_enabled = matches!(
        env::var("DEV_AUTH_ENABLED").ok().as_deref(),
        Some("1" | "true" | "TRUE")
    );

    let backup_webhook_url = env::var("DB_BACKUP_WEBHOOK_URL")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let backup_interval_hours = env::var("DB_BACKUP_INTERVAL_HOURS")
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&h| h >= 1)
        .unwrap_or(168); // Default: 168 jam = 1 minggu (7 hari)

    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let admin_ids = Arc::new(admin_ids);
    let proof_channel_id = vexora_bot::premium::proof_channel_id();
    let proof_channel_guild_id =
        vexora_bot::notifications::resolve_channel_guild_id(&http, &proof_channel_id)
            .await
            .or_else(|| dev_guild_id.map(|g| g.get().to_string()));
    let api_state = AppState {
        db: db.clone(),
        cache: cache.clone(),
        http_client: http_client.clone(),
        discord_http: Some(Arc::clone(&http)),
        proof_channel_guild_id: proof_channel_guild_id.clone(),
        session_secret: Arc::new(session_secret),
        discord_client_id: Some(resolved_app_id.get().to_string()),
        discord_client_secret,
        discord_redirect_uri,
        frontend_url,
        cors_origins: Arc::new(cors_origins),
        admin_ids: Arc::clone(&admin_ids),
        backup_webhook_url: backup_webhook_url.clone(),
        dev_auth_enabled,
        started_at: Instant::now(),
        rate_limits: Arc::new(DashMap::new()),
    };

    if let Some(webhook_url) = backup_webhook_url {
        info!(interval_hours = backup_interval_hours, "Weekly DB JSON backup scheduler armed.");
        vexora_bot::systems::backup::spawn_weekly_backup_scheduler(
            db.clone(),
            http_client.clone(),
            webhook_url,
            backup_interval_hours * 3600,
        );
    } else {
        warn!("DB_BACKUP_WEBHOOK_URL not configured; weekly webhook backup disabled.");
    }

    let topgg_bot_id = env::var("TOPGG_BOT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string());
    let topgg_token = env::var("TOPGG_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    if let (Some(bot_id), Some(topgg_token)) = (topgg_bot_id, topgg_token) {
        let client = vexora_bot::premium::topgg::TopGgClient::new(
            bot_id,
            topgg_token,
            http_client.clone(),
        );
        info!("top.gg autoposter armed (every 30 minutes).");
        vexora_bot::premium::topgg::spawn_topgg_autoposter(
            http_client.clone(),
            token.clone(),
            client,
        );
    } else {
        warn!("TOPGG_BOT_ID/TOPGG_TOKEN not configured; top.gg autoposter disabled.");
    }

    vexora_bot::systems::reminders::log_startup(900);
    vexora_bot::systems::reminders::spawn_reminder_worker(db.clone(), Arc::clone(&http), 900);

    // Keep Discord HTTPS TLS connection warm so idle interactions never stall >3s (prevents 10062).
    let http_keepalive = Arc::clone(&http);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(90));
        loop {
            interval.tick().await;
            let _ = http_keepalive.current_user().await;
        }
    });

    tokio::spawn(async move {
        if let Err(err) = backend::serve(api_state, &api_addr).await {
            error!(error = ?err, "VEXORA Web API server stopped with error");
        }
    });

    let ctx = Arc::new(BotContext {
        http: Arc::clone(&http),
        application_id: resolved_app_id,
        dev_guild_id,
        db,
        cache,
        games: Arc::new(GameManager::new()),
        rpg_battles: Arc::new(RpgBattleManager::new()),
        multiplayer: Arc::new(MultiplayerManager::new()),
        antispam: Arc::new(AntiSpamGuard::default()),
        admin_ids,
        proof_channel_guild_id,
        commands_synced: OnceCell::new(),
    });

    // Register slash commands immediately on startup
    ctx.sync_commands_once().await;

    let status_text = env::var("BOT_STATUS")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "🎮 Mini Games | /help".to_string());

    let presence = UpdatePresencePayload::new(
        vec![
            MinimalActivity {
                kind: ActivityType::Playing,
                name: status_text.clone(),
                url: None,
            }
            .into(),
        ],
        false,
        None,
        Status::Online,
    )?;

    let shard_config = ConfigBuilder::new(token, Intents::GUILDS | Intents::GUILD_MEMBERS)
        .presence(presence)
        .build();
    let mut shard = Shard::with_config(ShardId::ONE, shard_config);
    info!(status = %status_text, "Vexora Gateway Shard starting...");

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                info!("Ctrl+C diterima, mematikan Vexora secara aman...");
                break;
            }
            maybe_event = shard.next_event(EventTypeFlags::all()) => {
                let Some(item) = maybe_event else {
                    warn!("Gateway stream berakhir.");
                    break;
                };
                match item {
                    Ok(event) => {
                        let c = Arc::clone(&ctx);
                        tokio::spawn(async move {
                            if let Err(err) = handle_event(c, event).await {
                                error!(error = ?err, "Error saat memproses event");
                            }
                        });
                    }
                    Err(err) => {
                        warn!(error = ?err, "Gateway receive error");
                    }
                }
            }
        }
    }

    Ok(())
}

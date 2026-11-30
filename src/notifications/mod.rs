use crate::database::Database;
use crate::models::ServerSettings;
use std::sync::Arc;
use tracing::warn;
use twilight_http::Client as HttpClient;
use twilight_model::id::{
    Id,
    marker::{ChannelMarker, GuildMarker, UserMarker},
};

/// Sends a plain-text message to a channel. Errors are returned for caller-side logging only.
pub async fn send_channel_message(
    http: &HttpClient,
    channel_id: Id<ChannelMarker>,
    body: &str,
) -> anyhow::Result<()> {
    http.create_message(channel_id)
        .content(body)
        .await?
        .model()
        .await?;
    Ok(())
}

/// Sends a direct message by opening (or reusing) the DM channel with the user.
pub async fn send_dm(http: &HttpClient, user_id: Id<UserMarker>, body: &str) -> anyhow::Result<()> {
    let channel = http.create_private_channel(user_id).await?.model().await?;
    send_channel_message(http, channel.id, body).await
}

fn parse_channel_id(raw: &str) -> Option<Id<ChannelMarker>> {
    raw.trim().parse::<u64>().ok().map(Id::new)
}

/// Sends the configured welcome message for a guild, silently skipping when disabled.
pub async fn notify_welcome(
    db: &Database,
    http: Arc<HttpClient>,
    guild_id: Id<GuildMarker>,
    user_id: &str,
    display_name: &str,
) {
    let settings = match db
        .get_or_create_server_settings(&guild_id.get().to_string(), "VEXORA Discord Server")
        .await
    {
        Ok(s) => s,
        Err(err) => {
            warn!(error = ?err, guild_id = guild_id.get(), "Gagal membaca server settings untuk welcome");
            return;
        }
    };
    if settings.welcome_enabled == 0 {
        return;
    }
    let Some(channel_id) = settings
        .welcome_channel_id
        .as_deref()
        .and_then(parse_channel_id)
    else {
        return;
    };
    let body = format!(
        "👋 Selamat datang **{display_name}** (<@{user_id}>) di server!\nMainkan mini games lewat `/games` dan cek `/help` untuk panduan."
    );
    if let Err(err) = send_channel_message(&http, channel_id, &body).await {
        warn!(error = ?err, channel_id = channel_id.get(), "Gagal mengirim pesan welcome");
    }
}

/// Posts a level-up announcement when the guild enabled it, silently skipping otherwise.
pub async fn notify_level_up(
    db: &Database,
    http: Arc<HttpClient>,
    guild_id: Id<GuildMarker>,
    user_id: &str,
    display_name: &str,
    level: i64,
) {
    let settings = match db
        .get_or_create_server_settings(&guild_id.get().to_string(), "VEXORA Discord Server")
        .await
    {
        Ok(s) => s,
        Err(err) => {
            warn!(error = ?err, guild_id = guild_id.get(), "Gagal membaca server settings untuk level up");
            return;
        }
    };
    if settings.level_up_notify == 0 {
        return;
    }
    let Some(channel_id) = settings
        .welcome_channel_id
        .as_deref()
        .and_then(parse_channel_id)
    else {
        return;
    };
    let body = format!("🎊 **{display_name}** (<@{user_id}>) naik ke **Level {level}**!");
    if let Err(err) = send_channel_message(&http, channel_id, &body).await {
        warn!(error = ?err, channel_id = channel_id.get(), "Gagal mengirim pesan level up");
    }
}

/// Returns the configured notification channel for a guild when the feature is enabled.
pub fn reminder_channel(settings: &ServerSettings) -> Option<Id<ChannelMarker>> {
    if settings.reminder_enabled == 0 {
        return None;
    }
    settings
        .reminder_channel_id
        .as_deref()
        .and_then(parse_channel_id)
}

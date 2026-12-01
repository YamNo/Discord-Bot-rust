use crate::database::Database;
use crate::premium::PremiumService;
use serde::Deserialize;
use std::time::Duration;
use tracing::{error, info, warn};

/// Default autoposter cadence: top.gg expects stats at most every 15 minutes.
pub const AUTOPOST_INTERVAL_SECS: u64 = 1_800;

#[derive(Clone, Debug)]
pub struct TopGgClient {
    bot_id: String,
    token: String,
    http: reqwest::Client,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TopGgVote {
    pub id: String,
}

impl TopGgClient {
    pub fn new(bot_id: String, token: String, http: reqwest::Client) -> Self {
        Self { bot_id, token, http }
    }

    /// Posts the current guild count to `POST /api/bots/{id}/stats`.
    pub async fn post_server_count(&self, server_count: i64) -> anyhow::Result<()> {
        let url = format!("https://top.gg/api/bots/{}/stats", self.bot_id);
        let resp = self
            .http
            .post(&url)
            .header(
                reqwest::header::AUTHORIZATION,
                topgg_auth_header(&self.token),
            )
            .json(&serde_json::json!({ "server_count": server_count }))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("top.gg stats returned HTTP {status}: {body}");
        }
        Ok(())
    }

    /// Lists votes received in the last 12 hours (top.gg vote endpoint).
    pub async fn recent_votes(&self) -> anyhow::Result<Vec<TopGgVote>> {
        let url = format!("https://top.gg/api/bots/{}/votes", self.bot_id);
        let resp = self
            .http
            .get(&url)
            .header(
                reqwest::header::AUTHORIZATION,
                topgg_auth_header(&self.token),
            )
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("top.gg votes returned HTTP {status}: {body}");
        }
        Ok(resp.json::<Vec<TopGgVote>>().await.unwrap_or_default())
    }
}

/// Authorization header for Discord API calls made with the bot token.
/// Kept separate so the top.gg token can never leak into Discord requests.
pub fn discord_auth_header(discord_bot_token: &str) -> String {
    format!("Bot {discord_bot_token}")
}

/// top.gg uses a bare Bearer token (the App Token), never the Discord bot token.
pub fn topgg_auth_header(app_token: &str) -> String {
    format!("Bearer {app_token}")
}

/// Counts guilds the bot currently belongs to via Discord's `/users/@me/guilds`.
pub async fn count_discord_guilds(
    http: &reqwest::Client,
    discord_bot_token: &str,
) -> anyhow::Result<i64> {
    let resp = http
        .get("https://discord.com/api/v10/users/@me/guilds")
        .header(
            reqwest::header::AUTHORIZATION,
            discord_auth_header(discord_bot_token),
        )
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        anyhow::bail!("Discord guilds endpoint returned HTTP {status}");
    }
    let guilds: Vec<serde_json::Value> = resp.json().await.unwrap_or_default();
    Ok(guilds.len() as i64)
}

/// Spawns a background autoposter that pushes the live server count to top.gg every 30 minutes.
pub fn spawn_topgg_autoposter(
    http: reqwest::Client,
    discord_bot_token: String,
    topgg: TopGgClient,
) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(AUTOPOST_INTERVAL_SECS));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            match count_discord_guilds(&http, &discord_bot_token).await {
                Ok(count) => match topgg.post_server_count(count).await {
                    Ok(()) => info!(server_count = count, "Posted server count to top.gg."),
                    Err(err) => warn!(error = ?err, "Failed to post server count to top.gg."),
                },
                Err(err) => warn!(error = ?err, "Failed to count Discord guilds for top.gg stats."),
            }
        }
    });
}

/// Grants the vote bonus when `user_id` actually appears in top.gg's recent votes.
/// Returns the entitlement, or `None` when the user has no recent vote or is on cooldown.
pub async fn backfill_vote(
    db: &Database,
    topgg: &TopGgClient,
    user_id: &str,
) -> anyhow::Result<Option<crate::premium::PremiumEntitlement>> {
    let votes = topgg
        .recent_votes()
        .await
        .map_err(|e| anyhow::anyhow!("Gagal memeriksa vote top.gg: {e}"))?;
    if !votes.iter().any(|v| v.id == user_id) {
        return Ok(None);
    }
    let granted = PremiumService::handle_topgg_vote(db, user_id)
        .await
        .map_err(|e| anyhow::anyhow!("Gagal memberi bonus vote: {e}"))?;
    if granted.is_none() {
        error!(user_id, "top.gg vote matched but cooldown prevented granting premium.");
    }
    Ok(granted)
}

use crate::database::Database;
use crate::models::ServerSettings;
use crate::premium::{PremiumPurchase, PremiumTier, proof_channel_id};
use crate::utils::theme::{
    COLOR_DANGER, COLOR_GOLD, COLOR_SUCCESS, v2_action_row, v2_btn, v2_container, v2_divider,
    v2_text,
};
use std::sync::Arc;
use tracing::warn;
use twilight_http::Client as HttpClient;
use twilight_model::{
    channel::message::{
        MessageFlags,
        component::{ButtonStyle, Component},
    },
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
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

/// Builds the Components V2 card posted to the QRIS proof channel (and updated on admin review).
pub fn render_premium_invoice_notice_v2(
    purchase: &PremiumPurchase,
    subtitle: Option<&str>,
) -> Vec<Component> {
    let tier_label = PremiumTier::from_str(&purchase.tier)
        .map(|t| t.label().to_string())
        .unwrap_or_else(|| purchase.tier.to_uppercase());
    let accent = match purchase.status.as_str() {
        "approved" => COLOR_SUCCESS,
        "rejected" => COLOR_DANGER,
        _ => COLOR_GOLD,
    };
    let proof_text = purchase
        .proof
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("`{s}`"))
        .unwrap_or_else(|| {
            format!(
                "_Menunggu bukti transfer — kirim screenshot QRIS ke <#{}>_",
                proof_channel_id()
            )
        });
    let mut lines = vec![
        format!("## 🧾 QRIS Premium Invoice #{}", purchase.id),
        subtitle
            .map(ToString::to_string)
            .unwrap_or_else(|| match purchase.status.as_str() {
                "submitted" => "📩 **Bukti / referensi QRIS dikirim** — menunggu verifikasi admin.".into(),
                "approved" => "✅ **Pembayaran disetujui** — Premium 30 hari aktif!".into(),
                "rejected" => "❌ **Pembayaran ditolak**.".into(),
                _ => "💳 **Order QRIS baru dibuat** — menunggu bukti transfer.".into(),
            }),
        String::new(),
        format!("• **Buyer:** <@{}> (`{}`)", purchase.user_id, purchase.user_id),
        format!(
            "• **Paket:** **{}** — **${:.2}** / 30 hari",
            tier_label,
            purchase.amount_usd_cents as f64 / 100.0
        ),
        format!("• **Status:** `{}`", purchase.status),
        format!("• **Bukti / Ref:** {proof_text}"),
    ];
    if let Some(note) = purchase.note.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("• **Catatan Admin:** {note}"));
    }

    let mut children = vec![v2_text(lines.join("\n"))];
    if matches!(purchase.status.as_str(), "pending_payment" | "submitted") {
        children.push(v2_divider());
        children.push(v2_action_row(vec![
            v2_btn(
                format!("eco:prem:approve:{}", purchase.id),
                "✅ Approve (30d)",
                ButtonStyle::Success,
                false,
            ),
            v2_btn(
                format!("eco:prem:reject:{}", purchase.id),
                "❌ Reject",
                ButtonStyle::Danger,
                false,
            ),
        ]));
    }
    vec![v2_container(accent, children)]
}

/// Resolves the guild ID owning a Discord channel (used to construct direct channel jump links).
pub async fn resolve_channel_guild_id(http: &HttpClient, channel_id_str: &str) -> Option<String> {
    let cid = parse_channel_id(channel_id_str)?;
    let channel = http.channel(cid).await.ok()?.model().await.ok()?;
    channel.guild_id.map(|g| g.get().to_string())
}

/// Posts a QRIS purchase / payment-proof notification card into the configured proof channel.
pub async fn notify_premium_qris_channel(
    http: Arc<HttpClient>,
    purchase: PremiumPurchase,
    subtitle: Option<String>,
) {
    let raw_cid = proof_channel_id();
    let Some(channel_id) = parse_channel_id(&raw_cid) else {
        warn!(channel_id = %raw_cid, "PREMIUM_PROOF_CHANNEL_ID tidak valid");
        return;
    };
    let comps = render_premium_invoice_notice_v2(&purchase, subtitle.as_deref());
    if let Err(err) = http
        .create_message(channel_id)
        .flags(MessageFlags::IS_COMPONENTS_V2)
        .components(&comps)
        .await
    {
        warn!(
            error = ?err,
            channel_id = channel_id.get(),
            purchase_id = purchase.id,
            "Gagal mengirim notifikasi QRIS Premium ke channel Discord"
        );
    }
}

/// DMs a buyer when an admin approves or rejects their QRIS invoice.
pub async fn notify_premium_decision(http: Arc<HttpClient>, purchase: PremiumPurchase) {
    let Ok(uid) = purchase.user_id.parse::<u64>() else {
        return;
    };
    let tier_name = PremiumTier::from_str(&purchase.tier)
        .map(|t| t.label().to_string())
        .unwrap_or_else(|| purchase.tier.clone());
    let ch = proof_channel_id();
    let msg = match purchase.status.as_str() {
        "approved" => format!(
            "✅ **Invoice Premium #{} disetujui!**\nPaket **{tier_name}** aktif selama **30 hari**. Cek `/premium status` di Discord!",
            purchase.id
        ),
        "rejected" => {
            let reason = purchase.note.as_deref().unwrap_or("-");
            format!(
                "❌ **Invoice Premium #{} ditolak.**\nCatatan: {reason}\nHubungi admin di <#{ch}> jika ada kendala.",
                purchase.id
            )
        }
        _ => return,
    };
    let _ = send_dm(&http, Id::new(uid), &msg).await;
}

/// DMs a user when an admin grants them Premium directly via `/premium grant`.
pub async fn notify_premium_granted(
    http: Arc<HttpClient>,
    user_id: String,
    tier_label: String,
    days: i64,
) {
    let Ok(uid) = user_id.parse::<u64>() else {
        return;
    };
    let msg = format!(
        "👑 **Akun Premium diaktifkan oleh Admin!**\nPaket **{tier_label}** aktif selama **{days} hari**. Cek `/premium status` di Discord!"
    );
    let _ = send_dm(&http, Id::new(uid), &msg).await;
}

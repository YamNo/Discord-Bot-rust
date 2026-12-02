use crate::database::Database;
use crate::models::{ServerSettings, VexoraError, VexoraResult};
use crate::premium::{PremiumPurchase, PremiumService, PremiumTier, proof_channel_id};
use crate::utils::now_unix;
use crate::utils::theme::{
    COLOR_DANGER, COLOR_GOLD, COLOR_SUCCESS, v2_action_row, v2_btn, v2_container, v2_divider,
    v2_media_gallery, v2_text,
};
use std::sync::Arc;
use tracing::warn;
use twilight_http::Client as HttpClient;
use twilight_model::{
    channel::message::{
        Embed,
        component::{ButtonStyle, Component},
    },
    http::attachment::Attachment,
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, UserMarker},
    },
};
use twilight_util::builder::embed::{EmbedBuilder, EmbedFooterBuilder, ImageSource};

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

fn invoice_summary_parts(purchase: &PremiumPurchase, subtitle: Option<&str>) -> (String, u32, String) {
    let tier_def = PremiumService::find_tier(&purchase.tier);
    let tier_label = tier_def
        .as_ref()
        .map(|t| t.badge.to_string())
        .unwrap_or_else(|| purchase.tier.to_uppercase());
    let duration_txt = if tier_def.as_ref().is_some_and(|t| t.is_permanent) {
        "Permanent".to_string()
    } else {
        "30 hari".to_string()
    };
    let is_paypal = purchase.payment_method.eq_ignore_ascii_case("paypal");
    let idr_txt = if is_paypal {
        String::new()
    } else {
        tier_def
            .as_ref()
            .map(|t| {
                format!(
                    " / Rp {} (incl. fee Rp {})",
                    crate::utils::formatting::format_coins(t.total_idr),
                    crate::utils::formatting::format_coins(t.admin_fee_idr)
                )
            })
            .unwrap_or_default()
    };
    let method_label = if is_paypal {
        "PayPal"
    } else {
        "QRIS Indonesia"
    };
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
                "_Menunggu bukti transfer — upload screenshot di dashboard atau kirim ke <#{}>_",
                proof_channel_id()
            )
        });
    let mut lines = vec![
        subtitle
            .map(ToString::to_string)
            .unwrap_or_else(|| match purchase.status.as_str() {
                "submitted" => format!("📩 **Bukti {method_label} dikirim** — menunggu verifikasi admin."),
                "approved" => format!("✅ **Pembayaran disetujui** — Premium aktif ({duration_txt})!"),
                "rejected" => "❌ **Pembayaran ditolak**.".into(),
                _ => format!("💳 **Order {method_label} baru dibuat** — menunggu bukti transfer."),
            }),
        String::new(),
        format!(
            "• **Server:** `{}`",
            purchase
                .guild_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Personal")
        ),
        format!("• **Buyer:** <@{}> (`{}`)", purchase.user_id, purchase.user_id),
        format!(
            "• **Paket:** **{}** — **${:.2}**{} • **{}**",
            tier_label,
            purchase.amount_usd_cents as f64 / 100.0,
            idr_txt,
            duration_txt
        ),
        format!("• **Metode:** {method_label}"),
        format!("• **Status:** `{}`", purchase.status),
        format!("• **Bukti / Ref:** {proof_text}"),
    ];
    if let Some(note) = purchase.note.as_deref().filter(|s| !s.trim().is_empty()) {
        lines.push(format!("• **Catatan Admin:** {note}"));
    }
    (format!("🧾 Premium Invoice #{}", purchase.id), accent, lines.join("\n"))
}

fn invoice_action_row(purchase: &PremiumPurchase) -> Option<Component> {
    if !matches!(purchase.status.as_str(), "pending_payment" | "submitted") {
        return None;
    }
    let approve_label = if PremiumTier::from_str(&purchase.tier).is_some_and(|t| t.is_permanent()) {
        "✅ Approve (Permanent)"
    } else {
        "✅ Approve (30d)"
    };
    Some(v2_action_row(vec![
        v2_btn(
            format!("eco:prem:approve:{}", purchase.id),
            approve_label,
            ButtonStyle::Success,
            false,
        ),
        v2_btn(
            format!("eco:prem:reject:{}", purchase.id),
            "❌ Reject",
            ButtonStyle::Danger,
            false,
        ),
    ]))
}

/// Builds a standard Discord Embed for channel proof notifications (supports attached screenshots cleanly).
pub fn render_premium_invoice_embed(
    purchase: &PremiumPurchase,
    subtitle: Option<&str>,
    attachment_filename: Option<&str>,
) -> Embed {
    let (title, color, desc) = invoice_summary_parts(purchase, subtitle);
    let mut b = EmbedBuilder::new()
        .title(title)
        .description(desc)
        .color(color)
        .footer(EmbedFooterBuilder::new(format!(
            "Approve via tombol di bawah atau /premium approve invoice_id:{}",
            purchase.id
        )));
    if let Some(fname) = attachment_filename {
        if let Ok(src) = ImageSource::attachment(fname) {
            b = b.image(src);
        }
    }
    b.build()
}

/// Builds the Components V2 card posted to the QRIS proof channel (and updated on admin review).
pub fn render_premium_invoice_notice_v2(
    purchase: &PremiumPurchase,
    subtitle: Option<&str>,
) -> Vec<Component> {
    render_premium_invoice_notice_with_image_v2(purchase, subtitle, None)
}

/// Builds the Components V2 QRIS notice card with an optional uploaded screenshot attachment.
pub fn render_premium_invoice_notice_with_image_v2(
    purchase: &PremiumPurchase,
    subtitle: Option<&str>,
    attachment_filename: Option<&str>,
) -> Vec<Component> {
    let (title, accent, desc) = invoice_summary_parts(purchase, subtitle);
    let mut children = vec![v2_text(format!("## {title}\n{desc}"))];
    if let Some(fname) = attachment_filename {
        let att_url = format!("attachment://{fname}");
        children.push(v2_media_gallery(vec![(
            att_url.as_str(),
            Some("Screenshot Bukti Transfer"),
        )]));
    }
    if let Some(row) = invoice_action_row(purchase) {
        children.push(v2_divider());
        children.push(row);
    }
    vec![v2_container(accent, children)]
}

#[derive(Clone, Debug)]
pub struct UploadedProofImage {
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

fn decode_base64_str(input: &str) -> Option<Vec<u8>> {
    let mut clean = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if !b.is_ascii_whitespace() {
            clean.push(b);
        }
    }
    if clean.is_empty() || clean.len() % 4 != 0 {
        return None;
    }
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for (idx, chunk) in clean.chunks_exact(4).enumerate() {
        let last_chunk = (idx + 1) * 4 == clean.len();
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        if chunk[2] == b'=' {
            if !last_chunk || chunk[3] != b'=' {
                return None;
            }
            out.push((a << 2) | (b >> 4));
        } else if chunk[3] == b'=' {
            if !last_chunk {
                return None;
            }
            let c = val(chunk[2])?;
            out.push((a << 2) | (b >> 4));
            out.push((b << 4) | (c >> 2));
        } else {
            let c = val(chunk[2])?;
            let d = val(chunk[3])?;
            out.push((a << 2) | (b >> 4));
            out.push((b << 4) | (c >> 2));
            out.push((c << 6) | d);
        }
    }
    Some(out)
}

/// Validates and decodes a browser image `data:image/...;base64,...` URI for Discord upload.
pub fn decode_proof_image_data_url(
    data_url: &str,
    invoice_id: i64,
    max_bytes: usize,
) -> VexoraResult<UploadedProofImage> {
    let trimmed = data_url.trim();
    let (header, b64) = trimmed
        .split_once(";base64,")
        .ok_or_else(|| VexoraError::Validation("Format gambar bukti TF tidak valid.".into()))?;
    let mime = header
        .strip_prefix("data:")
        .unwrap_or("")
        .to_ascii_lowercase();
    let (ext, content_type) = match mime.as_str() {
        "image/png" => ("png", "image/png"),
        "image/jpeg" | "image/jpg" => ("jpg", "image/jpeg"),
        "image/webp" => ("webp", "image/webp"),
        "image/gif" => ("gif", "image/gif"),
        _ => {
            return Err(VexoraError::Validation(
                "Format screenshot harus PNG, JPG, WEBP, atau GIF.".into(),
            ));
        }
    };
    let bytes = decode_base64_str(b64)
        .ok_or_else(|| VexoraError::Validation("Data gambar base64 tidak valid.".into()))?;
    if bytes.is_empty() {
        return Err(VexoraError::Validation("File gambar kosong.".into()));
    }
    if bytes.len() > max_bytes {
        return Err(VexoraError::Validation(format!(
            "Ukuran gambar terlalu besar (maksimal {} MB).",
            max_bytes / (1024 * 1024)
        )));
    }
    Ok(UploadedProofImage {
        filename: format!("bukti-tf-{invoice_id}.{ext}"),
        content_type: content_type.to_string(),
        bytes,
    })
}

/// Builds an RFC 7578 `multipart/form-data` payload (`payload_json` + `files[0]`) for Discord Webhooks.
pub fn build_discord_webhook_file_multipart(
    payload_json: &serde_json::Value,
    filename: &str,
    file_content_type: &str,
    file_bytes: &[u8],
) -> (String, Vec<u8>) {
    let boundary = format!("----VexoraDiscordBoundary{}", now_unix());
    let meta_str = serde_json::to_string(payload_json).unwrap_or_else(|_| "{}".into());

    let mut body = Vec::with_capacity(meta_str.len() + file_bytes.len() + 512);
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n",
    );
    body.extend_from_slice(meta_str.as_bytes());
    body.extend_from_slice(b"\r\n");

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"files[0]\"; filename=\"{filename}\"\r\nContent-Type: {file_content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    (format!("multipart/form-data; boundary={boundary}"), body)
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
    let _ = notify_premium_qris_with_image(
        Some(http),
        reqwest::Client::new(),
        purchase,
        subtitle,
        None,
    )
    .await;
}

/// Sends a payment invoice & optional uploaded screenshot either to `PREMIUM_PROOF_WEBHOOK_URL`
/// (Discord Webhook) or directly via the bot to `PREMIUM_PROOF_CHANNEL_ID` (`1577309391462334514`).
pub async fn notify_premium_qris_with_image(
    http_bot: Option<Arc<HttpClient>>,
    http_client: reqwest::Client,
    purchase: PremiumPurchase,
    subtitle: Option<String>,
    image: Option<UploadedProofImage>,
) -> Result<&'static str, String> {
    let webhook_url = std::env::var("PREMIUM_PROOF_WEBHOOK_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut last_err: Option<String> = None;

    if let Some(url) = webhook_url {
        let tier_def = PremiumService::find_tier(&purchase.tier);
        let tier_label = tier_def
            .as_ref()
            .map(|t| t.badge.to_string())
            .unwrap_or_else(|| purchase.tier.to_uppercase());
        let duration_txt = if tier_def.as_ref().is_some_and(|t| t.is_permanent) {
            "Permanent"
        } else {
            "30 hari"
        };
        let is_paypal = purchase.payment_method.eq_ignore_ascii_case("paypal");
        let idr_txt = if is_paypal {
            String::new()
        } else {
            tier_def
                .as_ref()
                .map(|t| {
                    format!(
                        " / Rp {} (+fee Rp {})",
                        crate::utils::formatting::format_coins(t.total_idr),
                        crate::utils::formatting::format_coins(t.admin_fee_idr)
                    )
                })
                .unwrap_or_default()
        };
        let method_label = if is_paypal {
            "PayPal"
        } else {
            "QRIS Indonesia"
        };
        let proof_val = purchase
            .proof
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Menunggu bukti transfer")
            .to_string();
        let desc = subtitle.clone().unwrap_or_else(|| {
            if image.is_some() {
                format!("📩 **Screenshot bukti transfer ({method_label}) diupload dari Web Dashboard!**")
            } else {
                format!("🧾 **Update order Premium ({method_label}).**")
            }
        });
        let server_val = purchase
            .guild_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Personal");
        let mut embed = serde_json::json!({
            "title": format!("🧾 Premium Invoice #{}", purchase.id),
            "description": desc,
            "color": COLOR_GOLD,
            "fields": [
                { "name": "Server ID", "value": format!("`{server_val}`"), "inline": true },
                { "name": "Buyer", "value": format!("<@{}> (`{}`)", purchase.user_id, purchase.user_id), "inline": true },
                { "name": "Paket", "value": format!("{tier_label} — ${:.2}{idr_txt} ({duration_txt})", purchase.amount_usd_cents as f64 / 100.0), "inline": true },
                { "name": "Metode", "value": method_label, "inline": true },
                { "name": "Status", "value": purchase.status, "inline": true },
                { "name": "Bukti / Ref", "value": proof_val, "inline": false },
            ],
            "footer": { "text": format!("Approve: /premium approve invoice_id:{} | Web Admin", purchase.id) },
            "timestamp": chrono::Utc::now().to_rfc3339(),
        });
        if let Some(img) = &image {
            embed["image"] = serde_json::json!({ "url": format!("attachment://{}", img.filename) });
        }
        let mut payload = serde_json::json!({
            "username": "VEXORA Payment Proof",
            "embeds": [embed],
        });
        if let Some(img) = &image {
            payload["attachments"] = serde_json::json!([{
                "id": 0,
                "filename": img.filename,
                "description": "Screenshot bukti transfer"
            }]);
        }
        let resp = if let Some(img) = &image {
            let (ct, body) = build_discord_webhook_file_multipart(
                &payload,
                &img.filename,
                &img.content_type,
                &img.bytes,
            );
            http_client
                .post(&url)
                .header(reqwest::header::CONTENT_TYPE, ct)
                .body(body)
                .send()
                .await
        } else {
            http_client.post(&url).json(&payload).send().await
        };
        match resp {
            Ok(r) if r.status().is_success() => return Ok("webhook"),
            Ok(r) => {
                let status = r.status();
                let txt = r.text().await.unwrap_or_default();
                let msg = format!("Webhook HTTP {status}: {txt}");
                warn!(error = %msg, "PREMIUM_PROOF_WEBHOOK_URL gagal; fallback ke bot channel");
                last_err = Some(msg);
            }
            Err(err) => {
                let msg = format!("Webhook request error: {err}");
                warn!(error = %msg, "PREMIUM_PROOF_WEBHOOK_URL error; fallback ke bot channel");
                last_err = Some(msg);
            }
        }
    }

    let Some(http) = http_bot else {
        return Err(last_err.unwrap_or_else(|| "Bot Discord HTTP client belum tersedia.".into()));
    };
    let raw_cid = proof_channel_id();
    let Some(channel_id) = parse_channel_id(&raw_cid) else {
        let msg = format!("PREMIUM_PROOF_CHANNEL_ID tidak valid: {raw_cid}");
        warn!("{msg}");
        return Err(msg);
    };
    let attachment_fname = image.as_ref().map(|i| i.filename.as_str());
    let embed = render_premium_invoice_embed(&purchase, subtitle.as_deref(), attachment_fname);
    let embeds = [embed];
    let rows: Vec<Component> = invoice_action_row(&purchase).into_iter().collect();
    let atts: Vec<Attachment> = image
        .map(|img| vec![Attachment::from_bytes(img.filename, img.bytes, 1)])
        .unwrap_or_default();

    let mut req = http.create_message(channel_id).embeds(&embeds);
    if !rows.is_empty() {
        req = req.components(&rows);
    }
    let res = if atts.is_empty() {
        req.await
    } else {
        req.attachments(&atts).await
    };
    match res {
        Ok(_) => Ok("channel"),
        Err(err) => {
            let msg = format!("Channel {raw_cid} error: {err}");
            warn!(
                error = %msg,
                channel_id = channel_id.get(),
                purchase_id = purchase.id,
                "Gagal mengirim notifikasi QRIS/PayPal Premium ke channel Discord"
            );
            Err(msg)
        }
    }
}

/// DMs a buyer when an admin approves or rejects their invoice.
pub async fn notify_premium_decision(http: Arc<HttpClient>, purchase: PremiumPurchase) {
    let Ok(uid) = purchase.user_id.parse::<u64>() else {
        return;
    };
    let tier = PremiumTier::from_str(&purchase.tier);
    let tier_name = tier
        .map(|t| t.label().to_string())
        .unwrap_or_else(|| purchase.tier.clone());
    let duration = if tier.is_some_and(|t| t.is_permanent()) {
        "Permanent (Seumur Hidup)"
    } else {
        "30 hari"
    };
    let ch = proof_channel_id();
    let server_note = purchase
        .guild_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|g| format!(" untuk Server `{g}`"))
        .unwrap_or_default();
    let msg = match purchase.status.as_str() {
        "approved" => format!(
            "✅ **Invoice Premium #{}{server_note} disetujui!**\nPaket **{tier_name}** aktif selama **{duration}**. Cek `/premium status` di server Discord!",
            purchase.id
        ),
        "rejected" => {
            let reason = purchase.note.as_deref().unwrap_or("-");
            format!(
                "❌ **Invoice Premium #{}{server_note} ditolak.**\nCatatan: {reason}\nHubungi admin di <#{ch}> jika ada kendala.",
                purchase.id
            )
        }
        _ => return,
    };
    let _ = send_dm(&http, Id::new(uid), &msg).await;
}

/// Hardcoded channel ID untuk log aktivitas bot (invite/keluar server) — tidak disimpan di `.env`.
pub const BOT_ACTIVITY_LOG_CHANNEL_ID: u64 = 1577497527354265702;

fn discord_guild_icon_url(guild_id: &str, icon: Option<&str>) -> Option<String> {
    let hash = icon?.trim();
    if hash.is_empty() {
        return None;
    }
    let ext = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!(
        "https://cdn.discordapp.com/icons/{guild_id}/{hash}.{ext}?size=256"
    ))
}

/// Membangun Embed Discord log ketika bot di-invite ke server baru atau keluar/di-kick dari server.
pub fn render_bot_guild_event_embed(
    joined: bool,
    guild_id: &str,
    guild_name: &str,
    icon: Option<&str>,
    owner_id: Option<&str>,
    member_count: Option<u64>,
    total_guilds: usize,
) -> Embed {
    let now = now_unix();
    let (title, color, summary) = if joined {
        (
            "📥 Bot Di-invite ke Server Baru",
            COLOR_SUCCESS,
            "VEXORA baru saja bergabung ke sebuah server Discord.",
        )
    } else {
        (
            "📤 Bot Keluar / Di-kick dari Server",
            COLOR_DANGER,
            "VEXORA baru saja keluar atau dihapus dari sebuah server Discord.",
        )
    };

    let mut lines = vec![
        summary.to_string(),
        String::new(),
        format!("• **Server:** **{guild_name}** (`{guild_id}`)"),
    ];
    if let Some(oid) = owner_id.filter(|s| !s.trim().is_empty()) {
        lines.push(format!("• **Owner:** <@{oid}> (`{oid}`)"));
    }
    if let Some(mc) = member_count {
        lines.push(format!("• **Member:** **{mc}** user"));
    }
    lines.push(format!("• **Total Server Bot:** **{total_guilds}** server"));
    lines.push(format!("• **Waktu:** <t:{now}:F> (<t:{now}:R>)"));

    let mut builder = EmbedBuilder::new()
        .title(title)
        .description(lines.join("\n"))
        .color(color)
        .footer(EmbedFooterBuilder::new("VEXORA Server Activity Log"));

    if let Some(icon_url) = discord_guild_icon_url(guild_id, icon) {
        if let Ok(src) = ImageSource::url(icon_url) {
            builder = builder.thumbnail(src);
        }
    }

    builder.build()
}

async fn send_activity_log_embed(http: &HttpClient, embed: Embed) {
    let channel_id: Id<ChannelMarker> = Id::new(BOT_ACTIVITY_LOG_CHANNEL_ID);
    let embeds = [embed];
    if let Err(err) = http.create_message(channel_id).embeds(&embeds).await {
        warn!(
            error = ?err,
            channel_id = BOT_ACTIVITY_LOG_CHANNEL_ID,
            "Gagal mengirim log aktivitas server ke channel Discord"
        );
    }
}

/// Mengirim log ke channel `1577497527354265702` ketika bot di-invite ke server baru.
pub async fn notify_bot_guild_join(
    http: Arc<HttpClient>,
    guild_id: &str,
    guild_name: &str,
    icon: Option<&str>,
    owner_id: &str,
    member_count: Option<u64>,
    total_guilds: usize,
) {
    let embed = render_bot_guild_event_embed(
        true,
        guild_id,
        guild_name,
        icon,
        Some(owner_id),
        member_count,
        total_guilds,
    );
    send_activity_log_embed(&http, embed).await;
}

/// Mengirim log ke channel `1577497527354265702` ketika bot keluar / di-kick dari server.
pub async fn notify_bot_guild_leave(
    http: Arc<HttpClient>,
    guild_id: &str,
    guild_name: &str,
    icon: Option<&str>,
    total_guilds: usize,
) {
    let embed = render_bot_guild_event_embed(
        false,
        guild_id,
        guild_name,
        icon,
        None,
        None,
        total_guilds,
    );
    send_activity_log_embed(&http, embed).await;
}

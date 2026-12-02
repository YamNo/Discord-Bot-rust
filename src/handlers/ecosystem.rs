use crate::cache::RealtimeEvent;
use crate::cards::CardService;
use crate::commands::ecosystem_views;
use crate::guilds::GuildService;
use crate::handlers::BotContext;
use crate::marketplace::MarketplaceService;
use crate::models::{Player, RpgZone, VexoraError, VexoraResult};
use crate::pets::PetService;
use crate::premium::{PremiumService, topgg::TopGgClient};
use crate::progression::{BattlePassService, EventService, PrestigeService, QuestService};
use crate::rpg::RpgService;
use crate::tournaments::TournamentService;
use crate::utils::formatting::format_coins;
use crate::utils::theme::{
    COLOR_PURPLE, embed_update, v2_container, v2_modal, v2_response, v2_text, v2_update,
};
use crate::utils::{Lang, tr};
use std::sync::Arc;
use twilight_model::{
    application::interaction::{Interaction, message_component::MessageComponentInteractionData},
    channel::message::{MessageFlags, component::TextInputStyle},
};

/// Returns `None` when top.gg REST credentials are absent, `Some(Ok(true/false))` with the grant
/// result, or `Some(Err(message))` when the API call failed.
async fn claim_topgg_vote(
    ctx: &BotContext,
    user_id: &str,
) -> Option<Result<bool, String>> {
    let bot_id = std::env::var("TOPGG_BOT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let token = std::env::var("TOPGG_TOKEN")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let (Some(bot_id), Some(token)) = (bot_id, token) else {
        return None;
    };
    let client = TopGgClient::new(bot_id, token, reqwest::Client::new());
    match crate::premium::topgg::backfill_vote(&ctx.db, &client, user_id).await {
        Ok(Some(_)) => Some(Ok(true)),
        Ok(None) => Some(Ok(false)),
        Err(e) => Some(Err(format!("⚠️ {e}"))),
    }
}

/// Handles submission of the QRIS proof reference modal and notifies the proof channel.
pub async fn handle_premium_proof_modal(
    ctx: &BotContext,
    interaction: &Interaction,
    purchase_id: i64,
    user_id: &str,
    proof: &str,
    lang: Lang,
) -> VexoraResult<bool> {
    let purchase = PremiumService::submit_proof(&ctx.db, purchase_id, user_id, proof).await?;
    let http_notify = Arc::clone(&ctx.http);
    let purchase_notify = purchase.clone();
    tokio::spawn(async move {
        crate::notifications::notify_premium_qris_channel(http_notify, purchase_notify, None).await;
    });
    let ch_id = crate::premium::proof_channel_id();
    let msg = match lang {
        Lang::En => format!(
            "🧾 **Payment reference submitted for Invoice #{}!**\nAlso make sure you send your QRIS transfer screenshot in <#{ch_id}> so an admin can verify it right away.",
            purchase.id
        ),
        Lang::Id => format!(
            "🧾 **Referensi pembayaran untuk Invoice #{} terkirim!**\nPastikan juga kamu mengirim screenshot bukti transfer QRIS di channel <#{ch_id}> agar admin bisa langsung approve.",
            purchase.id
        ),
    };
    ctx.respond(
        interaction,
        &v2_response(vec![v2_container(
            crate::utils::theme::COLOR_SUCCESS,
            vec![v2_text(msg)],
        )]),
    )
    .await;
    Ok(true)
}

pub async fn handle_eco_component(
    ctx: &BotContext,
    interaction: &Interaction,
    data: &MessageComponentInteractionData,
    user_id: &str,
    player: &Player,
    lang: Lang,
) -> VexoraResult<bool> {
    let cid = data.custom_id.as_str();
    if !cid.starts_with("eco:") {
        return Ok(false);
    }

    // Vote bonus: eco:vote:check
    if cid == "eco:vote:check" {
        let notice = match claim_topgg_vote(&ctx, user_id).await {
            Some(Ok(true)) => tr(
                lang,
                "✅ Vote detected! Basic Premium active for 1 hour.",
                "✅ Vote terdeteksi! Basic Premium aktif 1 jam.",
            )
            .to_string(),
            Some(Ok(false)) => tr(
                lang,
                "No recent vote found (or you are still on the 12-hour cooldown).",
                "Belum ada vote terbaru (atau masih cooldown 12 jam).",
            )
            .to_string(),
            Some(Err(msg)) => msg,
            None => tr(
                lang,
                "top.gg vote checking is not configured (TOPGG_BOT_ID / TOPGG_TOKEN).",
                "Cek vote top.gg belum dikonfigurasi (TOPGG_BOT_ID / TOPGG_TOKEN).",
            )
            .to_string(),
        };
        let active = PremiumService::active_tier(&ctx.db, user_id).await;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_vote_v2(active.as_ref(), Some(&notice), lang)),
        )
        .await;
        return Ok(true);
    }

    // Premium QRIS buttons: submit proof modal, admin approve, admin reject
    if let Some(rest) = cid.strip_prefix("eco:prem:submit:") {
        let purchase_id = rest.parse::<i64>().map_err(|_| {
            VexoraError::Validation(tr(lang, "Invalid invoice ID.", "Nomor invoice tidak valid.").into())
        })?;
        let modal = v2_modal(
            format!("eco:modal:prem_proof:{purchase_id}"),
            tr(lang, "Submit QRIS Reference", "Kirim Referensi QRIS"),
            vec![(
                "proof",
                tr(lang, "QRIS transaction ID / sender name", "ID transaksi QRIS / nama pengirim"),
                Some(tr(lang, "Example: QRIS-20261201-1234", "Contoh: DANA/BCA a.n. Budi #1234")),
                true,
                3,
                160,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(true);
    }
    if let Some(rest) = cid.strip_prefix("eco:prem:approve:") {
        if !ctx.is_admin(user_id) {
            return Err(VexoraError::Validation(
                tr(
                    lang,
                    "Only bot admins (`ADMIN_USER_IDS`) can approve Premium invoices.",
                    "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat menyetujui invoice Premium.",
                )
                .into(),
            ));
        }
        let purchase_id = rest.parse::<i64>().map_err(|_| {
            VexoraError::Validation(tr(lang, "Invalid invoice ID.", "Nomor invoice tidak valid.").into())
        })?;
        let purchase = PremiumService::approve_purchase(&ctx.db, purchase_id, user_id).await?;
        let _ = ctx
            .db
            .record_audit(
                user_id,
                "admin:premium",
                "approve_purchase",
                Some(&format!("id={purchase_id} tier={}", purchase.tier)),
            )
            .await;
        let http_dm = Arc::clone(&ctx.http);
        let p_dm = purchase.clone();
        tokio::spawn(async move {
            crate::notifications::notify_premium_decision(http_dm, p_dm).await;
        });
        let duration_label = if crate::premium::PremiumTier::from_str(&purchase.tier)
            .is_some_and(|t| t.is_permanent())
        {
            "Permanent"
        } else {
            "30 hari"
        };
        let subtitle = format!("✅ **Disetujui oleh <@{user_id}>** — Premium aktif ({duration_label})!");
        let is_v2 = interaction
            .message
            .as_ref()
            .and_then(|m| m.flags)
            .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));
        let resp = if is_v2 {
            v2_update(crate::notifications::render_premium_invoice_notice_v2(
                &purchase,
                Some(&subtitle),
            ))
        } else {
            embed_update(vec![crate::notifications::render_premium_invoice_embed(
                &purchase,
                Some(&subtitle),
                None,
            )])
        };
        ctx.respond(interaction, &resp).await;
        return Ok(true);
    }
    if let Some(rest) = cid.strip_prefix("eco:prem:reject:") {
        if !ctx.is_admin(user_id) {
            return Err(VexoraError::Validation(
                tr(
                    lang,
                    "Only bot admins (`ADMIN_USER_IDS`) can reject Premium invoices.",
                    "Hanya admin bot (`ADMIN_USER_IDS`) yang dapat menolak invoice Premium.",
                )
                .into(),
            ));
        }
        let purchase_id = rest.parse::<i64>().map_err(|_| {
            VexoraError::Validation(tr(lang, "Invalid invoice ID.", "Nomor invoice tidak valid.").into())
        })?;
        let purchase = PremiumService::reject_purchase(
            &ctx.db,
            purchase_id,
            user_id,
            Some("Ditolak admin via Discord"),
        )
        .await?;
        let _ = ctx
            .db
            .record_audit(
                user_id,
                "admin:premium",
                "reject_purchase",
                Some(&format!("id={purchase_id}")),
            )
            .await;
        let http_dm = Arc::clone(&ctx.http);
        let p_dm = purchase.clone();
        tokio::spawn(async move {
            crate::notifications::notify_premium_decision(http_dm, p_dm).await;
        });
        let subtitle = format!("❌ **Ditolak oleh <@{user_id}>**");
        let is_v2 = interaction
            .message
            .as_ref()
            .and_then(|m| m.flags)
            .is_some_and(|f| f.contains(MessageFlags::IS_COMPONENTS_V2));
        let resp = if is_v2 {
            v2_update(crate::notifications::render_premium_invoice_notice_v2(
                &purchase,
                Some(&subtitle),
            ))
        } else {
            embed_update(vec![crate::notifications::render_premium_invoice_embed(
                &purchase,
                Some(&subtitle),
                None,
            )])
        };
        ctx.respond(interaction, &resp).await;
        return Ok(true);
    }

    // RPG Turn-Based Battle Buttons: eco:rpgb:<battle_id>:<action>
    if let Some(rest) = cid.strip_prefix("eco:rpgb:") {
        let mut parts = rest.splitn(2, ':');
        let bid = parts.next().unwrap_or("");
        let action = parts.next().unwrap_or("");
        let arc = ctx
            .rpg_battles
            .battles
            .get(bid)
            .map(|e| e.value().clone())
            .ok_or(VexoraError::SessionEnded)?;
        let comps = {
            let mut b = arc.lock().await;
            RpgService::take_battle_turn(&ctx.db, &mut b, user_id, action).await?;
            if b.finished && b.player_hp > 0 {
                let _ = QuestService::advance(&ctx.db, user_id, "d_adv_1", 1).await;
                let _ = QuestService::advance(&ctx.db, user_id, "w_mon_10", 1).await;
                if matches!(b.zone, RpgZone::Dungeon | RpgZone::Castle) {
                    let _ = QuestService::advance(&ctx.db, user_id, "w_dung_5", 1).await;
                }
                let _ = BattlePassService::add_exp(&ctx.db, user_id, 45).await;
            }
            ecosystem_views::render_rpg_battle_v2(&b, lang)
        };
        ctx.respond(interaction, &v2_update(comps)).await;
        return Ok(true);
    }

    // RPG Navigation & Actions
    if let Some(rest) = cid.strip_prefix("eco:rpg:") {
        if rest == "profile" {
            let ch = RpgService::require_character(&ctx.db, user_id).await?;
            let stats = RpgService::computed_stats(&ctx.db, &ch).await?;
            ctx.respond(
                interaction,
                &v2_update(ecosystem_views::render_rpg_profile_v2(&ch, &stats, None, lang)),
            )
            .await;
            return Ok(true);
        }
        if rest == "zone" {
            let z = data.values.first().map(String::as_str).unwrap_or("world");
            let battle = RpgService::start_battle(
                &ctx.db,
                &ctx.rpg_battles,
                user_id,
                RpgZone::from_str(z),
                false,
                false,
            )
            .await?;
            ctx.respond(
                interaction,
                &v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang)),
            )
            .await;
            return Ok(true);
        }
        if let Some(z) = rest.strip_prefix("adv:") {
            let battle = RpgService::start_battle(
                &ctx.db,
                &ctx.rpg_battles,
                user_id,
                RpgZone::from_str(z),
                false,
                false,
            )
            .await?;
            ctx.respond(
                interaction,
                &v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang)),
            )
            .await;
            return Ok(true);
        }
        if rest == "boss" || rest == "daily" {
            let ch = RpgService::require_character(&ctx.db, user_id).await?;
            let battle = RpgService::start_battle(
                &ctx.db,
                &ctx.rpg_battles,
                user_id,
                RpgZone::from_str(&ch.current_zone),
                rest == "boss",
                rest == "daily",
            )
            .await?;
            ctx.respond(
                interaction,
                &v2_response(ecosystem_views::render_rpg_battle_v2(&battle, lang)),
            )
            .await;
            return Ok(true);
        }
        if rest == "equip_view" {
            let ch = RpgService::require_character(&ctx.db, user_id).await?;
            let eq = RpgService::get_equipment(&ctx.db, user_id).await?;
            let inv = RpgService::get_inventory(&ctx.db, user_id).await?;
            ctx.respond(
                interaction,
                &v2_update(ecosystem_views::render_rpg_equipment_v2(&ch, &eq, &inv, None, lang)),
            )
            .await;
            return Ok(true);
        }
        if rest == "equip_sel" || rest == "upg_sel" {
            let eid: i64 = data
                .values
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let notice = if rest == "equip_sel" {
                let it = RpgService::equip_item(&ctx.db, user_id, eid).await?;
                match lang {
                    Lang::En => format!("✅ **{}** is now equipped!", it.name),
                    Lang::Id => format!("✅ **{}** sekarang terpasang!", it.name),
                }
            } else {
                let (it, cost) = RpgService::upgrade_equipment(&ctx.db, user_id, eid).await?;
                match lang {
                    Lang::En => format!("🔨 **{}** upgraded to **+{}** (-{}🪙)!", it.name, it.upgrade_level, format_coins(cost)),
                    Lang::Id => format!("🔨 **{}** di-upgrade ke **+{}** (-{}🪙)!", it.name, it.upgrade_level, format_coins(cost)),
                }
            };
            let ch = RpgService::require_character(&ctx.db, user_id).await?;
            let eq = RpgService::get_equipment(&ctx.db, user_id).await?;
            let inv = RpgService::get_inventory(&ctx.db, user_id).await?;
            ctx.respond(
                interaction,
                &v2_update(ecosystem_views::render_rpg_equipment_v2(
                    &ch,
                    &eq,
                    &inv,
                    Some(&notice),
                    lang,
                )),
            )
            .await;
            return Ok(true);
        }
        if rest == "skill_view" {
            let ch = RpgService::require_character(&ctx.db, user_id).await?;
            ctx.respond(
                interaction,
                &v2_update(ecosystem_views::render_rpg_skills_v2(&ch, None, lang)),
            )
            .await;
            return Ok(true);
        }
        if let Some(stat) = rest.strip_prefix("sp:") {
            let ch = RpgService::allocate_skill_point(&ctx.db, user_id, stat).await?;
            let msg = match lang {
                Lang::En => format!("⚡ Skill Point allocated to **{stat}**!"),
                Lang::Id => format!("⚡ Skill Point dialokasikan ke **{stat}**!"),
            };
            ctx.respond(
                interaction,
                &v2_update(ecosystem_views::render_rpg_skills_v2(&ch, Some(&msg), lang)),
            )
            .await;
            return Ok(true);
        }
    }

    // Pet Actions
    if let Some(rest) = cid.strip_prefix("eco:pet:") {
        let notice = if rest == "catch" {
            let p = PetService::catch_pet(&ctx.db, user_id).await?;
            match lang {
                Lang::En => format!("🎉 Caught **{}** (`{}`)!", p.nickname, p.rarity),
                Lang::Id => format!("🎉 Menangkap **{}** (`{}`)!", p.nickname, p.rarity),
            }
        } else if rest == "feed" {
            let p = PetService::feed_pet(&ctx.db, user_id, None).await?;
            let _ = QuestService::advance(&ctx.db, user_id, "d_feed_1", 1).await;
            match lang {
                Lang::En => format!("🍖 Fed **{}** (+30 EXP)!", p.nickname),
                Lang::Id => format!("🍖 **{}** diberi makan (+30 EXP)!", p.nickname),
            }
        } else if rest == "train" {
            let (p, lvl) = PetService::train_pet(&ctx.db, user_id, None).await?;
            match (lang, lvl) {
                (Lang::En, true) => format!("🏋️ **{}** leveled up to **Level {}**!", p.nickname, p.level),
                (Lang::En, false) => format!("🏋️ **{}** finished training (+75 EXP)!", p.nickname),
                (Lang::Id, true) => format!("🏋️ **{}** naik ke **Level {}**!", p.nickname, p.level),
                (Lang::Id, false) => format!("🏋️ **{}** selesai latihan (+75 EXP)!", p.nickname),
            }
        } else if rest == "evolve" {
            let p = PetService::evolve_pet(&ctx.db, user_id, None).await?;
            match lang {
                Lang::En => format!("✨ **{}** evolved to Stage {}!", p.nickname, p.evolution_stage),
                Lang::Id => format!("✨ **{}** berevolusi ke Stage {}!", p.nickname, p.evolution_stage),
            }
        } else if rest == "active" {
            let pid: i64 = data
                .values
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let p = PetService::set_active_pet(&ctx.db, user_id, pid).await?;
            match lang {
                Lang::En => format!("⭐ **{}** is now your Active Pet!", p.nickname),
                Lang::Id => format!("⭐ **{}** kini menjadi Active Pet!", p.nickname),
            }
        } else if let Some(mode) = rest.strip_prefix("battle:") {
            let (won, log, coins, exp) = PetService::battle(&ctx.db, user_id, mode, None).await?;
            let res = if won {
                tr(lang, "🏆 **VICTORY!**", "🏆 **MENANG!**")
            } else {
                tr(lang, "💨 **DEFEAT!**", "💨 **KALAH!**")
            };
            format!("{res} (+{coins}🪙, +{exp} Pet EXP)\n{log}")
        } else {
            String::new()
        };
        let pets = PetService::list_pets(&ctx.db, user_id).await?;
        let active = pets.first();
        let notice_opt = if notice.is_empty() { None } else { Some(notice.as_str()) };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_pet_profile_v2(active, &pets, notice_opt, lang)),
        )
        .await;
        return Ok(true);
    }

    // Card & Gacha Actions
    if let Some(rest) = cid.strip_prefix("eco:card:") {
        let mut pulled_items = None;
        let notice = if rest == "pack" {
            let pulled = CardService::open_card_pack(&ctx.db, user_id).await?;
            let _ = QuestService::advance(&ctx.db, user_id, "w_card_5", pulled.len() as i64).await;
            pulled_items = Some(pulled);
            tr(lang, "📦 Card Pack opened (3 Cards)!", "📦 Card Pack dibuka (3 Kartu)!").to_string()
        } else if let Some(g_rest) = rest.strip_prefix("gacha:") {
            let mut parts = g_rest.splitn(2, ':');
            let banner = parts.next().unwrap_or("standard");
            let count: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
            let (pulled, cost, pity) =
                CardService::pull_gacha(&ctx.db, user_id, banner, count).await?;
            let _ = QuestService::advance(&ctx.db, user_id, "w_card_5", pulled.len() as i64).await;
            pulled_items = Some(pulled);
            format!(
                "✨ Gacha **{count}x** (`{banner}`) (-{}🪙) • Pity: **{pity}/50**",
                format_coins(cost)
            )
        } else if rest == "battle" {
            let (won, log, coins) = CardService::card_battle(&ctx.db, user_id).await?;
            let res = if won {
                tr(lang, "🏆 **CARD BATTLE VICTORY!**", "🏆 **CARD BATTLE MENANG!**")
            } else {
                tr(lang, "💨 **DEFEAT!**", "💨 **KALAH!**")
            };
            format!("{res} (+{coins}🪙)\n{log}")
        } else {
            String::new()
        };
        let cards = CardService::list_cards(&ctx.db, user_id).await?;
        let album = CardService::album_stats(&ctx.db, user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_cards_v2(
                &cards,
                &album,
                pulled_items.as_deref(),
                if notice.is_empty() { None } else { Some(notice.as_str()) },
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Card PvP Duel Actions
    if let Some(rest) = cid.strip_prefix("eco:cardduel:") {
        let mut parts = rest.splitn(2, ':');
        let act = parts.next().unwrap_or("");
        let duel_id: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let notice = match act {
            "accept" => {
                let duel = CardService::get_duel(&ctx.db, duel_id).await?;
                if duel.opponent_id != user_id {
                    return Err(VexoraError::UnauthorizedAction);
                }
                let cards = CardService::list_cards(&ctx.db, user_id).await?;
                let auto_card = cards
                    .iter()
                    .max_by_key(|c| c.attack + c.defense + c.level * 5)
                    .map(|c| c.card_id.clone())
                    .ok_or_else(|| {
                        VexoraError::Validation(
                            "Kamu butuh minimal 1 kartu untuk menerima duel!".into(),
                        )
                    })?;
                let settled = CardService::accept_duel(&ctx.db, user_id, duel_id, &auto_card).await?;
                let won = settled.winner_id.as_deref() == Some(user_id);
                match (lang, won) {
                    (Lang::En, true) => format!("🏆 **DUEL WON!** `{}` vs `{}` (Your PWR {} vs {})", auto_card, settled.challenger_card_id, settled.opponent_power.unwrap_or(0), settled.challenger_power.unwrap_or(0)),
                    (Lang::En, false) => format!("💨 **DUEL LOST!** `{}` vs `{}` (Your PWR {} vs {})", auto_card, settled.challenger_card_id, settled.opponent_power.unwrap_or(0), settled.challenger_power.unwrap_or(0)),
                    (Lang::Id, true) => format!("🏆 **DUEL MENANG!** `{}` vs `{}` (PWR kamu {} vs {})", auto_card, settled.challenger_card_id, settled.opponent_power.unwrap_or(0), settled.challenger_power.unwrap_or(0)),
                    (Lang::Id, false) => format!("💨 **DUEL KALAH!** `{}` vs `{}` (PWR kamu {} vs {})", auto_card, settled.challenger_card_id, settled.opponent_power.unwrap_or(0), settled.challenger_power.unwrap_or(0)),
                }
            }
            "decline" => {
                CardService::decline_duel(&ctx.db, user_id, duel_id).await?;
                tr(lang, "❌ Duel declined.", "❌ Duel ditolak.").to_string()
            }
            _ => String::new(),
        };
        let duels = CardService::list_duels_for(&ctx.db, user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_card_duels_v2(
                &duels,
                if notice.is_empty() { None } else { Some(&notice) },
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Guild & Guild War Actions
    if cid == "eco:guild:deposit_modal" {
        let modal = v2_modal(
            "eco:modal:guild_deposit",
            tr(lang, "Donate to Guild Treasury", "Donasi ke Treasury Guild"),
            vec![(
                "amount",
                tr(lang, "Coin amount to donate", "Jumlah Coin yang ingin didonasikan"),
                Some(tr(lang, "Example: 500", "Contoh: 500")),
                true,
                1,
                10,
                TextInputStyle::Short,
            )],
        );
        ctx.respond(interaction, &modal).await;
        return Ok(true);
    }
    if let Some(rest) = cid.strip_prefix("eco:guild:") {
        let notice = match rest {
            "upgrade" => {
                let (g, cost) = GuildService::upgrade_guild(&ctx.db, user_id).await?;
                Some(match lang {
                    Lang::En => format!("⬆️ Guild upgraded to **Level {}** (-{}🪙 Treasury)!", g.level, format_coins(cost)),
                    Lang::Id => format!("⬆️ Guild naik ke **Level {}** (-{}🪙 Treasury)!", g.level, format_coins(cost)),
                })
            }
            "leave" => Some(GuildService::leave_guild(&ctx.db, user_id).await?),
            "lb" => {
                let lb = GuildService::leaderboard(&ctx.db).await?;
                let txt = if lb.is_empty() {
                    tr(lang, "No guilds registered yet.", "Belum ada Guild terdaftar.").to_string()
                } else {
                    lb.iter()
                        .enumerate()
                        .map(|(i, g)| format!("**#{} [{}] {}** — War Score {} ({}W-{}L) • Lv.{}", i + 1, g.tag, g.name, g.war_score, g.war_wins, g.war_losses, g.level))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                ctx.respond(
                    interaction,
                    &v2_response(vec![v2_container(
                        COLOR_PURPLE,
                        vec![v2_text(format!("## 🏆 VEXORA Guild Ranking\n\n{txt}"))],
                    )]),
                )
                .await;
                return Ok(true);
            }
            _ => None,
        };
        let g_info = GuildService::get_user_guild(&ctx.db, user_id).await?;
        let (mems, wars) = if let Some((g, _)) = &g_info {
            (
                GuildService::list_members(&ctx.db, g.id).await?,
                GuildService::list_wars(&ctx.db, Some(g.id)).await?,
            )
        } else {
            (vec![], vec![])
        };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_guild_v2(
                g_info.as_ref(),
                &mems,
                &wars,
                notice.as_deref(),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }
    if let Some(rest) = cid.strip_prefix("eco:gw:") {
        let mut parts = rest.splitn(2, ':');
        let act = parts.next().unwrap_or("");
        let wid: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let notice = if act == "accept" {
            let w = GuildService::accept_guild_war(&ctx.db, user_id, wid).await?;
            match lang {
                Lang::En => format!("⚔️ **Guild War #{}** has begun! Members can now click **Strike Guild War**!", w.id),
                Lang::Id => format!("⚔️ **Guild War #{}** telah dimulai! Seluruh member dapat klik **Serang Guild War**!", w.id),
            }
        } else {
            let (w, pts) = GuildService::strike_guild_war(&ctx.db, user_id, wid).await?;
            let _ = QuestService::advance(&ctx.db, user_id, "w_gw_1", 1).await;
            ctx.cache.emit(RealtimeEvent::GuildWarUpdated {
                war_id: w.id,
                challenger_score: w.challenger_score,
                defender_score: w.defender_score,
            });
            match lang {
                Lang::En => format!("⚔️ Your strike earned **+{pts} pts**! War Score: **{} vs {}** (Status: `{}`)", w.challenger_score, w.defender_score, w.status),
                Lang::Id => format!("⚔️ Seranganmu menyumbang **+{pts} poin**! Skor War: **{} vs {}** (Status: `{}`)", w.challenger_score, w.defender_score, w.status),
            }
        };
        let g_info = GuildService::get_user_guild(&ctx.db, user_id).await?;
        let (mems, wars) = if let Some((g, _)) = &g_info {
            (
                GuildService::list_members(&ctx.db, g.id).await?,
                GuildService::list_wars(&ctx.db, Some(g.id)).await?,
            )
        } else {
            (vec![], vec![])
        };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_guild_v2(
                g_info.as_ref(),
                &mems,
                &wars,
                Some(&notice),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Tournament Actions
    if let Some(rest) = cid.strip_prefix("eco:tour:") {
        let mut parts = rest.splitn(2, ':');
        let act = parts.next().unwrap_or("");
        let tid: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let notice = match act {
            "join" => {
                TournamentService::join_tournament(&ctx.db, tid, user_id).await?;
                let _ = QuestService::advance(&ctx.db, user_id, "w_tourney_3", 1).await;
                tr(lang, "🎟️ Successfully joined the tournament!", "🎟️ Berhasil bergabung ke turnamen!").to_string()
            }
            "leave" => {
                TournamentService::leave_tournament(&ctx.db, tid, user_id).await?;
                tr(lang, "🚪 You left the tournament.", "🚪 Kamu keluar dari turnamen.").to_string()
            }
            "start" => {
                let t = TournamentService::get_tournament(&ctx.db, tid).await?;
                if t.creator_id != user_id {
                    return Err(VexoraError::UnauthorizedAction);
                }
                TournamentService::start_tournament(&ctx.db, tid).await?;
                ctx.cache.emit(RealtimeEvent::TournamentUpdated {
                    tournament_id: tid,
                    status: "active".into(),
                });
                tr(lang, "🚀 Tournament started & brackets generated!", "🚀 Turnamen dimulai & bracket telah dibuat!").to_string()
            }
            "cancel" => {
                let refunded = TournamentService::cancel_tournament(&ctx.db, tid, user_id).await?;
                ctx.cache.emit(RealtimeEvent::TournamentUpdated {
                    tournament_id: tid,
                    status: "cancelled".into(),
                });
                match lang {
                    Lang::En => format!("❌ Tournament cancelled ({refunded} participants refunded)."),
                    Lang::Id => format!("❌ Turnamen dibatalkan ({refunded} peserta di-refund)."),
                }
            }
            _ => String::new(),
        };
        let t = TournamentService::get_tournament(&ctx.db, tid).await?;
        let players = TournamentService::list_players(&ctx.db, tid).await?;
        let matches = TournamentService::list_matches(&ctx.db, tid).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_tournament_v2(
                &t,
                &players,
                &matches,
                Some(&notice),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Marketplace Actions
    if let Some(rest) = cid.strip_prefix("eco:mkt:") {
        let notice = if rest == "buy_sel" {
            let lid: i64 = data
                .values
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let mtx = MarketplaceService::buy_listing(&ctx.db, user_id, lid).await?;
            ctx.cache.emit(RealtimeEvent::MarketUpdated {
                action: "sold".into(),
                listing_id: lid,
                title: mtx.item_key.clone(),
                price: mtx.price,
            });
            Some(match lang {
                Lang::En => format!("🛒 Purchased `{}` for **{}🪙**!", mtx.item_key, format_coins(mtx.price)),
                Lang::Id => format!("🛒 Berhasil membeli `{}` seharga **{}🪙**!", mtx.item_key, format_coins(mtx.price)),
            })
        } else {
            None
        };
        let updated = ctx.db.get_player(user_id).await?;
        let listings = MarketplaceService::browse(&ctx.db, None, None).await?;
        let hist = MarketplaceService::market_history(&ctx.db, None).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_marketplace_v2(
                &listings,
                &hist,
                &updated,
                notice.as_deref(),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Quests Actions
    if let Some(rest) = cid.strip_prefix("eco:quest:") {
        let (filter, notice) = if rest == "claim" {
            let (cnt, coins, xp, bp) = QuestService::claim_all_completed(&ctx.db, user_id).await?;
            (
                "all",
                Some(match lang {
                    Lang::En => format!(
                        "🎁 Claimed **{cnt} Quest(s)** → **+{}🪙**, **+{xp} XP**, **+{bp} BP EXP**!",
                        format_coins(coins)
                    ),
                    Lang::Id => format!(
                        "🎁 Berhasil klaim **{cnt} Quest** → **+{}🪙**, **+{xp} XP**, **+{bp} BP EXP**!",
                        format_coins(coins)
                    ),
                }),
            )
        } else if rest == "reroll" {
            let msg = QuestService::reroll_daily(&ctx.db, user_id).await?;
            ("daily", Some(msg))
        } else if let Some(f) = rest.strip_prefix("filter:") {
            (f, None)
        } else {
            ("all", None)
        };
        let qs = QuestService::ensure_user_quests(&ctx.db, user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_quests_v2(&qs, filter, notice.as_deref(), lang)),
        )
        .await;
        return Ok(true);
    }

    // Battle Pass Actions
    if let Some(rest) = cid.strip_prefix("eco:bp:") {
        let notice = if rest == "claim" {
            let (cnt, coins, extras) = BattlePassService::claim_all_rewards(&ctx.db, user_id).await?;
            let ex = if extras.is_empty() {
                String::new()
            } else {
                format!(" + {}", extras.join(", "))
            };
            Some(match lang {
                Lang::En => format!("🎁 Claimed **{cnt} tier(s)** → **+{}🪙**{ex}!", format_coins(coins)),
                Lang::Id => format!("🎁 Mengklaim **{cnt} tier** → **+{}🪙**{ex}!", format_coins(coins)),
            })
        } else if rest == "unlock" {
            BattlePassService::unlock_premium(&ctx.db, user_id).await?;
            Some(tr(
                lang,
                "👑 **Premium Battle Pass Season 1 activated!**",
                "👑 **Premium Battle Pass Season 1 aktif!**",
            ).into())
        } else {
            None
        };
        let bp = BattlePassService::get_or_create(&ctx.db, user_id).await?;
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_battlepass_v2(&bp, notice.as_deref(), lang)),
        )
        .await;
        return Ok(true);
    }

    // Seasonal Event Actions
    if let Some(rest) = cid.strip_prefix("eco:ev:") {
        let notice = if rest == "boss" {
            let (ev, dmg, tokens, coins) = EventService::attack_event_boss(&ctx.db, user_id).await?;
            ctx.cache.emit(RealtimeEvent::EventBossHit {
                event_id: ev.id,
                user_id: user_id.to_string(),
                damage: dmg,
                remaining_hp: ev.boss_hp,
            });
            Some(match lang {
                Lang::En => format!(
                    "⚔️ Attacked **{}** → **{} DMG**! (+{tokens} {}, +{coins}🪙)",
                    ev.boss_name, dmg, ev.currency_name
                ),
                Lang::Id => format!(
                    "⚔️ Serangan ke **{}** → **{} DMG**! (+{tokens} {}, +{coins}🪙)",
                    ev.boss_name, dmg, ev.currency_name
                ),
            })
        } else if rest == "shop_sel" {
            let item_id = data.values.first().map(String::as_str).unwrap_or("");
            Some(EventService::buy_event_item(&ctx.db, user_id, item_id).await?)
        } else {
            None
        };
        let ev = EventService::get_active_event(&ctx.db).await?;
        let (part, lb) = if let Some(e) = &ev {
            (
                Some(EventService::get_or_join_participant(&ctx.db, e.id, user_id).await?),
                EventService::leaderboard(&ctx.db, e.id).await?,
            )
        } else {
            (None, vec![])
        };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_event_v2(
                ev.as_ref(),
                part.as_ref(),
                &lb,
                notice.as_deref(),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Prestige Confirmation Action
    if cid == "eco:prestige:confirm" {
        let hist_new = PrestigeService::perform_prestige(&ctx.db, user_id, true).await?;
        let updated = ctx.db.get_player(user_id).await?;
        let hist: Vec<crate::models::PrestigeHistory> = sqlx::query_as(
            "SELECT * FROM prestige_history WHERE user_id = ? ORDER BY prestige_level DESC",
        )
        .bind(user_id)
        .fetch_all(&ctx.db.pool)
        .await?;
        let lb = PrestigeService::leaderboard(&ctx.db).await?;
        let msg = match lang {
            Lang::En => format!(
                "🔱 **PRESTIGE SUCCESS!** Ascended to **Prestige {}** • Title: `{}` • +{}🪙!",
                hist_new.prestige_level,
                hist_new.title_unlocked,
                format_coins(hist_new.bonus_coins)
            ),
            Lang::Id => format!(
                "🔱 **PRESTIGE BERHASIL!** Naik ke **Prestige {}** • Title: `{}` • +{}🪙!",
                hist_new.prestige_level,
                hist_new.title_unlocked,
                format_coins(hist_new.bonus_coins)
            ),
        };
        ctx.respond(
            interaction,
            &v2_update(ecosystem_views::render_prestige_v2(
                &updated,
                &hist,
                &lb,
                Some(&msg),
                lang,
            )),
        )
        .await;
        return Ok(true);
    }

    // Quick Menu Navigation shortcuts for ecosystem
    let comps = match cid {
        "eco:nav:rpg" => match RpgService::get_character(&ctx.db, user_id).await? {
            Some(ch) => {
                let stats = RpgService::computed_stats(&ctx.db, &ch).await?;
                ecosystem_views::render_rpg_profile_v2(&ch, &stats, None, lang)
            }
            None => vec![v2_container(
                COLOR_PURPLE,
                vec![v2_text(tr(
                    lang,
                    "## ⚔️ VEXORA RPG Adventure\nYou don't have an RPG character yet! Run `/rpg create name:<Name> class:<Class>` to begin your adventure.",
                    "## ⚔️ VEXORA RPG Adventure\nKamu belum punya karakter RPG! Jalankan `/rpg create name:<Nama> class:<Class>` untuk memulai petualanganmu.",
                ))],
            )],
        },
        "eco:nav:pets" => {
            let pets = PetService::list_pets(&ctx.db, user_id).await?;
            ecosystem_views::render_pet_profile_v2(pets.first(), &pets, None, lang)
        }
        "eco:nav:cards" => {
            let cards = CardService::list_cards(&ctx.db, user_id).await?;
            let album = CardService::album_stats(&ctx.db, user_id).await?;
            ecosystem_views::render_cards_v2(&cards, &album, None, None, lang)
        }
        "eco:nav:quests" => {
            let qs = QuestService::ensure_user_quests(&ctx.db, user_id).await?;
            ecosystem_views::render_quests_v2(&qs, "all", None, lang)
        }
        "eco:nav:bp" => {
            let bp = BattlePassService::get_or_create(&ctx.db, user_id).await?;
            ecosystem_views::render_battlepass_v2(&bp, None, lang)
        }
        "eco:nav:market" => {
            let listings = MarketplaceService::browse(&ctx.db, None, None).await?;
            let hist = MarketplaceService::market_history(&ctx.db, None).await?;
            ecosystem_views::render_marketplace_v2(&listings, &hist, player, None, lang)
        }
        "eco:nav:guild" => {
            let g_info = GuildService::get_user_guild(&ctx.db, user_id).await?;
            let (mems, wars) = if let Some((g, _)) = &g_info {
                (
                    GuildService::list_members(&ctx.db, g.id).await?,
                    GuildService::list_wars(&ctx.db, Some(g.id)).await?,
                )
            } else {
                (vec![], vec![])
            };
            ecosystem_views::render_guild_v2(g_info.as_ref(), &mems, &wars, None, lang)
        }
        "eco:nav:event" => {
            let ev = EventService::get_active_event(&ctx.db).await?;
            let (part, lb) = if let Some(e) = &ev {
                (
                    Some(EventService::get_or_join_participant(&ctx.db, e.id, user_id).await?),
                    EventService::leaderboard(&ctx.db, e.id).await?,
                )
            } else {
                (None, vec![])
            };
            ecosystem_views::render_event_v2(ev.as_ref(), part.as_ref(), &lb, None, lang)
        }
        _ => return Ok(false),
    };
    ctx.respond(interaction, &v2_update(comps)).await;
    Ok(true)
}

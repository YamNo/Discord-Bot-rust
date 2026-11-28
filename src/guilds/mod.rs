use crate::database::Database;
use crate::economy::EconomyService;
use crate::models::{Guild, GuildMember, GuildWar, VexoraError, VexoraResult};
use crate::utils::now_unix;
use rand::RngExt;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GuildRole {
    Member = 1,
    Officer = 2,
    CoLeader = 3,
    Master = 4,
}

impl GuildRole {
    pub fn from_str(s: &str) -> Self {
        match s {
            "master" => Self::Master,
            "co_leader" => Self::CoLeader,
            "officer" => Self::Officer,
            _ => Self::Member,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::CoLeader => "co_leader",
            Self::Officer => "officer",
            Self::Member => "member",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Master => "👑 Guild Master",
            Self::CoLeader => "⚜️ Co-Leader",
            Self::Officer => "🛡️ Officer",
            Self::Member => "👤 Member",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct GuildMemberProfile {
    pub user_id: String,
    pub display_name: String,
    pub role: String,
    pub contribution: i64,
}

pub struct GuildService;

impl GuildService {
    pub const CREATE_COST: i64 = 500;

    pub async fn get_user_guild(db: &Database, user_id: &str) -> VexoraResult<Option<(Guild, GuildMember)>> {
        let mem = sqlx::query_as::<_, GuildMember>("SELECT * FROM guild_members WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&db.pool)
            .await?;
        let Some(m) = mem else {
            return Ok(None);
        };
        let guild = sqlx::query_as::<_, Guild>("SELECT * FROM guilds WHERE id = ?")
            .bind(m.guild_id)
            .fetch_one(&db.pool)
            .await?;
        Ok(Some((guild, m)))
    }

    pub async fn require_user_guild(db: &Database, user_id: &str) -> VexoraResult<(Guild, GuildMember)> {
        Self::get_user_guild(db, user_id)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Kamu belum bergabung dalam Guild mana pun!".into()))
    }

    pub async fn create_guild(
        db: &Database,
        user_id: &str,
        name: &str,
        tag: &str,
    ) -> VexoraResult<Guild> {
        let name = name.trim();
        let tag = tag.trim().to_ascii_uppercase();
        if name.len() < 3 || name.len() > 24 {
            return Err(VexoraError::Validation("Nama Guild harus 3–24 karakter.".into()));
        }
        if tag.len() < 2 || tag.len() > 5 || !tag.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(VexoraError::Validation("Tag Guild harus 2–5 huruf/angka.".into()));
        }
        if Self::get_user_guild(db, user_id).await?.is_some() {
            return Err(VexoraError::Validation("Kamu sudah tergabung dalam sebuah Guild!".into()));
        }

        EconomyService::escrow_bet(db, user_id, Self::CREATE_COST, "guild_create").await?;
        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "INSERT INTO guilds (name, tag, owner_id, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(name)
        .bind(&tag)
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| VexoraError::Validation(format!("Nama atau Tag Guild sudah digunakan ({e}).")))?;

        let gid = res.last_insert_rowid();
        sqlx::query(
            "INSERT INTO guild_members (guild_id, user_id, role, joined_at) VALUES (?, ?, 'master', ?)",
        )
        .bind(gid)
        .bind(user_id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let guild = sqlx::query_as::<_, Guild>("SELECT * FROM guilds WHERE id = ?")
            .bind(gid)
            .fetch_one(&db.pool)
            .await?;
        Ok(guild)
    }

    pub async fn join_guild(db: &Database, user_id: &str, name_or_tag: &str) -> VexoraResult<Guild> {
        if Self::get_user_guild(db, user_id).await?.is_some() {
            return Err(VexoraError::Validation("Keluar dari Guild saat ini sebelum bergabung Guild lain.".into()));
        }
        let key = name_or_tag.trim();
        let guild = sqlx::query_as::<_, Guild>(
            "SELECT * FROM guilds WHERE LOWER(name) = LOWER(?) OR UPPER(tag) = UPPER(?)",
        )
        .bind(key)
        .bind(key)
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::NotFound(format!("Guild `{key}` tidak ditemukan.")))?;

        let (cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM guild_members WHERE guild_id = ?")
            .bind(guild.id)
            .fetch_one(&db.pool)
            .await?;
        if cnt >= guild.max_members {
            return Err(VexoraError::Validation("Guild sudah penuh!".into()));
        }

        sqlx::query(
            "INSERT INTO guild_members (guild_id, user_id, role, joined_at) VALUES (?, ?, 'member', ?)",
        )
        .bind(guild.id)
        .bind(user_id)
        .bind(now_unix())
        .execute(&db.pool)
        .await?;
        Ok(guild)
    }

    pub async fn leave_guild(db: &Database, user_id: &str) -> VexoraResult<String> {
        let (guild, mem) = Self::require_user_guild(db, user_id).await?;
        let mut tx = db.pool.begin().await?;
        if GuildRole::from_str(&mem.role) == GuildRole::Master {
            let other: Option<GuildMember> = sqlx::query_as(
                "SELECT * FROM guild_members WHERE guild_id = ? AND user_id != ? ORDER BY joined_at ASC LIMIT 1",
            )
            .bind(guild.id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;

            sqlx::query("DELETE FROM guild_members WHERE guild_id = ? AND user_id = ?")
                .bind(guild.id)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;

            if let Some(next_owner) = other {
                sqlx::query("UPDATE guild_members SET role = 'master' WHERE guild_id = ? AND user_id = ?")
                    .bind(guild.id)
                    .bind(&next_owner.user_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE guilds SET owner_id = ? WHERE id = ?")
                    .bind(&next_owner.user_id)
                    .bind(guild.id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                return Ok(format!("Kamu keluar dari **{}**. Kepemimpinan diteruskan ke <@{}>.", guild.name, next_owner.user_id));
            } else {
                sqlx::query("DELETE FROM guilds WHERE id = ?")
                    .bind(guild.id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                return Ok(format!("Guild **{}** dibubarkan karena tidak ada anggota tersisa.", guild.name));
            }
        }

        sqlx::query("DELETE FROM guild_members WHERE guild_id = ? AND user_id = ?")
            .bind(guild.id)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(format!("Kamu telah keluar dari Guild **{}**.", guild.name))
    }

    pub async fn kick_member(
        db: &Database,
        actor_id: &str,
        target_id: &str,
    ) -> VexoraResult<()> {
        if actor_id == target_id {
            return Err(VexoraError::Validation("Gunakan Leave untuk keluar sendiri.".into()));
        }
        let (guild, actor_mem) = Self::require_user_guild(db, actor_id).await?;
        let actor_role = GuildRole::from_str(&actor_mem.role);
        if actor_role < GuildRole::Officer {
            return Err(VexoraError::UnauthorizedAction);
        }
        let target_mem = sqlx::query_as::<_, GuildMember>(
            "SELECT * FROM guild_members WHERE guild_id = ? AND user_id = ?",
        )
        .bind(guild.id)
        .bind(target_id)
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Target bukan anggota Guild ini.".into()))?;

        if GuildRole::from_str(&target_mem.role) >= actor_role {
            return Err(VexoraError::Validation(
                "Tidak dapat mengeluarkan anggota dengan role setara atau lebih tinggi!".into(),
            ));
        }

        sqlx::query("DELETE FROM guild_members WHERE guild_id = ? AND user_id = ?")
            .bind(guild.id)
            .bind(target_id)
            .execute(&db.pool)
            .await?;
        Ok(())
    }

    pub async fn set_member_role(
        db: &Database,
        actor_id: &str,
        target_id: &str,
        new_role: GuildRole,
    ) -> VexoraResult<()> {
        let (guild, actor_mem) = Self::require_user_guild(db, actor_id).await?;
        let actor_role = GuildRole::from_str(&actor_mem.role);
        if actor_role < GuildRole::CoLeader || new_role >= actor_role {
            return Err(VexoraError::UnauthorizedAction);
        }
        let res = sqlx::query(
            "UPDATE guild_members SET role = ? WHERE guild_id = ? AND user_id = ? AND role != 'master'",
        )
        .bind(new_role.as_str())
        .bind(guild.id)
        .bind(target_id)
        .execute(&db.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::NotFound("Anggota target tidak ditemukan.".into()));
        }
        Ok(())
    }

    pub async fn set_announcement(
        db: &Database,
        actor_id: &str,
        text: &str,
    ) -> VexoraResult<Guild> {
        let (guild, mem) = Self::require_user_guild(db, actor_id).await?;
        if GuildRole::from_str(&mem.role) < GuildRole::Officer {
            return Err(VexoraError::UnauthorizedAction);
        }
        sqlx::query("UPDATE guilds SET announcement = ? WHERE id = ?")
            .bind(text.trim())
            .bind(guild.id)
            .execute(&db.pool)
            .await?;
        let updated = sqlx::query_as::<_, Guild>("SELECT * FROM guilds WHERE id = ?")
            .bind(guild.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn deposit_treasury(
        db: &Database,
        user_id: &str,
        amount: i64,
    ) -> VexoraResult<Guild> {
        if amount <= 0 {
            return Err(VexoraError::Validation("Jumlah kontribusi harus positif.".into()));
        }
        let (guild, _) = Self::require_user_guild(db, user_id).await?;
        EconomyService::escrow_bet(db, user_id, amount, "guild_treasury").await?;

        let mut tx = db.pool.begin().await?;
        sqlx::query("UPDATE guilds SET treasury = treasury + ?, exp = exp + ? WHERE id = ?")
            .bind(amount)
            .bind((amount / 10).max(1))
            .bind(guild.id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "UPDATE guild_members SET contribution = contribution + ? WHERE guild_id = ? AND user_id = ?",
        )
        .bind(amount)
        .bind(guild.id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO guild_transactions (guild_id, user_id, tx_type, amount, note, created_at) VALUES (?, ?, 'deposit', ?, 'Member Treasury Contribution', ?)",
        )
        .bind(guild.id)
        .bind(user_id)
        .bind(amount)
        .bind(now_unix())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, Guild>("SELECT * FROM guilds WHERE id = ?")
            .bind(guild.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn upgrade_guild(db: &Database, actor_id: &str) -> VexoraResult<(Guild, i64)> {
        let (guild, mem) = Self::require_user_guild(db, actor_id).await?;
        if GuildRole::from_str(&mem.role) < GuildRole::CoLeader {
            return Err(VexoraError::UnauthorizedAction);
        }
        let cost = guild.level * 1_000;
        let mut tx = db.pool.begin().await?;
        let res = sqlx::query(
            "UPDATE guilds SET treasury = treasury - ?, level = level + 1, max_members = max_members + 5 WHERE id = ? AND treasury >= ?",
        )
        .bind(cost)
        .bind(guild.id)
        .bind(cost)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() == 0 {
            return Err(VexoraError::Validation(format!(
                "Kas Treasury Guild tidak cukup! Butuh **{} Coins** di Treasury.",
                cost
            )));
        }
        sqlx::query(
            "INSERT INTO guild_transactions (guild_id, user_id, tx_type, amount, note, created_at) VALUES (?, ?, 'upgrade', ?, 'Guild Level Upgrade', ?)",
        )
        .bind(guild.id)
        .bind(actor_id)
        .bind(-cost)
        .bind(now_unix())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, Guild>("SELECT * FROM guilds WHERE id = ?")
            .bind(guild.id)
            .fetch_one(&db.pool)
            .await?;
        Ok((updated, cost))
    }

    pub async fn list_members(db: &Database, guild_id: i64) -> VexoraResult<Vec<GuildMemberProfile>> {
        let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
            "SELECT gm.user_id, p.display_name, gm.role, gm.contribution FROM guild_members gm JOIN players p ON p.user_id = gm.user_id WHERE gm.guild_id = ? ORDER BY gm.contribution DESC",
        )
        .bind(guild_id)
        .fetch_all(&db.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(user_id, display_name, role, contribution)| GuildMemberProfile {
                user_id,
                display_name,
                role,
                contribution,
            })
            .collect())
    }

    pub async fn leaderboard(db: &Database) -> VexoraResult<Vec<Guild>> {
        let rows = sqlx::query_as::<_, Guild>(
            "SELECT * FROM guilds ORDER BY war_score DESC, level DESC, treasury DESC LIMIT 15",
        )
        .fetch_all(&db.pool)
        .await?;
        Ok(rows)
    }

    // ========================================================================
    // GUILD WAR SYSTEM
    // ========================================================================

    pub async fn challenge_guild_war(
        db: &Database,
        actor_id: &str,
        target_name_or_tag: &str,
        wager: i64,
    ) -> VexoraResult<GuildWar> {
        let (my_guild, mem) = Self::require_user_guild(db, actor_id).await?;
        if GuildRole::from_str(&mem.role) < GuildRole::CoLeader {
            return Err(VexoraError::UnauthorizedAction);
        }
        let target = sqlx::query_as::<_, Guild>(
            "SELECT * FROM guilds WHERE LOWER(name) = LOWER(?) OR UPPER(tag) = UPPER(?)",
        )
        .bind(target_name_or_tag.trim())
        .bind(target_name_or_tag.trim())
        .fetch_optional(&db.pool)
        .await?
        .ok_or_else(|| VexoraError::NotFound("Guild lawan tidak ditemukan.".into()))?;

        if target.id == my_guild.id {
            return Err(VexoraError::Validation("Tidak bisa menantang Guild sendiri!".into()));
        }
        let wager = wager.max(0);
        if wager > my_guild.treasury {
            return Err(VexoraError::Validation("Kas Treasury Guild tidak cukup untuk taruhan war.".into()));
        }

        let now = now_unix();
        let res = sqlx::query(
            "INSERT INTO guild_wars (challenger_guild_id, defender_guild_id, status, wager, created_at) VALUES (?, ?, 'pending', ?, ?)",
        )
        .bind(my_guild.id)
        .bind(target.id)
        .bind(wager)
        .bind(now)
        .execute(&db.pool)
        .await?;

        let war = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(res.last_insert_rowid())
            .fetch_one(&db.pool)
            .await?;
        Ok(war)
    }

    pub async fn accept_guild_war(db: &Database, actor_id: &str, war_id: i64) -> VexoraResult<GuildWar> {
        let (my_guild, mem) = Self::require_user_guild(db, actor_id).await?;
        if GuildRole::from_str(&mem.role) < GuildRole::CoLeader {
            return Err(VexoraError::UnauthorizedAction);
        }

        let now = now_unix();
        let mut tx = db.pool.begin().await?;
        let war = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(war_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Guild War tidak ditemukan.".into()))?;

        if war.defender_guild_id != my_guild.id {
            return Err(VexoraError::UnauthorizedAction);
        }
        if war.status != "pending" {
            return Err(VexoraError::Validation("Guild War sudah diproses.".into()));
        }
        if war.wager > 0 {
            let r1 = sqlx::query("UPDATE guilds SET treasury = treasury - ? WHERE id = ? AND treasury >= ?")
                .bind(war.wager)
                .bind(war.challenger_guild_id)
                .bind(war.wager)
                .execute(&mut *tx)
                .await?;
            let r2 = sqlx::query("UPDATE guilds SET treasury = treasury - ? WHERE id = ? AND treasury >= ?")
                .bind(war.wager)
                .bind(war.defender_guild_id)
                .bind(war.wager)
                .execute(&mut *tx)
                .await?;
            if r1.rows_affected() == 0 || r2.rows_affected() == 0 {
                return Err(VexoraError::Validation("Treasury salah satu Guild tidak mencukupi taruhan war.".into()));
            }
        }

        sqlx::query(
            "UPDATE guild_wars SET status = 'active', started_at = ?, ends_at = ? WHERE id = ?",
        )
        .bind(now)
        .bind(now + 86_400)
        .bind(war.id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        let updated = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(war.id)
            .fetch_one(&db.pool)
            .await?;
        Ok(updated)
    }

    pub async fn strike_guild_war(
        db: &Database,
        user_id: &str,
        war_id: i64,
    ) -> VexoraResult<(GuildWar, i64)> {
        let rem = db.remaining_cooldown(user_id, "guild_war_strike").await?;
        if rem > 0 {
            return Err(VexoraError::CooldownActive { remaining_secs: rem });
        }
        let (my_guild, _) = Self::require_user_guild(db, user_id).await?;
        let pts = {
            let mut rng = rand::rng();
            rng.random_range(40..=110)
        };

        let mut tx = db.pool.begin().await?;
        let war = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(war_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| VexoraError::NotFound("Guild War tidak ditemukan.".into()))?;

        if war.status != "active" {
            return Err(VexoraError::Validation("Guild War belum/tidak aktif.".into()));
        }
        let is_challenger = if war.challenger_guild_id == my_guild.id {
            true
        } else if war.defender_guild_id == my_guild.id {
            false
        } else {
            return Err(VexoraError::UnauthorizedAction);
        };

        if is_challenger {
            sqlx::query("UPDATE guild_wars SET challenger_score = challenger_score + ? WHERE id = ?")
                .bind(pts)
                .bind(war.id)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query("UPDATE guild_wars SET defender_score = defender_score + ? WHERE id = ?")
                .bind(pts)
                .bind(war.id)
                .execute(&mut *tx)
                .await?;
        }

        let updated = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(war.id)
            .fetch_one(&mut *tx)
            .await?;

        // Finish war if either side reaches 500 points
        if updated.challenger_score >= 500 || updated.defender_score >= 500 {
            let winner_id = if updated.challenger_score >= updated.defender_score {
                updated.challenger_guild_id
            } else {
                updated.defender_guild_id
            };
            let loser_id = if winner_id == updated.challenger_guild_id {
                updated.defender_guild_id
            } else {
                updated.challenger_guild_id
            };
            let pot = (updated.wager * 2) + 800;
            sqlx::query("UPDATE guild_wars SET status = 'finished', winner_guild_id = ? WHERE id = ?")
                .bind(winner_id)
                .bind(updated.id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE guilds SET war_wins = war_wins + 1, war_score = war_score + 50, treasury = treasury + ?, exp = exp + 200 WHERE id = ?")
                .bind(pot)
                .bind(winner_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE guilds SET war_losses = war_losses + 1, war_score = MAX(100, war_score - 25) WHERE id = ?")
                .bind(loser_id)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        db.set_cooldown(user_id, "guild_war_strike", 90).await?;

        let final_war = sqlx::query_as::<_, GuildWar>("SELECT * FROM guild_wars WHERE id = ?")
            .bind(war.id)
            .fetch_one(&db.pool)
            .await?;
        Ok((final_war, pts))
    }

    pub async fn list_wars(db: &Database, guild_id: Option<i64>) -> VexoraResult<Vec<GuildWar>> {
        let rows = if let Some(gid) = guild_id {
            sqlx::query_as::<_, GuildWar>(
                "SELECT * FROM guild_wars WHERE challenger_guild_id = ? OR defender_guild_id = ? ORDER BY created_at DESC LIMIT 10",
            )
            .bind(gid)
            .bind(gid)
            .fetch_all(&db.pool)
            .await?
        } else {
            sqlx::query_as::<_, GuildWar>(
                "SELECT * FROM guild_wars ORDER BY created_at DESC LIMIT 15",
            )
            .fetch_all(&db.pool)
            .await?
        };
        Ok(rows)
    }
}

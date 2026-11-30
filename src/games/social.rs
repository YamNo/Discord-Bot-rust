use crate::database::Database;
use crate::models::{GameId, VexoraError, VexoraResult};
use crate::utils::now_unix;
use crate::utils::theme::{
    COLOR_DANGER, COLOR_PURPLE, COLOR_SUCCESS, v2_action_row, v2_btn, v2_container, v2_divider,
    v2_raw_btn, v2_section_btn, v2_select_option, v2_select_text, v2_text,
};
use rand::RngExt;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::session::{
    GameSession, GameState, PlayerInfo, multi_summary_text, rematch_and_menu_buttons,
    settle_multiplayer, spectator_footer_text,
};

// ============================================================================
// 12 & 13. WEREWOLF & MAFIA (Multi-Phase Social Deduction + AI Bot Fill)
// ============================================================================

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SocialKind {
    Werewolf,
    Mafia,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SocialRole {
    Evil,      // Werewolf or Mafia
    Seer,      // Seer or Detective
    Doctor,    // Doctor or Medic
    Villager,  // Villager or Citizen
}

impl SocialRole {
    pub fn label(self, kind: SocialKind) -> &'static str {
        match (kind, self) {
            (SocialKind::Werewolf, Self::Evil) => "🐺 Werewolf",
            (SocialKind::Werewolf, Self::Seer) => "🔮 Seer",
            (SocialKind::Werewolf, Self::Doctor) => "💊 Doctor",
            (SocialKind::Werewolf, Self::Villager) => "🌾 Villager",
            (SocialKind::Mafia, Self::Evil) => "🔫 Mafia",
            (SocialKind::Mafia, Self::Seer) => "🕵️ Detective",
            (SocialKind::Mafia, Self::Doctor) => "🩺 Medic",
            (SocialKind::Mafia, Self::Villager) => "🏙️ Citizen",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SocialPhase {
    Night,
    DayVote,
    Ended,
}

#[derive(Debug)]
pub struct SocialDeductionState {
    pub kind: SocialKind,
    pub phase: SocialPhase,
    pub day_num: usize,
    pub roles: HashMap<String, SocialRole>,
    pub alive: HashSet<String>,
    pub night_kill_target: Option<String>,
    pub night_save_target: Option<String>,
    pub night_acted: HashSet<String>,
    pub day_votes: HashMap<String, String>,
    pub logs: Vec<String>,
    pub evil_won: Option<bool>,
}

pub type WerewolfState = SocialDeductionState;
pub type MafiaState = SocialDeductionState;

impl SocialDeductionState {
    pub fn new(kind: SocialKind, players: &mut Vec<PlayerInfo>) -> Self {
        let mut rng = rand::rng();
        let bot_names = ["AetherBot", "NovaBot", "CipherBot", "OrionBot", "VortexBot"];
        let mut b_idx = 0;
        while players.len() < 5 {
            let bname = bot_names.get(b_idx).copied().unwrap_or("SentinelBot");
            players.push(PlayerInfo {
                user_id: format!("BOT_{}", b_idx + 1),
                name: format!("{bname} [AI]"),
            });
            b_idx += 1;
        }

        let n = players.len();
        let evil_count = if n >= 8 { 2 } else { 1 };
        let mut role_pool = vec![SocialRole::Seer, SocialRole::Doctor];
        for _ in 0..evil_count {
            role_pool.push(SocialRole::Evil);
        }
        while role_pool.len() < n {
            role_pool.push(SocialRole::Villager);
        }
        role_pool.shuffle(&mut rng);

        let mut roles = HashMap::new();
        let mut alive = HashSet::new();
        for (p, r) in players.iter().zip(role_pool.into_iter()) {
            roles.insert(p.user_id.clone(), r);
            alive.insert(p.user_id.clone());
        }

        let intro = match kind {
            SocialKind::Werewolf => "🌙 **Malam ke-1 tiba di desa!** Klik **🎭 Peran & Aksi Malam** untuk menjalankan kemampuan rahasiamu.",
            SocialKind::Mafia => "🌃 **Malam ke-1 di kota Vexora!** Klik **🎭 Peran & Aksi Malam** untuk bertindak secara rahasia.",
        };

        Self {
            kind,
            phase: SocialPhase::Night,
            day_num: 1,
            roles,
            alive,
            night_kill_target: None,
            night_save_target: None,
            night_acted: HashSet::new(),
            day_votes: HashMap::new(),
            logs: vec![intro.to_string()],
            evil_won: None,
        }
    }

    fn check_win(&self) -> Option<bool> {
        let evil_alive = self
            .alive
            .iter()
            .filter(|id| self.roles.get(*id) == Some(&SocialRole::Evil))
            .count();
        let good_alive = self.alive.len().saturating_sub(evil_alive);
        if evil_alive == 0 {
            Some(false) // Good team wins
        } else if evil_alive >= good_alive {
            Some(true) // Evil team wins
        } else {
            None
        }
    }
}

pub fn create_social_game(
    kind: SocialKind,
    id: String,
    mut players: Vec<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let owner_id = players[0].user_id.clone();
    let st = SocialDeductionState::new(kind, &mut players);
    let game = match kind {
        SocialKind::Werewolf => GameId::Werewolf,
        SocialKind::Mafia => GameId::Mafia,
    };
    GameSession {
        id,
        game,
        owner_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: match kind {
            SocialKind::Werewolf => GameState::Werewolf(st),
            SocialKind::Mafia => GameState::Mafia(st),
        },
    }
}

fn social_state_mut(session: &mut GameSession) -> VexoraResult<&mut SocialDeductionState> {
    match &mut session.state {
        GameState::Werewolf(s) | GameState::Mafia(s) => Ok(s),
        _ => Err(VexoraError::SessionEnded),
    }
}

pub fn social_state_ref(session: &GameSession) -> Option<&SocialDeductionState> {
    match &session.state {
        GameState::Werewolf(s) | GameState::Mafia(s) => Some(s),
        _ => None,
    }
}

/// Returns ephemeral secret role + night action UI payload description and target options.
pub fn build_role_secret_info(
    session: &GameSession,
    user_id: &str,
) -> VexoraResult<(String, Vec<(String, String)>, bool)> {
    let st = social_state_ref(session).ok_or(VexoraError::SessionEnded)?;
    let role = st
        .roles
        .get(user_id)
        .copied()
        .ok_or(VexoraError::UnauthorizedAction)?;
    let is_alive = st.alive.contains(user_id);
    let role_name = role.label(st.kind);

    let mut desc = format!("### 🎭 Peran Rahasiamu: **{role_name}**\n");
    if !is_alive {
        desc.push_str("💀 Kamu sudah tereliminasi dan hanya bisa menonton.");
        return Ok((desc, vec![], false));
    }

    let can_act_night = st.phase == SocialPhase::Night
        && matches!(role, SocialRole::Evil | SocialRole::Seer | SocialRole::Doctor)
        && !st.night_acted.contains(user_id);

    let mut targets = Vec::new();
    if can_act_night {
        let prompt = match role {
            SocialRole::Evil => "Pilih pemain yang ingin kamu **eliminasi** malam ini:",
            SocialRole::Seer => "Pilih pemain untuk **diselidiki** perannya:",
            SocialRole::Doctor => "Pilih pemain untuk **dilindungi** malam ini:",
            SocialRole::Villager => "",
        };
        desc.push_str(prompt);
        for p in &session.players {
            if st.alive.contains(&p.user_id) && (role == SocialRole::Doctor || p.user_id != user_id)
            {
                targets.push((p.name.clone(), p.user_id.clone()));
            }
        }
    } else if st.phase == SocialPhase::Night {
        desc.push_str("⏳ Tunggu malam berakhir atau tekan **Lanjut ke Siang** di papan utama.");
    } else {
        desc.push_str("☀️ Sekarang Fase Siang — gunakan dropdown vote di papan utama!");
    }

    Ok((desc, targets, can_act_night))
}

pub async fn handle_social_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<Option<String>> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    if !session.is_participant(user_id) {
        return Err(VexoraError::UnauthorizedAction);
    }

    // Secret night action: "night:<target_id>"
    if let Some(target_id) = action.strip_prefix("night:") {
        let st = social_state_mut(session)?;
        if st.phase != SocialPhase::Night {
            return Err(VexoraError::Validation("Sekarang bukan Fase Malam.".into()));
        }
        if !st.alive.contains(user_id) || !st.alive.contains(target_id) {
            return Err(VexoraError::Validation("Pemain tidak valid atau sudah gugur.".into()));
        }
        let role = st.roles.get(user_id).copied().unwrap_or(SocialRole::Villager);
        if st.night_acted.contains(user_id) {
            return Err(VexoraError::Validation("Kamu sudah menggunakan aksi malam ini.".into()));
        }
        st.night_acted.insert(user_id.to_string());

        let feedback = match role {
            SocialRole::Evil => {
                st.night_kill_target = Some(target_id.to_string());
                "🩸 Target eliminasi malam ini telah dikunci secara rahasia.".to_string()
            }
            SocialRole::Doctor => {
                st.night_save_target = Some(target_id.to_string());
                "🛡️ Perlindungan malam ini telah diaktifkan.".to_string()
            }
            SocialRole::Seer => {
                let t_role = st.roles.get(target_id).copied().unwrap_or(SocialRole::Villager);
                let alignment = if t_role == SocialRole::Evil {
                    "⚠️ **BERBAHAYA (Kubu Jahat!)**"
                } else {
                    "✅ **BERSIH (Kubu Baik)**"
                };
                format!("🔮 Hasil investigasi terhadap <@{target_id}>: {alignment}")
            }
            SocialRole::Villager => "🌾 Kamu beristirahat menunggu fajar.".to_string(),
        };
        return Ok(Some(feedback));
    }

    // Advance night -> day
    if action == "resolve_night" {
        let player_names: HashMap<String, String> = session
            .players
            .iter()
            .map(|p| (p.user_id.clone(), p.name.clone()))
            .collect();

        let (win_opt, evil_won_flag) = {
            let st = social_state_mut(session)?;
            if st.phase != SocialPhase::Night {
                return Err(VexoraError::Validation("Sekarang bukan Fase Malam.".into()));
            }
            let mut rng = rand::rng();
            // Fill AI night decisions if needed
            if st.night_kill_target.is_none() {
                let good_targets: Vec<String> = st
                    .alive
                    .iter()
                    .filter(|id| st.roles.get(*id) != Some(&SocialRole::Evil))
                    .cloned()
                    .collect();
                if !good_targets.is_empty() {
                    let pick = &good_targets[rng.random_range(0..good_targets.len())];
                    st.night_kill_target = Some(pick.clone());
                }
            }
            if st.night_save_target.is_none() {
                let doc_alive = st
                    .alive
                    .iter()
                    .any(|id| id.starts_with("BOT_") && st.roles.get(id) == Some(&SocialRole::Doctor));
                if doc_alive {
                    let all_alive: Vec<String> = st.alive.iter().cloned().collect();
                    if !all_alive.is_empty() {
                        st.night_save_target =
                            Some(all_alive[rng.random_range(0..all_alive.len())].clone());
                    }
                }
            }

            let msg = match (&st.night_kill_target, &st.night_save_target) {
                (Some(k), Some(s)) if k == s => {
                    let name = player_names.get(k).cloned().unwrap_or_default();
                    format!("☀️ **Hari ke-{}**: Seseorang diserang semalam, tapi **diselamatkan** ({name} selamat)!", st.day_num)
                }
                (Some(k), _) => {
                    st.alive.remove(k);
                    let name = player_names.get(k).cloned().unwrap_or_default();
                    let role = st.roles.get(k).map(|r| r.label(st.kind)).unwrap_or("");
                    format!("☀️ **Hari ke-{}**: **{name}** ditemukan gugur semalam! (Peran: {role})", st.day_num)
                }
                _ => format!("☀️ **Hari ke-{}**: Malam berlalu dengan tenang.", st.day_num),
            };
            st.logs.push(msg);
            st.night_kill_target = None;
            st.night_save_target = None;
            st.night_acted.clear();
            st.day_votes.clear();

            if let Some(ew) = st.check_win() {
                st.phase = SocialPhase::Ended;
                st.evil_won = Some(ew);
                (true, Some(ew))
            } else {
                st.phase = SocialPhase::DayVote;
                (false, None)
            }
        };

        if win_opt {
            finish_social_game(db, session, evil_won_flag.unwrap_or(false)).await?;
        }
        return Ok(None);
    }

    // Day Lynch Vote: "vote:<target_id>"
    if let Some(target_id) = action.strip_prefix("vote:") {
        let player_names: HashMap<String, String> = session
            .players
            .iter()
            .map(|p| (p.user_id.clone(), p.name.clone()))
            .collect();

        let (done_game, evil_won_flag) = {
            let st = social_state_mut(session)?;
            if st.phase != SocialPhase::DayVote {
                return Err(VexoraError::Validation("Voting hanya dibuka pada Fase Siang!".into()));
            }
            if !st.alive.contains(user_id) {
                return Err(VexoraError::Validation("Pemain yang gugur tidak dapat memilih.".into()));
            }
            if !st.alive.contains(target_id) {
                return Err(VexoraError::Validation("Target vote sudah tidak aktif.".into()));
            }
            st.day_votes.insert(user_id.to_string(), target_id.to_string());

            let alive_humans = st
                .alive
                .iter()
                .filter(|id| !id.starts_with("BOT_"))
                .count();
            if st.day_votes.len() < alive_humans {
                return Ok(None);
            }

            // AI bots cast votes too
            let mut rng = rand::rng();
            let alive_vec: Vec<String> = st.alive.iter().cloned().collect();
            for bot_id in alive_vec.iter().filter(|id| id.starts_with("BOT_")) {
                let cands: Vec<&String> = alive_vec.iter().filter(|c| *c != bot_id).collect();
                if !cands.is_empty() {
                    let pick = cands[rng.random_range(0..cands.len())];
                    st.day_votes.insert(bot_id.clone(), pick.clone());
                }
            }

            let mut tally: HashMap<String, usize> = HashMap::new();
            for t in st.day_votes.values() {
                *tally.entry(t.clone()).or_default() += 1;
            }
            if let Some((lynched, _)) = tally.into_iter().max_by_key(|(_, c)| *c) {
                st.alive.remove(&lynched);
                let lname = player_names.get(&lynched).cloned().unwrap_or_default();
                let lrole = st.roles.get(&lynched).map(|r| r.label(st.kind)).unwrap_or("");
                st.logs.push(format!(
                    "⚖️ Hasil Voting Siang: **{lname}** dieleminasi! (Peran: {lrole})"
                ));
            }
            st.day_votes.clear();
            st.day_num += 1;

            if let Some(ew) = st.check_win() {
                st.phase = SocialPhase::Ended;
                st.evil_won = Some(ew);
                (true, Some(ew))
            } else {
                st.phase = SocialPhase::Night;
                st.logs.push(format!(
                    "🌙 **Malam ke-{} dimulai!** Klik **🎭 Peran & Aksi Malam**.",
                    st.day_num
                ));
                (false, None)
            }
        };

        if done_game {
            finish_social_game(db, session, evil_won_flag.unwrap_or(false)).await?;
        }
        return Ok(None);
    }

    Ok(None)
}

async fn finish_social_game(
    db: &Database,
    session: &mut GameSession,
    evil_won: bool,
) -> VexoraResult<()> {
    let (winners, scores) = {
        let st = social_state_ref(session).ok_or(VexoraError::SessionEnded)?;
        let mut win_ids = Vec::new();
        let mut sc = HashMap::new();
        for p in &session.players {
            let role = st.roles.get(&p.user_id).copied().unwrap_or(SocialRole::Villager);
            let is_win = (evil_won && role == SocialRole::Evil)
                || (!evil_won && role != SocialRole::Evil);
            if is_win {
                win_ids.push(p.user_id.clone());
                sc.insert(p.user_id.clone(), 1);
            }
        }
        (win_ids, sc)
    };
    settle_multiplayer(db, session, &winners, false, &scores).await?;
    Ok(())
}

pub fn render_social(session: &GameSession) -> Vec<Component> {
    let Some(st) = social_state_ref(session) else {
        return vec![];
    };
    let (icon, title) = match st.kind {
        SocialKind::Werewolf => ("🐺", "Werewolf"),
        SocialKind::Mafia => ("🕵️", "Mafia"),
    };

    let roster: String = session
        .players
        .iter()
        .map(|p| {
            let status = if st.alive.contains(&p.user_id) { "🟢 Hidup" } else { "💀 Gugur" };
            let role_reveal = if session.finished {
                format!(
                    " — {}",
                    st.roles
                        .get(&p.user_id)
                        .map(|r| r.label(st.kind))
                        .unwrap_or("")
                )
            } else {
                String::new()
            };
            format!("• **{}** ({status}){role_reveal}", p.name)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let recent_logs: String = st.logs.iter().rev().take(3).cloned().collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## {icon} {title} — `{}`", session.id),
                format!("{recent_logs}\n\n**Daftar Pemain:**\n{roster}"),
            ],
            v2_raw_btn(
                format!("g:{}:spec", session.id),
                Some("Spectate"),
                Some("👁️"),
                ButtonStyle::Secondary,
                false,
            ),
        ),
        v2_divider(),
    ];

    if session.finished {
        let win_banner = match (st.kind, st.evil_won) {
            (SocialKind::Werewolf, Some(true)) => "🐺 **WEREWOLF MENANG!** Desa berhasil dikuasai.",
            (SocialKind::Werewolf, Some(false)) => "🌾 **WARGA MENANG!** Semua Werewolf telah disingkirkan!",
            (SocialKind::Mafia, Some(true)) => "🔫 **MAFIA MENANG!** Sindikat menguasai kota.",
            _ => "🏙️ **CITIZEN MENANG!** Seluruh Mafia berhasil ditangkap!",
        };
        children.push(v2_text(win_banner));
        children.push(multi_summary_text(session));
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else if st.phase == SocialPhase::Night {
        children.push(v2_action_row(vec![
            v2_btn(
                format!("g:{}:role", session.id),
                "🎭 Peran & Aksi Malam",
                ButtonStyle::Primary,
                false,
            ),
            v2_btn(
                format!("g:{}:resolve_night", session.id),
                "☀️ Lanjut ke Siang",
                ButtonStyle::Success,
                false,
            ),
        ]));
        children.push(v2_text(spectator_footer_text(session)));
    } else {
        let vote_opts: Vec<_> = session
            .players
            .iter()
            .filter(|p| st.alive.contains(&p.user_id))
            .map(|p| v2_select_option(format!("Vote {}", p.name), p.user_id.clone(), None, Some("⚖️"), false))
            .collect();
        children.push(v2_action_row(vec![v2_select_text(
            format!("g:{}:vote", session.id),
            "Pilih pemain untuk dieliminasi (Voting Siang)...",
            vote_opts,
            false,
        )]));
        children.push(v2_text(spectator_footer_text(session)));
    }

    let accent = if session.finished {
        if st.evil_won == Some(true) { COLOR_DANGER } else { COLOR_SUCCESS }
    } else {
        COLOR_PURPLE
    };
    vec![v2_container(accent, children)]
}

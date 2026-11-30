use crate::database::Database;
use crate::models::{GameId, GameOutcome, VexoraError, VexoraResult};
use crate::utils::theme::{
    COLOR_BLUE, COLOR_DANGER, COLOR_PURPLE, COLOR_SUCCESS, format_reward_block_lang, v2_action_row,
    v2_btn, v2_container, v2_divider, v2_raw_btn, v2_section_btn, v2_select_option,
    v2_select_text, v2_text,
};
use crate::utils::validation::validate_wordle_guess;
use rand::RngExt;
use rand::seq::SliceRandom;
use std::collections::{BTreeSet, HashMap, HashSet};
use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::session::{
    GameSession, GameState, PlayerInfo, multi_summary_text, rematch_and_menu_buttons,
    settle_multiplayer, settle_solo, spectator_footer_text,
};

// ============================================================================
// 3. WORDLE (5-Letter Secret Word, Modal Guess, Color Tiles)
// ============================================================================

const WORDLE_BANK: &[&str] = &[
    "VEXOR", "CRATE", "QUEST", "BLADE", "PIXEL", "STORM", "CYBER", "GUILD", "POWER", "MAGIC",
    "ARENA", "CROWN", "FLAME", "FROST", "GHOST", "HEART", "LASER", "LEVEL", "MEDAL", "NOBLE",
    "ORBIT", "PEARL", "PRISM", "PULSE", "RADAR", "RELIC", "RIVAL", "ROGUE", "SCALE", "SCORE",
    "SHARD", "SHELL", "SHINE", "SHIELD", "SKILL", "SLASH", "SPARK", "SPEED", "SPELL", "SPIKE",
    "STAGE", "STEEL", "STONE", "SWORD", "TITAN", "TOKEN", "TORCH", "TRACE", "TRAIL", "TROOP",
    "ULTRA", "VAULT", "VENOM", "VIGOR", "VIPER", "VIRUS", "VISTA", "VORTEX", "WATCH", "WORLD",
    "ZEBRA", "ALPHA", "BRAVO", "DELTA", "GAMMA", "OMEGA", "SIGMA", "AUDIO", "BRAIN", "CHESS",
    "CLASH", "CLOCK", "CLOUD", "COMET", "CRAFT", "DREAM", "DRIFT", "EAGLE", "EARTH", "EMBER",
    "FORCE", "FORGE", "GLORY", "GRACE", "GRAND", "GUARD", "HONOR", "HYPER", "IMAGE", "INDEX",
    "JOKER", "KARMA", "KNIGHT", "LIGHT", "LUCKY", "LUNAR", "MACRO", "MATCH", "METAL", "MINER",
    "MIRTH", "MYTHS", "NIGHT", "OCEAN", "OASIS", "PANIC", "PARTY", "PHASE", "PILOT", "PRIME",
    "PROOF", "PROXY", "QUEEN", "QUICK", "RADIO", "RALLY", "RANGE", "RAPID", "REALM", "RETRO",
    "RIVER", "ROBOT", "ROYAL", "SAINT", "SCOUT", "SENSE", "SHAKE", "SHIFT", "SHORT", "SIGHT",
    "SOLAR", "SOLID", "SONIC", "SOUND", "SPACE", "SPEAR", "STACK", "STAMP", "STAND", "START",
    "STATE", "STEAM", "STORE", "STORY", "SUPER", "SWIFT", "TABLE", "TANGO", "TASTE", "TEMPO",
    "THINK", "THREE", "TIGER", "TIMER", "TODAY", "TOTAL", "TOWER", "TRACK", "TRAIN", "TREND",
    "TRICK", "TRUTH", "TURBO", "UNITY", "UPPER", "URBAN", "VALUE", "VIDEO", "VOICE", "WATER",
    "WHEEL", "WINGS", "WITCH", "YOUTH", "ZENITH",
];

#[derive(Debug)]
pub struct WordleState {
    pub secret: String,
    pub guesses: Vec<String>,
    pub won: bool,
}

impl WordleState {
    pub fn new() -> Self {
        let valid_five: Vec<&str> = WORDLE_BANK.iter().copied().filter(|w| w.len() == 5).collect();
        let mut rng = rand::rng();
        let secret = valid_five[rng.random_range(0..valid_five.len())].to_string();
        Self {
            secret,
            guesses: Vec::new(),
            won: false,
        }
    }

    pub fn score_guess(secret: &str, guess: &str) -> [u8; 5] {
        // 2 = exact (green), 1 = present (yellow), 0 = absent (gray)
        let s: Vec<u8> = secret.bytes().collect();
        let g: Vec<u8> = guess.bytes().collect();
        let mut res = [0u8; 5];
        let mut used = [false; 5];

        for i in 0..5 {
            if g[i] == s[i] {
                res[i] = 2;
                used[i] = true;
            }
        }
        for i in 0..5 {
            if res[i] == 2 {
                continue;
            }
            for j in 0..5 {
                if !used[j] && g[i] == s[j] {
                    res[i] = 1;
                    used[j] = true;
                    break;
                }
            }
        }
        res
    }
}

pub fn create_wordle(id: String, p1: PlayerInfo) -> GameSession {
    GameSession {
        id,
        game: GameId::Wordle,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Wordle(WordleState::new()),
    }
}

pub async fn handle_wordle_guess(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    raw_guess: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    let guess = validate_wordle_guess(raw_guess)?;

    let (won, lost, attempts) = {
        let GameState::Wordle(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        st.guesses.push(guess.clone());
        let won = guess == st.secret;
        st.won = won;
        let lost = !won && st.guesses.len() >= 6;
        (won, lost, st.guesses.len())
    };

    if won {
        let bonus = (7 - attempts as i64) * 35;
        settle_solo(
            db,
            session,
            GameOutcome::Win,
            150 + bonus,
            None,
            (7 - attempts as i64) * 100,
        )
        .await?;
    } else if lost {
        settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
    }
    Ok(())
}

pub async fn handle_wordle_giveup(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
    Ok(())
}

pub fn render_wordle(session: &GameSession) -> Vec<Component> {
    let GameState::Wordle(st) = &session.state else {
        return vec![];
    };
    let mut rows_text = Vec::new();
    let mut tried = BTreeSet::new();

    for g in &st.guesses {
        let marks = WordleState::score_guess(&st.secret, g);
        let tiles: String = marks
            .iter()
            .map(|&m| match m {
                2 => "🟩",
                1 => "🟨",
                _ => "⬛",
            })
            .collect();
        for ch in g.chars() {
            tried.insert(ch);
        }
        rows_text.push(format!("{tiles}  `{g}`"));
    }
    for _ in st.guesses.len()..6 {
        rows_text.push("⬜⬜⬜⬜⬜  `_____`".to_string());
    }

    let tried_str = if tried.is_empty() {
        "-".to_string()
    } else {
        tried.iter().collect::<String>()
    };

    let status = if st.won {
        format!(
            "🎉 **BERHASIL!** Kata rahasia **`{}`** ditebak dalam **{}** percobaan!",
            st.secret,
            st.guesses.len()
        )
    } else if session.finished {
        format!("💀 **Kalah!** Kata rahasia adalah **`{}`**.", st.secret)
    } else {
        format!(
            "Percobaan: **{}/6**  •  Huruf terpakai: `{tried_str}`",
            st.guesses.len()
        )
    };

    let mut children = vec![
        v2_text(format!("## 🟩 Wordle — `{}`", session.id)),
        v2_text(format!("Pemain: **{}**\n{status}", session.player_name(&session.owner_id))),
        v2_divider(),
        v2_text(rows_text.join("\n")),
    ];

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_divider());
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        children.push(v2_action_row(vec![
            v2_btn(
                format!("g:{}:modal", session.id),
                "⌨️ Tebak Kata (5 Huruf)",
                ButtonStyle::Primary,
                false,
            ),
            v2_btn(
                format!("g:{}:quit", session.id),
                "🏳️ Menyerah",
                ButtonStyle::Danger,
                false,
            ),
        ]));
    }

    let accent = if st.won {
        COLOR_SUCCESS
    } else if session.finished {
        COLOR_DANGER
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 4. HANGMAN (Select Menu Letters + Full Word Modal)
// ============================================================================

const HANGMAN_WORDS: &[(&str, &str)] = &[
    ("VALORANT", "Gaming"),
    ("MINECRAFT", "Gaming"),
    ("CYBERPUNK", "Gaming"),
    ("ELDENRING", "Gaming"),
    ("DISCORD", "Tech"),
    ("RUSTLANG", "Tech"),
    ("DATABASE", "Tech"),
    ("ALGORITHM", "Tech"),
    ("QUANTUM", "Science"),
    ("SUPERNOVA", "Space"),
    ("NEBULA", "Space"),
    ("GALAXY", "Space"),
    ("PHOENIX", "Mythic"),
    ("LEVIATHAN", "Mythic"),
    ("TOURNAMENT", "Esports"),
    ("CHAMPION", "Esports"),
];

#[derive(Debug)]
pub struct HangmanState {
    pub word: String,
    pub category: String,
    pub guessed: BTreeSet<char>,
    pub wrong: usize,
    pub max_wrong: usize,
    pub won: bool,
}

impl HangmanState {
    pub fn new() -> Self {
        let mut rng = rand::rng();
        let (w, cat) = HANGMAN_WORDS[rng.random_range(0..HANGMAN_WORDS.len())];
        Self {
            word: w.to_string(),
            category: cat.to_string(),
            guessed: BTreeSet::new(),
            wrong: 0,
            max_wrong: 6,
            won: false,
        }
    }

    pub fn masked(&self) -> String {
        self.word
            .chars()
            .map(|c| {
                if self.guessed.contains(&c) {
                    format!("{c} ")
                } else {
                    "_ ".to_string()
                }
            })
            .collect()
    }

    pub fn is_solved(&self) -> bool {
        self.word.chars().all(|c| self.guessed.contains(&c))
    }
}

pub fn create_hangman(id: String, p1: PlayerInfo) -> GameSession {
    GameSession {
        id,
        game: GameId::Hangman,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Hangman(HangmanState::new()),
    }
}

pub async fn handle_hangman_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    letter_or_word: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    if letter_or_word == "quit" {
        settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
        return Ok(());
    }

    let cleaned = letter_or_word.trim().to_ascii_uppercase();
    let (won, lost, wrong_cnt) = {
        let GameState::Hangman(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if cleaned.len() == 1 {
            let ch = cleaned.chars().next().unwrap_or('A');
            if !ch.is_ascii_alphabetic() {
                return Err(VexoraError::Validation("Pilih huruf A-Z.".into()));
            }
            if st.guessed.insert(ch) && !st.word.contains(ch) {
                st.wrong += 1;
            }
        } else if cleaned == st.word {
            for ch in st.word.chars() {
                st.guessed.insert(ch);
            }
        } else {
            st.wrong += 1;
        }
        let won = st.is_solved();
        st.won = won;
        let lost = !won && st.wrong >= st.max_wrong;
        (won, lost, st.wrong)
    };

    if won {
        let bonus = (6usize.saturating_sub(wrong_cnt) as i64) * 20;
        settle_solo(
            db,
            session,
            GameOutcome::Win,
            120 + bonus,
            None,
            (60 - wrong_cnt as i64 * 10).max(10),
        )
        .await?;
    } else if lost {
        settle_solo(db, session, GameOutcome::Loss, 0, None, 0).await?;
    }
    Ok(())
}

pub fn render_hangman(session: &GameSession) -> Vec<Component> {
    let GameState::Hangman(st) = &session.state else {
        return vec![];
    };
    const STAGES: [&str; 7] = [
        "```\n  +---+\n      |\n      |\n      |\n     ===\n```",
        "```\n  +---+\n  O   |\n      |\n      |\n     ===\n```",
        "```\n  +---+\n  O   |\n  |   |\n      |\n     ===\n```",
        "```\n  +---+\n  O   |\n /|   |\n      |\n     ===\n```",
        "```\n  +---+\n  O   |\n /|\\  |\n      |\n     ===\n```",
        "```\n  +---+\n  O   |\n /|\\  |\n /    |\n     ===\n```",
        "```\n  +---+\n  O   |\n /|\\  |\n / \\  |\n     ===\n```",
    ];
    let stage = STAGES[st.wrong.min(6)];
    let guessed_str = if st.guessed.is_empty() {
        "-".to_string()
    } else {
        st.guessed.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
    };

    let status = if st.won {
        format!("🎉 **SELAMAT!** Kata **`{}`** berhasil diselamatkan!", st.word)
    } else if session.finished {
        format!("💀 **GAME OVER!** Kata sebenarnya adalah **`{}`**.", st.word)
    } else {
        format!(
            "Kategori: **{}** • Nyawa tersisa: **{}**",
            st.category,
            st.max_wrong.saturating_sub(st.wrong)
        )
    };

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🪢 Hangman — `{}`", session.id),
                format!("Pemain: **{}**\n{status}", session.player_name(&session.owner_id)),
            ],
            v2_raw_btn(
                format!("g:{}:modal", session.id),
                Some("Tebak Kata"),
                Some("⌨️"),
                ButtonStyle::Primary,
                session.finished,
            ),
        ),
        v2_divider(),
        v2_text(format!(
            "{stage}\n**Kata:** `{}`\n**Huruf Ditebak:** {guessed_str}",
            st.masked()
        )),
    ];

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        let opts_am: Vec<_> = ('A'..='M')
            .filter(|c| !st.guessed.contains(c))
            .map(|c| v2_select_option(format!("Huruf {c}"), c.to_string(), None, Some("🔤"), false))
            .collect();
        let opts_nz: Vec<_> = ('N'..='Z')
            .filter(|c| !st.guessed.contains(c))
            .map(|c| v2_select_option(format!("Huruf {c}"), c.to_string(), None, Some("🔤"), false))
            .collect();
        if !opts_am.is_empty() {
            children.push(v2_action_row(vec![v2_select_text(
                format!("g:{}:am", session.id),
                "Pilih huruf A - M...",
                opts_am,
                false,
            )]));
        }
        if !opts_nz.is_empty() {
            children.push(v2_action_row(vec![v2_select_text(
                format!("g:{}:nz", session.id),
                "Pilih huruf N - Z...",
                opts_nz,
                false,
            )]));
        }
    }

    let accent = if st.won {
        COLOR_SUCCESS
    } else if session.finished {
        COLOR_DANGER
    } else {
        COLOR_BLUE
    };
    vec![v2_container(accent, children)]
}

// ============================================================================
// 8 & 9. TRIVIA & QUIZ BATTLE (Shared Curated Question Bank)
// ============================================================================

#[derive(Clone, Debug)]
pub struct Question {
    pub category: &'static str,
    pub difficulty: &'static str,
    pub prompt: &'static str,
    pub choices: [&'static str; 4],
    pub correct: usize,
}

const QUESTIONS: &[Question] = &[
    Question {
        category: "Tech",
        difficulty: "Easy",
        prompt: "Bahasa pemrograman apa yang terkenal dengan borrow checker dan zero-cost abstractions?",
        choices: ["Go", "Rust", "Python", "Java"],
        correct: 1,
    },
    Question {
        category: "Tech",
        difficulty: "Medium",
        prompt: "Protokol jaringan apa yang digunakan HTTP/3 di lapisan transport?",
        choices: ["TCP", "SCTP", "QUIC", "FTP"],
        correct: 2,
    },
    Question {
        category: "Tech",
        difficulty: "Hard",
        prompt: "Dalam SQLite, mode jurnal apa yang memungkinkan pembacaan dan penulisan konkuren lebih cepat?",
        choices: ["DELETE", "WAL", "TRUNCATE", "MEMORY"],
        correct: 1,
    },
    Question {
        category: "Gaming",
        difficulty: "Easy",
        prompt: "Dalam game Minecraft, material apa yang dibutuhkan untuk membuat portal ke The Nether?",
        choices: ["Bedrock", "Obsidian", "Diamond Block", "Netherrack"],
        correct: 1,
    },
    Question {
        category: "Gaming",
        difficulty: "Medium",
        prompt: "Developer studio manakah yang merilis Elden Ring dan Dark Souls?",
        choices: ["CD Projekt Red", "FromSoftware", "Bethesda", "Square Enix"],
        correct: 1,
    },
    Question {
        category: "Gaming",
        difficulty: "Hard",
        prompt: "Tahun berapakah game The Legend of Zelda: Ocarina of Time pertama kali dirilis di Nintendo 64?",
        choices: ["1996", "1998", "2000", "1995"],
        correct: 1,
    },
    Question {
        category: "Science",
        difficulty: "Easy",
        prompt: "Planet manakah di Tata Surya yang dijuluki Planet Merah?",
        choices: ["Venus", "Mars", "Jupiter", "Saturnus"],
        correct: 1,
    },
    Question {
        category: "Science",
        difficulty: "Medium",
        prompt: "Unsur kimia dengan simbol 'Au' pada tabel periodik adalah...",
        choices: ["Perak", "Aluminium", "Emas", "Argon"],
        correct: 2,
    },
    Question {
        category: "Science",
        difficulty: "Hard",
        prompt: "Kecepatan cahaya di ruang hampa mendekati nilai...",
        choices: ["150,000 km/s", "299,792 km/s", "399,120 km/s", "1,080,000 km/s"],
        correct: 1,
    },
    Question {
        category: "History",
        difficulty: "Easy",
        prompt: "Siapakah penemu bola lampu pijar komersial yang terkenal dari Amerika Serikat?",
        choices: ["Nikola Tesla", "Thomas Edison", "Albert Einstein", "Isaac Newton"],
        correct: 1,
    },
    Question {
        category: "History",
        difficulty: "Medium",
        prompt: "Peradaban kuno manakah yang membangun Machu Picchu di Pegunungan Andes?",
        choices: ["Aztec", "Maya", "Inca", "Olmec"],
        correct: 2,
    },
    Question {
        category: "Pop Culture",
        difficulty: "Easy",
        prompt: "Platform chat gaming yang diluncurkan tahun 2015 oleh Jason Citron dan Stan Vishnevskiy adalah...",
        choices: ["TeamSpeak", "Slack", "Discord", "Guilded"],
        correct: 2,
    },
    Question {
        category: "Gaming",
        difficulty: "Easy",
        prompt: "Dalam Valorant, berapa jumlah ronde yang harus dimenangkan untuk menang regulasi standar?",
        choices: ["10", "12", "13", "16"],
        correct: 2,
    },
    Question {
        category: "Tech",
        difficulty: "Medium",
        prompt: "Port standar untuk koneksi HTTPS terenkripsi adalah...",
        choices: ["80", "22", "443", "8080"],
        correct: 2,
    },
];

#[derive(Debug)]
pub struct TriviaState {
    pub category: String,
    pub difficulty: String,
    pub current: Question,
    pub streak: i64,
    pub total_correct: i64,
    pub total_answered: i64,
    pub last_feedback: Option<String>,
}

impl TriviaState {
    pub fn pick_question(category: &str, difficulty: &str) -> Question {
        let filtered: Vec<&Question> = QUESTIONS
            .iter()
            .filter(|q| {
                (category == "All" || q.category.eq_ignore_ascii_case(category))
                    && (difficulty == "All" || q.difficulty.eq_ignore_ascii_case(difficulty))
            })
            .collect();
        let pool = if filtered.is_empty() {
            QUESTIONS.iter().collect::<Vec<_>>()
        } else {
            filtered
        };
        let mut rng = rand::rng();
        pool[rng.random_range(0..pool.len())].clone()
    }

    pub fn new(category: String, difficulty: String) -> Self {
        let current = Self::pick_question(&category, &difficulty);
        Self {
            category,
            difficulty,
            current,
            streak: 0,
            total_correct: 0,
            total_answered: 0,
            last_feedback: None,
        }
    }
}

pub fn create_trivia(id: String, p1: PlayerInfo) -> GameSession {
    GameSession {
        id,
        game: GameId::Trivia,
        owner_id: p1.user_id.clone(),
        players: vec![p1],
        spectators: Default::default(),
        wager: 0,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::Trivia(TriviaState::new("All".into(), "All".into())),
    }
}

pub async fn handle_trivia_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if user_id != session.owner_id {
        return Err(VexoraError::UnauthorizedAction);
    }
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }

    if let Some(cat) = action.strip_prefix("cat:") {
        if let GameState::Trivia(st) = &mut session.state {
            st.category = cat.to_string();
            st.current = TriviaState::pick_question(&st.category, &st.difficulty);
            st.last_feedback = Some(format!("📂 Kategori diubah ke **{cat}**."));
        }
        return Ok(());
    }
    if action == "finish" {
        let (correct, answered) = if let GameState::Trivia(st) = &session.state {
            (st.total_correct, st.total_answered)
        } else {
            (0, 0)
        };
        let outcome = if correct > 0 {
            GameOutcome::Win
        } else {
            GameOutcome::Loss
        };
        let coins = correct * 55;
        let xp = (correct * 22).max(10);
        settle_solo(db, session, outcome, coins, Some(xp), correct + answered).await?;
        return Ok(());
    }

    let choice: usize = action
        .parse()
        .map_err(|_| VexoraError::Validation("Pilihan jawaban tidak valid.".into()))?;
    if choice >= 4 {
        return Err(VexoraError::Validation("Pilihan harus 0-3.".into()));
    }

    if let GameState::Trivia(st) = &mut session.state {
        st.total_answered += 1;
        if choice == st.current.correct {
            st.streak += 1;
            st.total_correct += 1;
            st.last_feedback = Some(format!(
                "✅ **Benar!** (`{}`) • Streak: **{}🔥**",
                st.current.choices[st.current.correct], st.streak
            ));
        } else {
            st.streak = 0;
            st.last_feedback = Some(format!(
                "❌ **Salah!** Jawaban tepat: **`{}`**",
                st.current.choices[st.current.correct]
            ));
        }
        st.current = TriviaState::pick_question(&st.category, &st.difficulty);
    }
    Ok(())
}

pub fn render_trivia(session: &GameSession) -> Vec<Component> {
    let GameState::Trivia(st) = &session.state else {
        return vec![];
    };
    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 💡 Trivia Arena — `{}`", session.id),
                format!(
                    "Pemain: **{}** • Kategori: **{}** • Benar: **{}**/{} (Streak {}🔥)",
                    session.player_name(&session.owner_id),
                    st.category,
                    st.total_correct,
                    st.total_answered,
                    st.streak
                ),
            ],
            v2_raw_btn(
                format!("g:{}:finish", session.id),
                Some("Selesai & Klaim"),
                Some("🏁"),
                ButtonStyle::Success,
                session.finished,
            ),
        ),
        v2_divider(),
    ];

    if let Some(fb) = &st.last_feedback {
        children.push(v2_text(fb.clone()));
    }

    if session.finished {
        if let Some(sum) = session.last_rewards.get(&session.owner_id) {
            children.push(v2_text(format_reward_block_lang(sum, session.lang)));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        let q = &st.current;
        children.push(v2_text(format!(
            "**[{} • {}]**\n### {}",
            q.category, q.difficulty, q.prompt
        )));
        let labels = ["A", "B", "C", "D"];
        let btns: Vec<_> = (0..4)
            .map(|i| {
                v2_btn(
                    format!("g:{}:{i}", session.id),
                    format!("{}: {}", labels[i], q.choices[i]),
                    ButtonStyle::Primary,
                    false,
                )
            })
            .collect();
        children.push(v2_action_row(btns));
        children.push(v2_action_row(vec![v2_select_text(
            format!("g:{}:cat", session.id),
            "Filter Kategori Trivia...",
            vec![
                v2_select_option("Semua Kategori", "All", None, Some("🌐"), st.category == "All"),
                v2_select_option("Gaming", "Gaming", None, Some("🎮"), st.category == "Gaming"),
                v2_select_option("Tech", "Tech", None, Some("💻"), st.category == "Tech"),
                v2_select_option("Science", "Science", None, Some("🔬"), st.category == "Science"),
                v2_select_option("History", "History", None, Some("📜"), st.category == "History"),
            ],
            false,
        )]));
    }

    vec![v2_container(
        if session.finished { COLOR_PURPLE } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 8. QUIZ BATTLE (5-Round Competitive Solo vs AI or Multiplayer)
// ============================================================================

#[derive(Debug)]
pub struct QuizBattleState {
    pub questions: Vec<Question>,
    pub round: usize,
    pub scores: HashMap<String, i64>,
    pub answered_this_round: HashMap<String, usize>,
    pub vs_ai: bool,
    pub last_round_summary: Option<String>,
}

impl QuizBattleState {
    pub fn new(players: &[PlayerInfo], vs_ai: bool) -> Self {
        let mut all: Vec<Question> = QUESTIONS.to_vec();
        {
            let mut rng = rand::rng();
            all.shuffle(&mut rng);
        }
        let questions = all.into_iter().take(5).collect();
        let mut scores = HashMap::new();
        for p in players {
            scores.insert(p.user_id.clone(), 0);
        }
        Self {
            questions,
            round: 0,
            scores,
            answered_this_round: HashMap::new(),
            vs_ai,
            last_round_summary: None,
        }
    }
}

pub fn create_quiz_battle(
    id: String,
    mut players: Vec<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = players.len() <= 1;
    if vs_ai {
        players.push(PlayerInfo {
            user_id: "BOT_AI".into(),
            name: "Vexora QuizBot".into(),
        });
    }
    let owner_id = players[0].user_id.clone();
    let state = QuizBattleState::new(&players, vs_ai);
    GameSession {
        id,
        game: GameId::QuizBattle,
        owner_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::QuizBattle(state),
    }
}

pub async fn handle_quiz_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    if !session.is_participant(user_id) {
        return Err(VexoraError::UnauthorizedAction);
    }

    let human_count = session
        .players
        .iter()
        .filter(|p| !p.user_id.starts_with("BOT_"))
        .count();

    let (done, winners, draw, scores_copy) = {
        let GameState::QuizBattle(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        if action == "next" {
            if st.answered_this_round.is_empty() {
                return Err(VexoraError::Validation("Belum ada yang menjawab ronde ini.".into()));
            }
        } else {
            let choice: usize = action
                .parse()
                .map_err(|_| VexoraError::Validation("Pilihan jawaban tidak valid.".into()))?;
            if st.answered_this_round.contains_key(user_id) {
                return Err(VexoraError::Validation("Kamu sudah menjawab ronde ini!".into()));
            }
            st.answered_this_round.insert(user_id.to_string(), choice);
        }

        let all_answered = st.answered_this_round.len() >= human_count || action == "next";
        if !all_answered {
            return Ok(());
        }

        let correct_idx = st.questions[st.round].correct;
        let correct_label = st.questions[st.round].choices[correct_idx];
        let mut round_winners = Vec::new();
        for (uid, &ans) in &st.answered_this_round {
            if ans == correct_idx {
                *st.scores.entry(uid.clone()).or_default() += 100;
                round_winners.push(format!("<@{uid}>"));
            }
        }
        if st.vs_ai {
            let ai_right = {
                let mut rng = rand::rng();
                rng.random_range(0..100) < 60
            };
            if ai_right {
                *st.scores.entry("BOT_AI".into()).or_default() += 100;
            }
        }
        st.last_round_summary = Some(format!(
            "Ronde {} selesai! Jawaban benar: **`{correct_label}`** • Benar: {}",
            st.round + 1,
            if round_winners.is_empty() {
                "Tidak ada".to_string()
            } else {
                round_winners.join(", ")
            }
        ));
        st.answered_this_round.clear();
        st.round += 1;

        if st.round >= st.questions.len() {
            let max_score = st.scores.values().copied().max().unwrap_or(0);
            let tops: Vec<String> = st
                .scores
                .iter()
                .filter(|&(_, &sc)| sc == max_score)
                .map(|(uid, _)| uid.clone())
                .collect();
            let draw = tops.len() > 1 && !st.vs_ai;
            (true, tops, draw, st.scores.clone())
        } else {
            (false, Vec::new(), false, HashMap::new())
        }
    };

    if done {
        let vs_ai = if let GameState::QuizBattle(st) = &session.state {
            st.vs_ai
        } else {
            false
        };
        if vs_ai {
            let my_sc = scores_copy.get(&session.owner_id).copied().unwrap_or(0);
            let ai_sc = scores_copy.get("BOT_AI").copied().unwrap_or(0);
            let outcome = if my_sc > ai_sc {
                GameOutcome::Win
            } else if my_sc == ai_sc {
                GameOutcome::Draw
            } else {
                GameOutcome::Loss
            };
            let coins = match outcome {
                GameOutcome::Win => 200 + (my_sc / 5),
                GameOutcome::Draw => 70,
                GameOutcome::Loss => 25,
            };
            settle_solo(db, session, outcome, coins, None, my_sc).await?;
        } else {
            settle_multiplayer(db, session, &winners, draw, &scores_copy).await?;
        }
    }
    Ok(())
}

pub fn render_quiz_battle(session: &GameSession) -> Vec<Component> {
    let GameState::QuizBattle(st) = &session.state else {
        return vec![];
    };
    let scoreboard: String = session
        .players
        .iter()
        .map(|p| format!("**{}**: {} pts", p.name, st.scores.get(&p.user_id).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join("  •  ");

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## ⚔️ Quiz Battle — `{}`", session.id),
                format!("{scoreboard}\n{}", spectator_footer_text(session)),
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

    if let Some(sum) = &st.last_round_summary {
        children.push(v2_text(sum.clone()));
    }

    if session.finished {
        if st.vs_ai {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        let q = &st.questions[st.round];
        children.push(v2_text(format!(
            "**Ronde {}/{}** • [{}]\n### {}",
            st.round + 1,
            st.questions.len(),
            q.category,
            q.prompt
        )));
        let labels = ["A", "B", "C", "D"];
        children.push(v2_action_row(
            (0..4)
                .map(|i| {
                    v2_btn(
                        format!("g:{}:{i}", session.id),
                        format!("{}: {}", labels[i], q.choices[i]),
                        ButtonStyle::Primary,
                        false,
                    )
                })
                .collect(),
        ));
    }

    vec![v2_container(
        if session.finished { COLOR_PURPLE } else { COLOR_BLUE },
        children,
    )]
}

// ============================================================================
// 10. MATH BATTLE (5-Round Dynamic Arithmetic Speed Duel)
// ============================================================================

#[derive(Clone, Debug)]
pub struct MathProblem {
    pub expr: String,
    pub choices: [i64; 4],
    pub correct_idx: usize,
}

impl MathProblem {
    pub fn generate(level: usize) -> Self {
        let mut rng = rand::rng();
        let (expr, ans) = match rng.random_range(0..3) {
            0 => {
                let a = rng.random_range(12..=(35 + level as i64 * 15));
                let b = rng.random_range(11..=(30 + level as i64 * 12));
                (format!("{a} + {b} = ?"), a + b)
            }
            1 => {
                let a = rng.random_range(40..=(95 + level as i64 * 20));
                let b = rng.random_range(10..=39);
                (format!("{a} - {b} = ?"), a - b)
            }
            _ => {
                let a = rng.random_range(4..=(12 + level as i64 * 2));
                let b = rng.random_range(3..=12);
                (format!("{a} × {b} = ?"), a * b)
            }
        };
        let mut opts = vec![ans];
        while opts.len() < 4 {
            let offset = rng.random_range(-12..=12);
            let cand = ans + offset;
            if cand != ans && !opts.contains(&cand) {
                opts.push(cand);
            }
        }
        opts.shuffle(&mut rng);
        let correct_idx = opts.iter().position(|&x| x == ans).unwrap_or(0);
        Self {
            expr,
            choices: [opts[0], opts[1], opts[2], opts[3]],
            correct_idx,
        }
    }
}

#[derive(Debug)]
pub struct MathBattleState {
    pub problems: Vec<MathProblem>,
    pub round: usize,
    pub scores: HashMap<String, i64>,
    pub answered: HashMap<String, usize>,
    pub vs_ai: bool,
    pub last_feedback: Option<String>,
}

impl MathBattleState {
    pub fn new(players: &[PlayerInfo], vs_ai: bool) -> Self {
        let problems = (0..5).map(MathProblem::generate).collect();
        let mut scores = HashMap::new();
        for p in players {
            scores.insert(p.user_id.clone(), 0);
        }
        Self {
            problems,
            round: 0,
            scores,
            answered: HashMap::new(),
            vs_ai,
            last_feedback: None,
        }
    }
}

pub fn create_math_battle(
    id: String,
    mut players: Vec<PlayerInfo>,
    wager: i64,
) -> GameSession {
    let vs_ai = players.len() <= 1;
    if vs_ai {
        players.push(PlayerInfo {
            user_id: "BOT_AI".into(),
            name: "Vexora CalcBot".into(),
        });
    }
    let owner_id = players[0].user_id.clone();
    let state = MathBattleState::new(&players, vs_ai);
    GameSession {
        id,
        game: GameId::MathBattle,
        owner_id,
        players,
        spectators: Default::default(),
        wager,
        settled: false,
        finished: false,
        created_at: crate::utils::now_unix(),
        last_rewards: HashMap::new(),
        guild_id: None,
        rewarded_levels: HashSet::new(),
        lang: crate::utils::Lang::En,
        state: GameState::MathBattle(state),
    }
}

pub async fn handle_math_action(
    db: &Database,
    session: &mut GameSession,
    user_id: &str,
    action: &str,
) -> VexoraResult<()> {
    if session.finished {
        return Err(VexoraError::SessionEnded);
    }
    if !session.is_participant(user_id) {
        return Err(VexoraError::UnauthorizedAction);
    }

    let human_count = session
        .players
        .iter()
        .filter(|p| !p.user_id.starts_with("BOT_"))
        .count();

    let (done, winners, draw, scores_copy) = {
        let GameState::MathBattle(st) = &mut session.state else {
            return Err(VexoraError::SessionEnded);
        };
        let choice: usize = action
            .parse()
            .map_err(|_| VexoraError::Validation("Pilihan angka tidak valid.".into()))?;
        if st.answered.contains_key(user_id) {
            return Err(VexoraError::Validation("Kamu sudah menjawab soal ini!".into()));
        }
        st.answered.insert(user_id.to_string(), choice);
        if st.answered.len() < human_count {
            return Ok(());
        }

        let prob = &st.problems[st.round];
        let ans_val = prob.choices[prob.correct_idx];
        for (uid, &ans) in &st.answered {
            if ans == prob.correct_idx {
                *st.scores.entry(uid.clone()).or_default() += 100;
            }
        }
        if st.vs_ai {
            let ai_ok = {
                let mut rng = rand::rng();
                rng.random_range(0..100) < 65
            };
            if ai_ok {
                *st.scores.entry("BOT_AI".into()).or_default() += 100;
            }
        }
        st.last_feedback = Some(format!(
            "Ronde {}: `{}` → Jawaban tepat: **`{ans_val}`**",
            st.round + 1,
            prob.expr
        ));
        st.answered.clear();
        st.round += 1;

        if st.round >= st.problems.len() {
            let max_sc = st.scores.values().copied().max().unwrap_or(0);
            let tops: Vec<String> = st
                .scores
                .iter()
                .filter(|&(_, &sc)| sc == max_sc)
                .map(|(u, _)| u.clone())
                .collect();
            let draw = tops.len() > 1 && !st.vs_ai;
            (true, tops, draw, st.scores.clone())
        } else {
            (false, Vec::new(), false, HashMap::new())
        }
    };

    if done {
        let vs_ai = if let GameState::MathBattle(st) = &session.state {
            st.vs_ai
        } else {
            false
        };
        if vs_ai {
            let my_sc = scores_copy.get(&session.owner_id).copied().unwrap_or(0);
            let ai_sc = scores_copy.get("BOT_AI").copied().unwrap_or(0);
            let outcome = if my_sc > ai_sc {
                GameOutcome::Win
            } else if my_sc == ai_sc {
                GameOutcome::Draw
            } else {
                GameOutcome::Loss
            };
            let coins = match outcome {
                GameOutcome::Win => 160 + (my_sc / 5),
                GameOutcome::Draw => 60,
                GameOutcome::Loss => 20,
            };
            settle_solo(db, session, outcome, coins, None, my_sc).await?;
        } else {
            settle_multiplayer(db, session, &winners, draw, &scores_copy).await?;
        }
    }
    Ok(())
}

pub fn render_math_battle(session: &GameSession) -> Vec<Component> {
    let GameState::MathBattle(st) = &session.state else {
        return vec![];
    };
    let scoreboard: String = session
        .players
        .iter()
        .map(|p| format!("**{}**: {}", p.name, st.scores.get(&p.user_id).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join("  •  ");

    let mut children = vec![
        v2_section_btn(
            vec![
                format!("## 🧮 Math Battle — `{}`", session.id),
                format!("{scoreboard}\n{}", spectator_footer_text(session)),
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

    if let Some(fb) = &st.last_feedback {
        children.push(v2_text(fb.clone()));
    }

    if session.finished {
        if st.vs_ai {
            if let Some(sum) = session.last_rewards.get(&session.owner_id) {
                children.push(v2_text(format_reward_block_lang(sum, session.lang)));
            }
        } else {
            children.push(multi_summary_text(session));
        }
        children.push(v2_action_row(rematch_and_menu_buttons(session)));
    } else {
        let p = &st.problems[st.round];
        children.push(v2_text(format!(
            "**Soal {}/{}**\n# `{}`",
            st.round + 1,
            st.problems.len(),
            p.expr
        )));
        children.push(v2_action_row(
            (0..4)
                .map(|i| {
                    v2_btn(
                        format!("g:{}:{i}", session.id),
                        p.choices[i].to_string(),
                        ButtonStyle::Primary,
                        false,
                    )
                })
                .collect(),
        ));
    }

    vec![v2_container(
        if session.finished { COLOR_PURPLE } else { COLOR_BLUE },
        children,
    )]
}

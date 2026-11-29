use serde::{Deserialize, Serialize};

/// All 21 interactive mini-games supported by Vexora.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum GameId {
    TicTacToe,
    Rps,
    Wordle,
    Hangman,
    Minesweeper,
    ConnectFour,
    Blackjack,
    QuizBattle,
    Trivia,
    MathBattle,
    Bingo,
    Werewolf,
    Mafia,
    MemoryMatch,
    NumberGuess,
    ReactionTest,
    Fishing,
    Mining,
    SlotMachine,
    CoinFlip,
    DiceRoll,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum GameCategory {
    StrategyBoard,
    WordLogic,
    CasinoLuck,
    ArcadeAdventure,
    PartySocial,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GameMode {
    Solo,
    Multiplayer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum GameOutcome {
    Win,
    Loss,
    Draw,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameRewardSummary {
    pub outcome: GameOutcome,
    pub coins_delta: i64,
    pub xp_gained: i64,
    pub leveled_up_to: Option<i64>,
    pub level_up_bonus: i64,
    pub newly_unlocked_achievements: Vec<String>,
}

impl GameCategory {
    pub const ALL: [Self; 5] = [
        Self::StrategyBoard,
        Self::WordLogic,
        Self::CasinoLuck,
        Self::ArcadeAdventure,
        Self::PartySocial,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StrategyBoard => "strategy",
            Self::WordLogic => "word_logic",
            Self::CasinoLuck => "casino",
            Self::ArcadeAdventure => "arcade",
            Self::PartySocial => "party",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "strategy" => Some(Self::StrategyBoard),
            "word_logic" => Some(Self::WordLogic),
            "casino" => Some(Self::CasinoLuck),
            "arcade" => Some(Self::ArcadeAdventure),
            "party" => Some(Self::PartySocial),
            _ => None,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::StrategyBoard => "Strategy & Board",
            Self::WordLogic => "Word, Quiz & Logic",
            Self::CasinoLuck => "Casino & Wager",
            Self::ArcadeAdventure => "Arcade & Gathering",
            Self::PartySocial => "Party & Social Deduction",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Self::StrategyBoard => "♟️",
            Self::WordLogic => "🧠",
            Self::CasinoLuck => "🎰",
            Self::ArcadeAdventure => "⚡",
            Self::PartySocial => "🎭",
        }
    }
}

impl GameId {
    pub const ALL: [Self; 21] = [
        Self::TicTacToe,
        Self::Rps,
        Self::Wordle,
        Self::Hangman,
        Self::Minesweeper,
        Self::ConnectFour,
        Self::Blackjack,
        Self::QuizBattle,
        Self::Trivia,
        Self::MathBattle,
        Self::Bingo,
        Self::Werewolf,
        Self::Mafia,
        Self::MemoryMatch,
        Self::NumberGuess,
        Self::ReactionTest,
        Self::Fishing,
        Self::Mining,
        Self::SlotMachine,
        Self::CoinFlip,
        Self::DiceRoll,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TicTacToe => "tictactoe",
            Self::Rps => "rps",
            Self::Wordle => "wordle",
            Self::Hangman => "hangman",
            Self::Minesweeper => "minesweeper",
            Self::ConnectFour => "connect4",
            Self::Blackjack => "blackjack",
            Self::QuizBattle => "quiz_battle",
            Self::Trivia => "trivia",
            Self::MathBattle => "math_battle",
            Self::Bingo => "bingo",
            Self::Werewolf => "werewolf",
            Self::Mafia => "mafia",
            Self::MemoryMatch => "memory",
            Self::NumberGuess => "number_guess",
            Self::ReactionTest => "reaction",
            Self::Fishing => "fishing",
            Self::Mining => "mining",
            Self::SlotMachine => "slots",
            Self::CoinFlip => "coinflip",
            Self::DiceRoll => "dice",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.as_str() == s)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::TicTacToe => "Tic Tac Toe",
            Self::Rps => "Rock Paper Scissors",
            Self::Wordle => "Wordle",
            Self::Hangman => "Hangman",
            Self::Minesweeper => "Minesweeper",
            Self::ConnectFour => "Connect Four",
            Self::Blackjack => "Blackjack",
            Self::QuizBattle => "Quiz Battle",
            Self::Trivia => "Trivia",
            Self::MathBattle => "Math Battle",
            Self::Bingo => "Bingo",
            Self::Werewolf => "Werewolf",
            Self::Mafia => "Mafia",
            Self::MemoryMatch => "Memory Match",
            Self::NumberGuess => "Number Guessing",
            Self::ReactionTest => "Reaction Test",
            Self::Fishing => "Fishing",
            Self::Mining => "Mining",
            Self::SlotMachine => "Slot Machine",
            Self::CoinFlip => "Coin Flip",
            Self::DiceRoll => "Dice Roll",
        }
    }

    pub const fn emoji(self) -> &'static str {
        match self {
            Self::TicTacToe => "❌",
            Self::Rps => "✊",
            Self::Wordle => "🟩",
            Self::Hangman => "🪢",
            Self::Minesweeper => "💣",
            Self::ConnectFour => "🔴",
            Self::Blackjack => "🃏",
            Self::QuizBattle => "⚔️",
            Self::Trivia => "💡",
            Self::MathBattle => "🧮",
            Self::Bingo => "🎱",
            Self::Werewolf => "🐺",
            Self::Mafia => "🕵️",
            Self::MemoryMatch => "🧩",
            Self::NumberGuess => "🔢",
            Self::ReactionTest => "⚡",
            Self::Fishing => "🎣",
            Self::Mining => "⛏️",
            Self::SlotMachine => "🎰",
            Self::CoinFlip => "🪙",
            Self::DiceRoll => "🎲",
        }
    }

    pub const fn category(self) -> GameCategory {
        match self {
            Self::TicTacToe | Self::Rps | Self::Minesweeper | Self::ConnectFour => {
                GameCategory::StrategyBoard
            }
            Self::Wordle | Self::Hangman | Self::QuizBattle | Self::Trivia | Self::MathBattle => {
                GameCategory::WordLogic
            }
            Self::Blackjack | Self::SlotMachine | Self::CoinFlip | Self::DiceRoll => {
                GameCategory::CasinoLuck
            }
            Self::MemoryMatch
            | Self::NumberGuess
            | Self::ReactionTest
            | Self::Fishing
            | Self::Mining => GameCategory::ArcadeAdventure,
            Self::Bingo | Self::Werewolf | Self::Mafia => GameCategory::PartySocial,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::TicTacToe => "Duel 3x3 klasik melawan Vexora AI atau pemain lain.",
            Self::Rps => "Batu Gunting Kertas cepat, mendukung mode PvP & taruhan.",
            Self::Wordle => "Tebak kata rahasia 5 huruf dalam 6 percobaan.",
            Self::Hangman => "Tebak huruf demi huruf sebelum nyawa habis.",
            Self::Minesweeper => "Buka kotak aman 4x5, hindari ranjau, dan Cash Out!",
            Self::ConnectFour => "Susun 4 keping sejajar di papan 7x6 melawan AI atau teman.",
            Self::Blackjack => "Kalahkan dealer mendekati 21 dengan Hit, Stand, atau Double.",
            Self::QuizBattle => "Pertarungan kuis 5 ronde cepat antar pemain atau AI.",
            Self::Trivia => "Uji wawasan dengan kategori & tingkat kesulitan pilihan.",
            Self::MathBattle => "Duel hitung cepat 5 ronde dengan bonus kombo.",
            Self::Bingo => "Lengkapi baris, kolom, atau diagonal pada kartu 5x5.",
            Self::Werewolf => "Game deduksi sosial malam & siang bersama teman atau AI.",
            Self::Mafia => "Ungkap sindikat Mafia sebelum seluruh warga tersingkir.",
            Self::MemoryMatch => "Cocokkan 8 pasang kartu emoji dalam jumlah langkah seminimal mungkin.",
            Self::NumberGuess => "Tebak angka rahasia dengan petunjuk Tinggi/Rendah.",
            Self::ReactionTest => "Uji kecepatan refleks dalam milidetik begitu tombol hijau muncul.",
            Self::Fishing => "Lempar pancing, dapatkan ikan langka, dan jual hasilnya.",
            Self::Mining => "Tambang bijih berharga hingga Vexora Crystal di kedalaman gua.",
            Self::SlotMachine => "Putar 3 gulungan neon untuk jackpot hingga 25x taruhan.",
            Self::CoinFlip => "Tebak sisi koin atau tantang pemain lain secara 1v1.",
            Self::DiceRoll => "Lempar dadu d6/2d6/d20 atau duel lemparan tertinggi.",
        }
    }

    pub const fn description_lang(self, lang: crate::utils::Lang) -> &'static str {
        match lang {
            crate::utils::Lang::Id => self.description(),
            crate::utils::Lang::En => match self {
                Self::TicTacToe => "Classic 3x3 duel against Vexora AI or another player.",
                Self::Rps => "Fast Rock Paper Scissors with PvP & wager support.",
                Self::Wordle => "Guess the secret 5-letter word in 6 attempts.",
                Self::Hangman => "Guess letter by letter before running out of lives.",
                Self::Minesweeper => "Reveal safe tiles on a 4x5 grid, avoid mines, and Cash Out!",
                Self::ConnectFour => "Connect 4 discs in a row on a 7x6 board vs AI or a friend.",
                Self::Blackjack => "Beat the dealer closest to 21 with Hit, Stand, or Double.",
                Self::QuizBattle => "Fast 5-round quiz showdown against players or AI.",
                Self::Trivia => "Test your knowledge across chosen categories & difficulties.",
                Self::MathBattle => "5-round speed math duel with combo bonuses.",
                Self::Bingo => "Complete a row, column, or diagonal on a 5x5 card.",
                Self::Werewolf => "Day & night social deduction game with friends or AI.",
                Self::Mafia => "Uncover the Mafia syndicate before all townies are eliminated.",
                Self::MemoryMatch => "Match 8 emoji card pairs in as few moves as possible.",
                Self::NumberGuess => "Guess the secret number with Higher/Lower hints.",
                Self::ReactionTest => "Test your reflex speed in milliseconds when green appears.",
                Self::Fishing => "Cast your line, reel in rare fish, and sell your catch.",
                Self::Mining => "Mine precious ores down to Vexora Crystal in deep caverns.",
                Self::SlotMachine => "Spin 3 neon reels for jackpots up to 25x your wager.",
                Self::CoinFlip => "Call Heads or Tails or challenge another player 1v1.",
                Self::DiceRoll => "Roll d6/2d6/d20 or duel for the highest roll.",
            },
        }
    }

    pub const fn supports_multiplayer(self) -> bool {
        matches!(
            self,
            Self::TicTacToe
                | Self::Rps
                | Self::ConnectFour
                | Self::QuizBattle
                | Self::MathBattle
                | Self::Bingo
                | Self::Werewolf
                | Self::Mafia
                | Self::CoinFlip
                | Self::DiceRoll
        )
    }

    pub const fn supports_wager(self) -> bool {
        matches!(
            self,
            Self::TicTacToe
                | Self::Rps
                | Self::ConnectFour
                | Self::Blackjack
                | Self::Minesweeper
                | Self::SlotMachine
                | Self::CoinFlip
                | Self::DiceRoll
        )
    }

    pub const fn max_players(self) -> usize {
        match self {
            Self::TicTacToe
            | Self::Rps
            | Self::ConnectFour
            | Self::CoinFlip
            | Self::DiceRoll => 2,
            Self::QuizBattle | Self::MathBattle | Self::Bingo => 8,
            Self::Werewolf | Self::Mafia => 10,
            _ => 1,
        }
    }

    pub const fn base_rewards(self) -> (i64, i64) {
        // (base_coins, base_xp) for a win
        match self {
            Self::TicTacToe => (90, 35),
            Self::Rps => (60, 25),
            Self::Wordle => (180, 65),
            Self::Hangman => (120, 45),
            Self::Minesweeper => (160, 60),
            Self::ConnectFour => (150, 55),
            Self::Blackjack => (140, 50),
            Self::QuizBattle => (200, 75),
            Self::Trivia => (110, 40),
            Self::MathBattle => (150, 55),
            Self::Bingo => (170, 60),
            Self::Werewolf => (300, 110),
            Self::Mafia => (300, 110),
            Self::MemoryMatch => (140, 50),
            Self::NumberGuess => (100, 35),
            Self::ReactionTest => (85, 30),
            Self::Fishing => (95, 35),
            Self::Mining => (115, 40),
            Self::SlotMachine => (100, 30),
            Self::CoinFlip => (70, 25),
            Self::DiceRoll => (80, 28),
        }
    }
}

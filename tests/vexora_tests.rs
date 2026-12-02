use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use dashmap::DashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use tower::Service;
use vexora_bot::backend::{self, AppState, auth::SessionUser, auth::sign_session};
use vexora_bot::cache::CacheService;
use vexora_bot::cards::CardService;
use vexora_bot::commands::{build_commands, ecosystem_views, views};
use vexora_bot::database::Database;
use vexora_bot::economy::EconomyService;
use vexora_bot::games::{
    handle_button, handle_modal, handle_select, launch_multiplayer_game, launch_solo_game,
    render_session,
    session::{GameManager, GameState, PlayerInfo},
};
use vexora_bot::guilds::{GuildRole, GuildService};
use vexora_bot::leveling::LevelingService;
use vexora_bot::marketplace::MarketplaceService;
use vexora_bot::models::{
    GameId, GameOutcome, LeaderboardCategory, LobbyVisibility, RpgClass, RpgZone, VexoraError,
};
use vexora_bot::pets::PetService;
use vexora_bot::progression::{BattlePassService, EventService, PrestigeService, QuestService};
use vexora_bot::rpg::{RpgBattleManager, RpgService};
use vexora_bot::systems::{AntiSpamGuard, MultiplayerManager};
use vexora_bot::tournaments::TournamentService;
use vexora_bot::utils::{Lang, format_duration_lang, now_unix};
use twilight_validate::{command::command as validate_command, message::components as validate_v2};

async fn setup_test_db() -> Database {
    Database::connect_and_migrate("sqlite::memory:")
        .await
        .expect("in-memory sqlite migration should succeed")
}

#[tokio::test]
async fn test_all_11_commands_registered_and_valid() {
    let cmds = build_commands();
    let expected = [
        "help",
        "menu",
        "games",
        "profile",
        "leaderboard",
        "daily",
        "balance",
        "shop",
        "inventory",
        "stats",
        "achievements",
        "join",
        "lang",
        "support",
        "rpg",
        "pet",
        "card",
        "tournament",
        "guild",
        "market",
        "quest",
        "battlepass",
        "event",
        "achievement",
        "prestige",
        "reminder",
        "premium",
        "vote",
    ];
    assert_eq!(cmds.len(), expected.len());
    for name in expected {
        assert!(
            cmds.iter().any(|c| c.name == name),
            "Missing command /{name}"
        );
    }
    for cmd in &cmds {
        validate_command(cmd).unwrap_or_else(|e| panic!("Invalid command /{}: {e}", cmd.name));
    }
    let join_cmd = cmds.iter().find(|c| c.name == "join").unwrap();
    assert_eq!(join_cmd.options.len(), 1);
    assert_eq!(join_cmd.options[0].name, "code");
    assert_eq!(join_cmd.options[0].required, Some(true));

    let lang_cmd = cmds.iter().find(|c| c.name == "lang").unwrap();
    assert_eq!(lang_cmd.options.len(), 1);
    assert_eq!(lang_cmd.options[0].name, "language");
    assert_eq!(lang_cmd.options[0].choices.as_ref().unwrap().len(), 2);
}

#[tokio::test]
async fn test_economy_deposit_withdraw_transfer_and_no_double_claim() {
    let db = setup_test_db().await;
    db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    db.ensure_player("u2", "bob", "Bob", None).await.unwrap();

    // Daily claim works once, second claim blocked by cooldown
    let daily = EconomyService::claim_daily(&db, "u1").await.unwrap();
    assert!(daily.amount_delta >= 350);
    let second = EconomyService::claim_daily(&db, "u1").await;
    assert!(matches!(second, Err(VexoraError::CooldownActive { .. })));

    // Deposit & Withdraw
    let dep = EconomyService::deposit(&db, "u1", 200).await.unwrap();
    assert_eq!(dep.new_bank, 200);
    let wd = EconomyService::withdraw(&db, "u1", 100).await.unwrap();
    assert_eq!(wd.new_bank, 100);

    // Transfer & atomic balance check
    let tx = EconomyService::transfer(&db, "u1", "u2", "bob", "Bob", 150)
        .await
        .unwrap();
    assert_eq!(tx.amount_delta, -150);
    let bob = db.get_player("u2").await.unwrap();
    assert_eq!(bob.wallet, 650); // 500 welcome + 150

    // Insufficient funds rejected cleanly
    let over = EconomyService::transfer(&db, "u1", "u2", "bob", "Bob", 999_999).await;
    assert!(matches!(over, Err(VexoraError::InsufficientFunds { .. })));
}

#[tokio::test]
async fn test_shop_inventory_and_achievements_anti_double_claim() {
    let db = setup_test_db().await;
    db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    EconomyService::credit_coins(&db, "u1", 5000, "test", None)
        .await
        .unwrap();

    // Buy rod & xp chip & vault upgrade
    EconomyService::buy_item(&db, "u1", "rod_carbon", 1)
        .await
        .unwrap();
    EconomyService::buy_item(&db, "u1", "boost_xp_1h", 1)
        .await
        .unwrap();
    EconomyService::buy_item(&db, "u1", "vault_expand", 1)
        .await
        .unwrap();

    let p = db.get_player("u1").await.unwrap();
    assert_eq!(p.equipped_rod.as_deref(), Some("rod_carbon"));
    assert_eq!(p.bank_capacity, 20_000);

    // Activate XP booster
    EconomyService::use_or_equip_item(&db, "u1", "boost_xp_1h")
        .await
        .unwrap();
    let p2 = db.get_player("u1").await.unwrap();
    assert!(p2.xp_boost_until > 0);

    // Record win -> double XP applies + achievements unlock + claimable only once
    let res = LevelingService::record_game_result(
        &db,
        "u1",
        GameId::Wordle,
        GameOutcome::Win,
        200,
        75,
        500,
    )
    .await
    .unwrap();
    assert_eq!(res.xp_gained, 150); // 75 * 2x booster

    let (cnt1, coins1, _, _) = LevelingService::claim_all_achievements(&db, "u1")
        .await
        .unwrap();
    assert!(cnt1 >= 1 && coins1 > 0);
    let (cnt2, coins2, _, _) = LevelingService::claim_all_achievements(&db, "u1")
        .await
        .unwrap();
    assert_eq!(cnt2, 0);
    assert_eq!(coins2, 0);
}

#[tokio::test]
async fn test_all_21_games_launch_and_render_valid_components_v2() {
    let db = setup_test_db().await;
    let gm = GameManager::new();
    db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    EconomyService::credit_coins(&db, "u1", 10_000, "test", None)
        .await
        .unwrap();

    for game in GameId::ALL {
        let wager = if game.supports_wager() { 50 } else { 0 };
        let sid = launch_solo_game(
            &db,
            &gm,
            game,
            PlayerInfo {
                user_id: "u1".into(),
                name: "Alice".into(),
            },
            wager,
            None,
        )
        .await
        .unwrap_or_else(|e| panic!("Failed launching {:?}: {e}", game));

        let arc = gm.get_session(&sid).unwrap();
        let guard = arc.lock().await;
        let comps = render_session(&guard);
        validate_v2(&comps, true).unwrap_or_else(|e| {
            panic!("Components V2 validation failed for {:?}: {e}", game)
        });
    }
}

#[tokio::test]
async fn test_interactive_gameplay_flows() {
    let db = setup_test_db().await;
    let gm = GameManager::new();
    db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    db.ensure_player("u2", "bob", "Bob", None).await.unwrap();

    // 1. Wordle modal solve
    let wid = launch_solo_game(
        &db,
        &gm,
        GameId::Wordle,
        PlayerInfo {
            user_id: "u1".into(),
            name: "Alice".into(),
        },
        0,
        None,
    )
    .await
    .unwrap();
    let w_arc = gm.get_session(&wid).unwrap();
    let secret = {
        let g = w_arc.lock().await;
        match &g.state {
            GameState::Wordle(st) => st.secret.clone(),
            _ => unreachable!(),
        }
    };
    {
        let mut g = w_arc.lock().await;
        let comps = handle_modal(&db, &mut g, "u1", "wordle", &secret)
            .await
            .unwrap();
        validate_v2(&comps, true).unwrap();
        assert!(g.finished);
        assert!(g.settled);
    }

    // 2. Tic Tac Toe PvP + Spectator + No double settle
    let tid = launch_multiplayer_game(
        &db,
        &gm,
        GameId::TicTacToe,
        vec![
            PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
            PlayerInfo { user_id: "u2".into(), name: "Bob".into() },
        ],
        0,
        None,
    )
    .await
    .unwrap();
    let t_arc = gm.get_session(&tid).unwrap();
    {
        let mut g = t_arc.lock().await;
        // Unauthorized user cannot move
        let bad = handle_button(&db, &mut g, "u2", "0").await;
        assert!(matches!(bad, Err(VexoraError::UnauthorizedAction)));
        // Valid alternating moves: P1 wins row 0 (0,1,2)
        handle_button(&db, &mut g, "u1", "0").await.unwrap();
        handle_button(&db, &mut g, "u2", "3").await.unwrap();
        handle_button(&db, &mut g, "u1", "1").await.unwrap();
        handle_button(&db, &mut g, "u2", "4").await.unwrap();
        handle_button(&db, &mut g, "u1", "2").await.unwrap();
        assert!(g.finished);
        assert!(g.settled);
    }

    // 3. Werewolf night & day vote phase
    let wwid = launch_multiplayer_game(
        &db,
        &gm,
        GameId::Werewolf,
        vec![PlayerInfo { user_id: "u1".into(), name: "Alice".into() }],
        0,
        None,
    )
    .await
    .unwrap();
    let ww_arc = gm.get_session(&wwid).unwrap();
    {
        let mut g = ww_arc.lock().await;
        handle_button(&db, &mut g, "u1", "role").await.unwrap();
        handle_button(&db, &mut g, "u1", "resolve_night")
            .await
            .unwrap();
        let comps = render_session(&g);
        validate_v2(&comps, true).unwrap();
    }

    // 4. Hangman select menu letter
    let hid = launch_solo_game(
        &db,
        &gm,
        GameId::Hangman,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    let h_arc = gm.get_session(&hid).unwrap();
    {
        let mut g = h_arc.lock().await;
        handle_select(&db, &mut g, "u1", "am", "A").await.unwrap();
        let comps = render_session(&g);
        validate_v2(&comps, true).unwrap();
    }
}

#[tokio::test]
async fn test_multiplayer_lobby_matchmaking_and_ui_views() {
    let db = setup_test_db().await;
    let mp = MultiplayerManager::new();
    let p1 = db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    let _p2 = db.ensure_player("u2", "bob", "Bob", None).await.unwrap();

    // Private room requires invite or code
    let room = mp
        .create_lobby(
            GameId::ConnectFour,
            "u1".into(),
            "Alice".into(),
            123,
            LobbyVisibility::Private,
            0,
        )
        .unwrap();
    assert!(mp.join_lobby(&room.code, "u2".into(), "Bob".into(), false).is_err());
    let norm = vexora_bot::utils::validation::normalize_room_code(&format!(" {} ", room.code.to_lowercase())).unwrap();
    let joined = mp
        .join_lobby(&norm, "u2".into(), "Bob".into(), true)
        .unwrap();
    assert_eq!(joined.players.len(), 2);
    let (spec_room, added) = mp.toggle_spectator(&room.code, "u3".into()).unwrap();
    assert!(added);
    validate_v2(&views::render_lobby_v2(&spec_room, Lang::En), true).unwrap();

    // Matchmaking queue pairs two players
    let first = mp
        .enqueue_or_match(GameId::Rps, "u1".into(), "Alice".into(), 1)
        .unwrap();
    assert!(first.is_err());
    let matched = mp
        .enqueue_or_match(GameId::Rps, "u2".into(), "Bob".into(), 1)
        .unwrap();
    assert!(matched.is_ok());

    // Validate all UI screens against Discord Components V2 validator (English default & Indonesian)
    for lang in [Lang::En, Lang::Id] {
        validate_v2(&views::render_main_menu_v2(&p1, lang), true).unwrap();
        validate_v2(&views::render_games_launcher_v2(None, lang), true).unwrap();
        validate_v2(&views::render_profile_card_v2(&p1, Some(1), &["🏅".into()], true, Some("💎 Pro"), lang), true).unwrap();
        let lb = db.get_leaderboard(LeaderboardCategory::Richest, 10, 0).await.unwrap();
        validate_v2(&views::render_leaderboard_v2(LeaderboardCategory::Richest, &lb, 0, 1, Some(1), lang), true).unwrap();
        validate_v2(&views::render_balance_v2(&p1, 0, 0, 0, None, lang), true).unwrap();
        validate_v2(&views::render_shop_v2(&p1, Some("rod_carbon"), None, lang), true).unwrap();
        validate_v2(&views::render_inventory_v2(&p1, &[], None, lang), true).unwrap();
        validate_v2(&views::render_stats_v2(&p1, &[], None, lang), true).unwrap();
        let achs = LevelingService::get_achievement_statuses(&db, "u1").await.unwrap();
        validate_v2(&views::render_achievements_v2(&achs, 0, None, lang), true).unwrap();
        validate_v2(&views::render_multiplayer_hub_v2(None, lang), true).unwrap();
        validate_v2(&views::render_lang_v2(lang, true), true).unwrap();
    }

    // Anti-spam guard blocks rapid flood
    let guard = AntiSpamGuard::default();
    for _ in 0..8 {
        guard.check("u1").unwrap();
    }
    assert!(matches!(guard.check("u1"), Err(VexoraError::RateLimited)));
}

#[tokio::test]
async fn test_remaining_games_casino_arcade_and_social_flows() {
    let db = setup_test_db().await;
    let gm = GameManager::new();
    db.ensure_player("u1", "alice", "Alice", None).await.unwrap();
    db.ensure_player("u2", "bob", "Bob", None).await.unwrap();
    EconomyService::credit_coins(&db, "u1", 10_000, "test", None)
        .await
        .unwrap();

    // Minesweeper flag + safe click + cashout
    let mid = launch_solo_game(
        &db,
        &gm,
        GameId::Minesweeper,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        100,
        None,
    )
    .await
    .unwrap();
    let m_arc = gm.get_session(&mid).unwrap();
    {
        let mut g = m_arc.lock().await;
        let safe_idx = match &g.state {
            GameState::Minesweeper(st) => (0..20).find(|&i| !st.mines[i]).unwrap(),
            _ => unreachable!(),
        };
        handle_button(&db, &mut g, "u1", &safe_idx.to_string())
            .await
            .unwrap();
        handle_button(&db, &mut g, "u1", "cashout").await.unwrap();
        assert!(g.finished && g.settled);
    }

    // Blackjack stand / hit flow
    let bjid = launch_solo_game(
        &db,
        &gm,
        GameId::Blackjack,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        100,
        None,
    )
    .await
    .unwrap();
    let bj_arc = gm.get_session(&bjid).unwrap();
    {
        let mut g = bj_arc.lock().await;
        if !g.finished {
            handle_button(&db, &mut g, "u1", "stand").await.unwrap();
        }
        assert!(g.finished && g.settled);
    }

    // Fishing & Mining cooldowns enforced
    let fid = launch_solo_game(
        &db,
        &gm,
        GameId::Fishing,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    let f_arc = gm.get_session(&fid).unwrap();
    {
        let mut g = f_arc.lock().await;
        handle_button(&db, &mut g, "u1", "lagoon").await.unwrap();
        assert!(g.finished && g.settled);
    }
    assert!(matches!(
        launch_solo_game(
            &db,
            &gm,
            GameId::Fishing,
            PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
            0,
            None,
        )
        .await,
        Err(VexoraError::CooldownActive { .. })
    ));

    let mnid = launch_solo_game(
        &db,
        &gm,
        GameId::Mining,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    let mn_arc = gm.get_session(&mnid).unwrap();
    {
        let mut g = mn_arc.lock().await;
        handle_button(&db, &mut g, "u1", "coal").await.unwrap();
        assert!(g.finished && g.settled);
    }

    // Number Guessing exact win via modal
    let nid = launch_solo_game(
        &db,
        &gm,
        GameId::NumberGuess,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    let n_arc = gm.get_session(&nid).unwrap();
    let secret_num = {
        let g = n_arc.lock().await;
        match &g.state {
            GameState::NumberGuess(st) => st.secret,
            _ => unreachable!(),
        }
    };
    {
        let mut g = n_arc.lock().await;
        handle_modal(&db, &mut g, "u1", "num", &secret_num.to_string())
            .await
            .unwrap();
        assert!(g.finished && g.settled);
    }

    // Reaction Test early click triggers false start loss
    let rid = launch_solo_game(
        &db,
        &gm,
        GameId::ReactionTest,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    let r_arc = gm.get_session(&rid).unwrap();
    {
        let mut g = r_arc.lock().await;
        handle_button(&db, &mut g, "u1", "start").await.unwrap();
        handle_button(&db, &mut g, "u1", "hit").await.unwrap();
        assert!(g.finished && g.settled);
    }

    // Coin Flip & Dice Roll PvP
    let cfid = launch_multiplayer_game(
        &db,
        &gm,
        GameId::CoinFlip,
        vec![
            PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
            PlayerInfo { user_id: "u2".into(), name: "Bob".into() },
        ],
        0,
        None,
    )
    .await
    .unwrap();
    {
        let arc = gm.get_session(&cfid).unwrap();
        let mut g = arc.lock().await;
        handle_button(&db, &mut g, "u1", "heads").await.unwrap();
        assert!(g.finished && g.settled);
    }

    let did = launch_multiplayer_game(
        &db,
        &gm,
        GameId::DiceRoll,
        vec![
            PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
            PlayerInfo { user_id: "u2".into(), name: "Bob".into() },
        ],
        0,
        None,
    )
    .await
    .unwrap();
    {
        let arc = gm.get_session(&did).unwrap();
        let mut g = arc.lock().await;
        handle_button(&db, &mut g, "u1", "duel").await.unwrap();
        handle_button(&db, &mut g, "u2", "duel").await.unwrap();
        assert!(g.finished && g.settled);
    }

    // Bingo draw loop until win
    let bid = launch_solo_game(
        &db,
        &gm,
        GameId::Bingo,
        PlayerInfo { user_id: "u1".into(), name: "Alice".into() },
        0,
        None,
    )
    .await
    .unwrap();
    {
        let arc = gm.get_session(&bid).unwrap();
        let mut g = arc.lock().await;
        for _ in 0..30 {
            if g.finished {
                break;
            }
            handle_button(&db, &mut g, "u1", "draw").await.unwrap();
        }
        assert!(g.finished && g.settled);
    }

    // Mafia night -> day phase
    let mfid = launch_multiplayer_game(
        &db,
        &gm,
        GameId::Mafia,
        vec![PlayerInfo { user_id: "u1".into(), name: "Alice".into() }],
        0,
        None,
    )
    .await
    .unwrap();
    {
        let arc = gm.get_session(&mfid).unwrap();
        let mut g = arc.lock().await;
        handle_button(&db, &mut g, "u1", "resolve_night")
            .await
            .unwrap();
        validate_v2(&render_session(&g), true).unwrap();
    }

    // Validate Help embeds across all topics in both languages
    for lang in [Lang::En, Lang::Id] {
        for topic in ["overview", "games", "economy", "leveling", "multiplayer"] {
            let resp = views::render_help(topic, lang);
            let embeds = resp.data.as_ref().unwrap().embeds.as_ref().unwrap();
            for e in embeds {
                twilight_validate::embed::embed(e).unwrap();
            }
        }
    }
}

#[tokio::test]
async fn test_ecosystem_rpg_pets_cards_and_prestige_preservation() {
    let db = setup_test_db().await;
    db.ensure_player("u1", "hero", "HeroOne", None).await.unwrap();
    EconomyService::credit_coins(&db, "u1", 25_000, "test_seed", None)
        .await
        .unwrap();

    // RPG character, combat, skill allocation
    let ch = RpgService::create_character(&db, "u1", "Astra", RpgClass::Warrior)
        .await
        .unwrap();
    assert_eq!(ch.class_id, "warrior");
    let ch2 = RpgService::allocate_skill_point(&db, "u1", "str")
        .await
        .unwrap();
    assert_eq!(ch2.strength, ch.strength + 3);

    let rpg_mgr = RpgBattleManager::new();
    let mut battle = RpgService::start_battle(&db, &rpg_mgr, "u1", RpgZone::World, false, false)
        .await
        .unwrap();
    assert!(!battle.finished);
    let mut turns = 0;
    loop {
        RpgService::take_battle_turn(&db, &mut battle, "u1", "attack")
            .await
            .unwrap();
        turns += 1;
        if battle.finished || turns > 25 {
            break;
        }
    }

    // Virtual Pets: catch, feed, train, battle
    let pet = PetService::catch_pet(&db, "u1").await.unwrap();
    let fed = PetService::feed_pet(&db, "u1", Some(pet.id)).await.unwrap();
    assert_eq!(fed.hunger, 100);
    let (trained, _) = PetService::train_pet(&db, "u1", Some(pet.id)).await.unwrap();
    assert!(trained.exp >= 35 || trained.level >= 2);
    let _report = PetService::battle(&db, "u1", "pve", None).await.unwrap();

    // Cards Gacha 10x + Pack + Album
    let (pulls, cost, _pity) = CardService::pull_gacha(&db, "u1", "standard", 10)
        .await
        .unwrap();
    assert_eq!(pulls.len(), 10);
    assert_eq!(cost, 1350);
    let pack = CardService::open_card_pack(&db, "u1").await.unwrap();
    assert_eq!(pack.len(), 3);
    let album = CardService::album_stats(&db, "u1").await.unwrap();
    assert!(album.unique_owned >= 1);

    // Prestige validation (< Lv 15 fails; Lv 16 unconfirmed fails; Lv 16 confirmed preserves all assets)
    assert!(PrestigeService::perform_prestige(&db, "u1", true).await.is_err());
    sqlx::query("UPDATE players SET level = 16, xp = 123 WHERE user_id = 'u1'")
        .execute(&db.pool)
        .await
        .unwrap();
    assert!(PrestigeService::perform_prestige(&db, "u1", false).await.is_err());

    let wallet_before = db.get_player("u1").await.unwrap().wallet;
    let ph = PrestigeService::perform_prestige(&db, "u1", true)
        .await
        .unwrap();
    assert_eq!(ph.prestige_level, 1);

    let after = db.get_player("u1").await.unwrap();
    assert_eq!(after.level, 1);
    assert_eq!(after.xp, 0);
    assert_eq!(after.prestige_level, 1);
    assert_eq!(after.wallet, wallet_before + ph.bonus_coins);
    assert!(RpgService::get_character(&db, "u1").await.unwrap().is_some());
    assert!(!PetService::list_pets(&db, "u1").await.unwrap().is_empty());
    assert!(!CardService::list_cards(&db, "u1").await.unwrap().is_empty());
}

#[tokio::test]
async fn test_concurrent_marketplace_buy_prevents_double_purchase() {
    let db = setup_test_db().await;
    db.ensure_player("seller", "seller", "Seller", None).await.unwrap();
    db.ensure_player("buyer1", "buyer1", "Buyer1", None).await.unwrap();
    db.ensure_player("buyer2", "buyer2", "Buyer2", None).await.unwrap();
    EconomyService::credit_coins(&db, "seller", 2_000, "seed", None).await.unwrap();
    EconomyService::credit_coins(&db, "buyer1", 5_000, "seed", None).await.unwrap();
    EconomyService::credit_coins(&db, "buyer2", 5_000, "seed", None).await.unwrap();

    EconomyService::buy_item(&db, "seller", "rod_carbon", 1).await.unwrap();
    let listing = MarketplaceService::create_listing(&db, "seller", "item", "rod_carbon", 1000)
        .await
        .unwrap();

    let (r1, r2) = tokio::join!(
        MarketplaceService::buy_listing(&db, "buyer1", listing.id),
        MarketplaceService::buy_listing(&db, "buyer2", listing.id)
    );
    let ok_count = usize::from(r1.is_ok()) + usize::from(r2.is_ok());
    assert_eq!(ok_count, 1, "Only ONE concurrent buyer may succeed!");

    let seller_after = db.get_player("seller").await.unwrap();
    assert!(seller_after.wallet > 2_000);
}

#[tokio::test]
async fn test_quests_battlepass_and_expired_event_protection() {
    let db = setup_test_db().await;
    db.ensure_player("q1", "quester", "Quester", None).await.unwrap();
    EconomyService::credit_coins(&db, "q1", 3_000, "seed", None).await.unwrap();

    QuestService::advance(&db, "q1", "d_play_3", 3).await.unwrap();
    let (c1, coins1, _, _) = QuestService::claim_all_completed(&db, "q1").await.unwrap();
    assert_eq!(c1, 1);
    assert!(coins1 > 0);
    // Double-claim blocked!
    let double_quest = QuestService::claim_all_completed(&db, "q1").await;
    assert!(matches!(double_quest, Err(VexoraError::Validation(_))));

    // Battle Pass anti-double-claim
    BattlePassService::add_exp(&db, "q1", 400).await.unwrap();
    let (bp1, bcoins1, _) = BattlePassService::claim_all_rewards(&db, "q1").await.unwrap();
    assert!(bp1 >= 1 && bcoins1 > 0);
    let double_bp = BattlePassService::claim_all_rewards(&db, "q1").await;
    assert!(matches!(double_bp, Err(VexoraError::Validation(_))));

    // Expired event cannot grant rewards
    sqlx::query("UPDATE seasonal_events SET ends_at = ?")
        .bind(now_unix() - 60)
        .execute(&db.pool)
        .await
        .unwrap();
    assert!(EventService::attack_event_boss(&db, "q1").await.is_err());
    assert!(EventService::buy_event_item(&db, "q1", "ev_coins_500").await.is_err());
}

#[tokio::test]
async fn test_guild_leave_and_tournament_cancel_refund() {
    let db = setup_test_db().await;
    db.ensure_player("g1", "master", "Master", None).await.unwrap();
    db.ensure_player("g2", "member", "Member", None).await.unwrap();
    EconomyService::credit_coins(&db, "g1", 3_000, "seed", None).await.unwrap();
    EconomyService::credit_coins(&db, "g2", 3_000, "seed", None).await.unwrap();

    GuildService::create_guild(&db, "g1", "Nusa Guild", "NUSA")
        .await
        .unwrap();
    GuildService::join_guild(&db, "g2", "NUSA").await.unwrap();
    let msg = GuildService::leave_guild(&db, "g1").await.unwrap();
    assert!(msg.contains("Master") || msg.contains("Guild"));
    // Member should now be Guild Master
    let (_, m2) = GuildService::require_user_guild(&db, "g2").await.unwrap();
    assert_eq!(m2.role, "master");

    // Tournament join + cancel refund
    let t = TournamentService::create_tournament(
        &db,
        "g1",
        "VEXORA Open",
        GameId::TicTacToe,
        "single_elim",
        8,
        250,
        1000,
        "Standard",
    )
    .await
    .unwrap();
    let g1_before = db.get_player("g1").await.unwrap().wallet;
    let g2_before = db.get_player("g2").await.unwrap().wallet;
    TournamentService::join_tournament(&db, t.id, "g1").await.unwrap();
    TournamentService::join_tournament(&db, t.id, "g2").await.unwrap();
    let refunds = TournamentService::cancel_tournament(&db, t.id, "g1")
        .await
        .unwrap();
    assert_eq!(refunds, 2);
    assert_eq!(db.get_player("g1").await.unwrap().wallet, g1_before);
    assert_eq!(db.get_player("g2").await.unwrap().wallet, g2_before);
}

#[tokio::test]
async fn test_guild_admin_kick_role_announce_permissions() {
    let db = setup_test_db().await;
    for (id, name) in [("a1", "Master"), ("a2", "Officer"), ("a3", "Member")] {
        db.ensure_player(id, id, name, None).await.unwrap();
        EconomyService::credit_coins(&db, id, 2_000, "seed", None)
            .await
            .unwrap();
    }
    GuildService::create_guild(&db, "a1", "Admin Guild", "ADM")
        .await
        .unwrap();
    GuildService::join_guild(&db, "a2", "ADM").await.unwrap();
    GuildService::join_guild(&db, "a3", "ADM").await.unwrap();

    // A plain member cannot kick anyone or set roles.
    assert!(matches!(
        GuildService::kick_member(&db, "a3", "a2").await,
        Err(VexoraError::UnauthorizedAction)
    ));
    assert!(matches!(
        GuildService::set_member_role(&db, "a2", "a3", GuildRole::Officer).await,
        Err(VexoraError::UnauthorizedAction)
    ));

    // Master promotes a2 to officer, who can then kick a3.
    GuildService::set_member_role(&db, "a1", "a2", GuildRole::Officer)
        .await
        .unwrap();
    let (_, a2_mem) = GuildService::require_user_guild(&db, "a2").await.unwrap();
    assert_eq!(a2_mem.role, "officer");
    GuildService::kick_member(&db, "a2", "a3").await.unwrap();
    assert!(GuildService::get_user_guild(&db, "a3").await.unwrap().is_none());

    // Officer may not promote; only Co-Leader can and never to master.
    assert!(matches!(
        GuildService::set_member_role(&db, "a2", "a2", GuildRole::CoLeader).await,
        Err(VexoraError::UnauthorizedAction)
    ));

    let g = GuildService::set_announcement(&db, "a2", "Raid malam ini!")
        .await
        .unwrap();
    assert_eq!(g.announcement.as_deref(), Some("Raid malam ini!"));
    assert!(matches!(
        GuildService::set_announcement(&db, "a3", "nope").await,
        Err(VexoraError::NotFound(_)) | Err(VexoraError::UnauthorizedAction)
    ));
}

#[tokio::test]
async fn test_card_pvp_duel_flow_and_idempotency() {
    let db = setup_test_db().await;
    db.ensure_player("d1", "challenger", "Challenger", None)
        .await
        .unwrap();
    db.ensure_player("d2", "opponent", "Opponent", None)
        .await
        .unwrap();

    for (user, card) in [("d1", "c_recruit"), ("d2", "u_blade")] {
        let def = vexora_bot::cards::CARD_CATALOG
            .iter()
            .find(|c| c.id == card)
            .unwrap();
        sqlx::query(
            "INSERT INTO user_cards (user_id, card_id, series, name, rarity, attack, defense, ability, level, copies, acquired_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, 1, ?)",
        )
        .bind(user)
        .bind(def.id)
        .bind(def.series)
        .bind(def.name)
        .bind(def.rarity.as_str())
        .bind(def.attack)
        .bind(def.defense)
        .bind(def.ability)
        .bind(now_unix())
        .execute(&db.pool)
        .await
        .unwrap();
    }

    assert!(matches!(
        CardService::create_duel(&db, "d1", "d1", "c_recruit").await,
        Err(VexoraError::Validation(_))
    ));
    let duel = CardService::create_duel(&db, "d1", "d2", "c_recruit")
        .await
        .unwrap();
    assert!(matches!(
        CardService::create_duel(&db, "d1", "d2", "c_recruit").await,
        Err(VexoraError::Validation(_))
    ));
    assert!(matches!(
        CardService::accept_duel(&db, "d1", duel.id, "c_recruit").await,
        Err(VexoraError::UnauthorizedAction)
    ));

    let d2_before = db.get_player("d2").await.unwrap().wallet;
    let settled = CardService::accept_duel(&db, "d2", duel.id, "u_blade")
        .await
        .unwrap();
    assert_eq!(settled.status, "completed");
    assert!(settled.winner_id.is_some());
    // Second accept must not pay out twice.
    assert!(CardService::accept_duel(&db, "d2", duel.id, "u_blade").await.is_err());
    let d2_after = db.get_player("d2").await.unwrap().wallet;
    assert!(d2_after >= d2_before);

    // Declined duel cannot be accepted afterwards.
    let duel2 = CardService::create_duel(&db, "d1", "d2", "c_recruit")
        .await
        .unwrap();
    CardService::decline_duel(&db, "d2", duel2.id).await.unwrap();
    assert!(CardService::accept_duel(&db, "d2", duel2.id, "u_blade").await.is_err());
}

#[tokio::test]
async fn test_tournament_report_requires_opponent_confirmation() {
    let db = setup_test_db().await;
    for id in ["t1", "t2"] {
        db.ensure_player(id, id, id, None).await.unwrap();
        EconomyService::credit_coins(&db, id, 2_000, "seed", None)
            .await
            .unwrap();
    }
    let t = TournamentService::create_tournament(
        &db, "t1", "Confirm Cup", GameId::TicTacToe, "single_elim", 4, 0, 500, "Rules",
    )
    .await
    .unwrap();
    TournamentService::join_tournament(&db, t.id, "t1").await.unwrap();
    TournamentService::join_tournament(&db, t.id, "t2").await.unwrap();
    let matches = TournamentService::start_tournament(&db, t.id).await.unwrap();
    let m = matches
        .iter()
        .find(|m| m.player1_id.is_some() && m.player2_id.is_some())
        .unwrap()
        .clone();
    let p1 = m.player1_id.clone().unwrap();
    let p2 = m.player2_id.clone().unwrap();

    // Reporting alone must not change standings or complete the match.
    TournamentService::submit_match_report(&db, m.id, &p1, &p1, "3-1")
        .await
        .unwrap();
    let after_report = TournamentService::get_match(&db, m.id).await.unwrap();
    assert_eq!(after_report.status, "ready");
    assert_eq!(after_report.report_status, "pending");
    let players = TournamentService::list_players(&db, t.id).await.unwrap();
    assert_eq!(players.iter().map(|p| p.points).sum::<i64>(), 0);

    // Reporter cannot confirm their own report.
    assert!(matches!(
        TournamentService::confirm_match_report(&db, m.id, &p1).await,
        Err(VexoraError::UnauthorizedAction)
    ));

    TournamentService::confirm_match_report(&db, m.id, &p2)
        .await
        .unwrap();
    let done = TournamentService::get_match(&db, m.id).await.unwrap();
    assert_eq!(done.status, "completed");
    assert_eq!(done.winner_id.as_deref(), Some(p1.as_str()));

    // Second confirmation is rejected (idempotent guard).
    assert!(TournamentService::confirm_match_report(&db, m.id, &p2).await.is_err());
}

#[tokio::test]
async fn test_server_multipliers_and_reminder_outbox() {
    let db = setup_test_db().await;
    db.ensure_player("m1", "multi", "Multi", None).await.unwrap();

    // Default (no guild) multipliers.
    assert_eq!(db.server_reward_multipliers(None).await, (1.0, 1.0));
    assert_eq!(db.server_reward_multipliers(Some("unknown")).await, (1.0, 1.0));

    db.update_server_settings("guild1", true, None, true, 2.0, 1.5, 500)
        .await
        .unwrap();
    assert_eq!(db.server_reward_multipliers(Some("guild1")).await, (2.0, 1.5));

    // Outbox dedupe, claiming, and sent transitions.
    assert!(
        db.enqueue_notification("m1", Some("guild1"), "daily", "dm", "daily:m1:2026-01-01", "hi")
            .await
            .unwrap()
    );
    assert!(
        !db.enqueue_notification("m1", Some("guild1"), "daily", "dm", "daily:m1:2026-01-01", "hi")
            .await
            .unwrap()
    );
    let claimed = db.claim_due_notifications(10).await.unwrap();
    assert_eq!(claimed.len(), 1);
    db.mark_notification_sent(claimed[0].id).await.unwrap();
    assert!(db.claim_due_notifications(10).await.unwrap().is_empty());

    // Reminder preferences default and update.
    let prefs = db.get_or_create_reminder_prefs("m1").await.unwrap();
    assert_eq!(prefs.dm_enabled, 0);
    let prefs = db
        .update_reminder_prefs("m1", Some(true), Some(false), None, None)
        .await
        .unwrap();
    assert_eq!(prefs.dm_enabled, 1);
    assert_eq!(prefs.notify_daily, 0);

    // Server reminder channel setting.
    let settings = db
        .set_server_reminder_channel("guild1", true, Some("123"))
        .await
        .unwrap();
    assert_eq!(settings.reminder_enabled, 1);
    assert_eq!(settings.reminder_channel_id.as_deref(), Some("123"));
}

#[tokio::test]
async fn test_axum_backend_auth_security_and_public_api() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let db = setup_test_db().await;
    db.ensure_player("admin1", "admin", "AdminUser", None)
        .await
        .unwrap();
    db.ensure_player("user1", "player", "NormalUser", None)
        .await
        .unwrap();

    let mut admin_ids = HashSet::new();
    admin_ids.insert("admin1".to_string());
    let secret = b"test-secret-key-at-least-32-bytes-long!".to_vec();

    let state = AppState {
        db,
        cache: CacheService::connect(None).await,
        http_client: reqwest::Client::new(),
        discord_http: None,
        proof_channel_guild_id: None,
        session_secret: Arc::new(secret.clone()),
        discord_client_id: Some("12345".into()),
        discord_client_secret: None,
        discord_redirect_uri: "https://api.vexora.example/api/auth/callback".into(),
        frontend_url: "https://vexora.vercel.app".into(),
        cors_origins: Arc::new(vec![
            "http://localhost:3000".into(),
            "https://vexora.vercel.app".into(),
        ]),
        admin_ids: Arc::new(admin_ids),
        backup_webhook_url: None,
        dev_auth_enabled: false,
        started_at: Instant::now(),
        rate_limits: Arc::new(DashMap::new()),
    };

    let st = state.clone();
    // Verify oauth_accounts upsert matches exact schema (display_name, avatar_url)
    sqlx::query(
        r#"
        INSERT INTO oauth_accounts (user_id, username, display_name, avatar_url, guilds_json, expires_at, updated_at)
        VALUES (?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(user_id) DO UPDATE SET
            username = excluded.username,
            display_name = excluded.display_name,
            avatar_url = excluded.avatar_url,
            guilds_json = excluded.guilds_json,
            expires_at = excluded.expires_at,
            updated_at = excluded.updated_at
        "#,
    )
    .bind("user1")
    .bind("player")
    .bind("NormalUser")
    .bind(Some("https://cdn.discordapp.com/embed/avatars/1.png"))
    .bind("[]")
    .bind(now_unix() + 3600)
    .bind(now_unix())
    .execute(&st.db.pool)
    .await
    .unwrap();

    assert!(state.cookie_attrs().contains("SameSite=None"));
    let mut app = backend::build_router(state);

    async fn call_app(
        app: &mut axum::Router,
        req: Request<Body>,
    ) -> (StatusCode, serde_json::Value) {
        std::future::poll_fn(|cx| {
            <axum::Router as Service<Request<Body>>>::poll_ready(app, cx)
        })
        .await
        .unwrap();
        let resp = <axum::Router as Service<Request<Body>>>::call(app, req)
            .await
            .unwrap();
        let status = resp.status();
        let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
        let val = serde_json::from_slice(&bytes).unwrap_or_default();
        (status, val)
    }

    // Root & Public endpoints work without auth
    let (st_root, root_json) = call_app(
        &mut app,
        Request::builder().uri("/").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(st_root, StatusCode::OK);
    assert_eq!(root_json["service"], "VEXORA API");

    std::future::poll_fn(|cx| {
        <axum::Router as Service<Request<Body>>>::poll_ready(&mut app, cx)
    })
    .await
    .unwrap();
    let cors_resp = <axum::Router as Service<Request<Body>>>::call(
        &mut app,
        Request::builder()
            .uri("/api/public/stats")
            .header(header::ORIGIN, "https://vxora.my.id")
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(cors_resp.status(), StatusCode::OK);
    assert_eq!(
        cors_resp
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("https://vxora.my.id")
    );
    let cors_bytes = to_bytes(cors_resp.into_body(), 1024 * 1024).await.unwrap();
    let stats_json: serde_json::Value = serde_json::from_slice(&cors_bytes).unwrap();
    assert_eq!(stats_json["total_players"], 2);

    // Public support & QRIS asset endpoints work without auth
    let (st_sup, sup_json) = call_app(
        &mut app,
        Request::builder().uri("/api/public/support").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(st_sup, StatusCode::OK);
    assert_eq!(sup_json["merchant"], "FAHPS");
    assert_eq!(sup_json["nmid"], "ID1026576996890");
    assert_eq!(sup_json["qris_path"], "/assets/qris.png");

    std::future::poll_fn(|cx| {
        <axum::Router as Service<Request<Body>>>::poll_ready(&mut app, cx)
    })
    .await
    .unwrap();
    let qris_resp = <axum::Router as Service<Request<Body>>>::call(
        &mut app,
        Request::builder().uri("/assets/qris.png").body(Body::empty()).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(qris_resp.status(), StatusCode::OK);
    assert_eq!(
        qris_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("image/png")
    );
    let qris_bytes = to_bytes(qris_resp.into_body(), 1024 * 1024).await.unwrap();
    assert_eq!(qris_bytes.len(), views::QRIS_PNG.len());

    // Protected route rejects unauthenticated access with 401
    let (st_unauth, _) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/me/overview")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st_unauth, StatusCode::UNAUTHORIZED);

    // Non-admin user gets 200 on /api/me/overview and 403 on /api/admin/overview
    let user_token = sign_session(
        &secret,
        &SessionUser {
            user_id: "user1".into(),
            username: "player".into(),
            display_name: "NormalUser".into(),
            avatar: None,
            exp: now_unix() + 3600,
        },
    )
    .unwrap();

    let (st_me, _) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/me/overview")
            .header(header::AUTHORIZATION, format!("Bearer {user_token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st_me, StatusCode::OK);

    let (st_adm_forbid, _) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/admin/overview")
            .header(header::AUTHORIZATION, format!("Bearer {user_token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st_adm_forbid, StatusCode::FORBIDDEN);

    // Admin user succeeds on /api/admin/overview
    let admin_token = sign_session(
        &secret,
        &SessionUser {
            user_id: "admin1".into(),
            username: "admin".into(),
            display_name: "AdminUser".into(),
            avatar: None,
            exp: now_unix() + 3600,
        },
    )
    .unwrap();
    let (st_adm_ok, _) = call_app(
        &mut app,
        Request::builder()
            .uri("/api/admin/overview")
            .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(st_adm_ok, StatusCode::OK);
}

fn collect_custom_ids(val: &serde_json::Value, out: &mut Vec<String>) {
    match val {
        serde_json::Value::Array(arr) => {
            for item in arr {
                collect_custom_ids(item, out);
            }
        }
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(cid)) = map.get("custom_id") {
                out.push(cid.clone());
            }
            for v in map.values() {
                collect_custom_ids(v, out);
            }
        }
        _ => {}
    }
}

fn assert_unique_v2(label: &str, comps: &[twilight_model::channel::message::component::Component]) {
    validate_v2(comps, true).unwrap_or_else(|e| panic!("V2 validation failed in {label}: {e}"));
    let val = serde_json::to_value(comps).unwrap();
    let mut ids = Vec::new();
    collect_custom_ids(&val, &mut ids);
    let mut seen = HashSet::new();
    for id in &ids {
        assert!(
            seen.insert(id.clone()),
            "Duplicate custom_id `{id}` detected in view `{label}`! All ids: {ids:?}"
        );
    }
}

#[tokio::test]
async fn test_no_duplicate_custom_ids_across_all_views_and_games() {
    let db = setup_test_db().await;
    db.ensure_player("v1", "tester", "Tester", None).await.unwrap();
    EconomyService::credit_coins(&db, "v1", 5_000, "seed", None)
        .await
        .unwrap();
    let player = db.get_player("v1").await.unwrap();

    // Base Views (including boundary states: total_pages=1, empty inventory, empty achievements)
    assert_unique_v2("main_menu", &views::render_main_menu_v2(&player, Lang::En));
    assert_unique_v2("lang_card", &views::render_lang_v2(Lang::En, false));
    assert_unique_v2("games_launcher", &views::render_games_launcher_v2(None, Lang::En));
    assert_unique_v2(
        "profile_card",
        &views::render_profile_card_v2(&player, Some(1), &[], true, None, Lang::En),
    );
    assert_unique_v2(
        "leaderboard_single_page",
        &views::render_leaderboard_v2(LeaderboardCategory::Richest, &[], 0, 1, None, Lang::En),
    );
    assert_unique_v2(
        "leaderboard_multi_page",
        &views::render_leaderboard_v2(LeaderboardCategory::MostWins, &[], 1, 3, Some(5), Lang::En),
    );
    assert_unique_v2("balance", &views::render_balance_v2(&player, 0, 0, 0, None, Lang::En));
    assert_unique_v2("shop_none", &views::render_shop_v2(&player, None, None, Lang::En));
    assert_unique_v2(
        "shop_selected",
        &views::render_shop_v2(&player, Some("rod_carbon"), None, Lang::En),
    );
    assert_unique_v2("inventory_empty", &views::render_inventory_v2(&player, &[], None, Lang::En));
    assert_unique_v2("stats_empty", &views::render_stats_v2(&player, &[], None, Lang::En));
    let achs = LevelingService::get_achievement_statuses(&db, "v1")
        .await
        .unwrap();
    assert_unique_v2("achievements_p0", &views::render_achievements_v2(&achs, 0, None, Lang::En));
    assert_unique_v2("mp_hub", &views::render_multiplayer_hub_v2(None, Lang::En));
    assert_unique_v2(
        "support_qris",
        &views::render_support_v2("https://discord.gg/Nu4a9ytera", "https://vxora.my.id/support", Lang::En),
    );
    assert_eq!(views::support_qris_attachment().filename, "qris.png");
    assert_eq!(views::support_paypal_attachment().filename, "paypal.png");

    // Ecosystem Views
    let ch = RpgService::create_character(&db, "v1", "Aegis", RpgClass::Paladin)
        .await
        .unwrap();
    let rpg_stats = RpgService::computed_stats(&db, &ch).await.unwrap();
    let equips = RpgService::get_equipment(&db, "v1").await.unwrap();
    let rpg_inv = RpgService::get_inventory(&db, "v1").await.unwrap();
    assert_unique_v2("rpg_profile", &ecosystem_views::render_rpg_profile_v2(&ch, &rpg_stats, None, Lang::En));
    assert_unique_v2("rpg_equip", &ecosystem_views::render_rpg_equipment_v2(&ch, &equips, &rpg_inv, None, Lang::En));
    assert_unique_v2("rpg_skills", &ecosystem_views::render_rpg_skills_v2(&ch, None, Lang::En));

    let mgr = RpgBattleManager::new();
    let battle = RpgService::start_battle(&db, &mgr, "v1", RpgZone::World, false, false)
        .await
        .unwrap();
    assert_unique_v2("rpg_battle", &ecosystem_views::render_rpg_battle_v2(&battle, Lang::En));

    let pet = PetService::catch_pet(&db, "v1").await.unwrap();
    let pets = PetService::list_pets(&db, "v1").await.unwrap();
    assert_unique_v2("pet_profile", &ecosystem_views::render_pet_profile_v2(Some(&pet), &pets, None, Lang::En));

    let cards = CardService::list_cards(&db, "v1").await.unwrap();
    let album = CardService::album_stats(&db, "v1").await.unwrap();
    assert_unique_v2("cards_v2", &ecosystem_views::render_cards_v2(&cards, &album, None, None, Lang::En));

    assert_unique_v2("guild_none", &ecosystem_views::render_guild_v2(None, &[], &[], None, Lang::En));
    let quests = QuestService::ensure_user_quests(&db, "v1").await.unwrap();
    assert_unique_v2("quests", &ecosystem_views::render_quests_v2(&quests, "all", None, Lang::En));
    let bp = BattlePassService::get_or_create(&db, "v1").await.unwrap();
    assert_unique_v2("battlepass", &ecosystem_views::render_battlepass_v2(&bp, None, Lang::En));
    let ev = EventService::get_active_event(&db).await.unwrap();
    assert_unique_v2("event", &ecosystem_views::render_event_v2(ev.as_ref(), None, &[], None, Lang::En));
    assert_unique_v2("prestige", &ecosystem_views::render_prestige_v2(&player, &[], &[], None, Lang::En));
    assert_unique_v2("marketplace", &ecosystem_views::render_marketplace_v2(&[], &[], &player, None, Lang::En));

    // All 21 Games initial renders must have zero duplicate custom_ids
    let gm = GameManager::new();
    for g in GameId::ALL {
        let sid = launch_solo_game(
            &db,
            &gm,
            g,
            PlayerInfo { user_id: "v1".into(), name: "Tester".into() },
            0,
            None,
        )
        .await
        .unwrap();
        let arc = gm.get_session(&sid).unwrap();
        let guard = arc.lock().await;
        assert_unique_v2(g.as_str(), &render_session(&guard));
    }

    assert_eq!(vexora_bot::games::arcade::GATHERING_COOLDOWN_SECS, 420);
    assert_eq!(vexora_bot::utils::format_duration(420), "7 menit");
    assert_eq!(vexora_bot::utils::format_duration(12), "12 detik");
    assert_eq!(format_duration_lang(420, Lang::En), "7 minutes");
    assert_eq!(format_duration_lang(12, Lang::En), "12 seconds");
    assert_eq!(format_duration_lang(420, Lang::Id), "7 menit");
}

#[tokio::test]
async fn test_user_language_default_english_and_switch_persists() {
    let db = setup_test_db().await;
    let cache = CacheService::connect(None).await;
    db.ensure_player("l1", "languser", "LangUser", None)
        .await
        .unwrap();

    // Default must be English (En)
    assert_eq!(db.get_user_language_cached(&cache, "l1").await, Lang::En);

    // Switch to Indonesian and verify persistence across cache & DB
    db.set_user_language(&cache, "l1", Lang::Id).await.unwrap();
    assert_eq!(db.get_user_language("l1").await, Lang::Id);
    assert_eq!(db.get_user_language_cached(&cache, "l1").await, Lang::Id);

    // Fresh cache should load Indonesian from DB, then switch back to English
    let fresh_cache = CacheService::connect(None).await;
    assert_eq!(db.get_user_language_cached(&fresh_cache, "l1").await, Lang::Id);
    db.set_user_language(&fresh_cache, "l1", Lang::En)
        .await
        .unwrap();
    assert_eq!(db.get_user_language("l1").await, Lang::En);
}

#[tokio::test]
async fn test_weekly_database_json_backup_export() {
    let db = setup_test_db().await;
    db.ensure_player("b1", "backup_user", "BackupTester", None)
        .await
        .unwrap();
    EconomyService::credit_coins(&db, "b1", 1234, "seed", None)
        .await
        .unwrap();

    let summary = vexora_bot::systems::backup::export_database_json(&db)
        .await
        .unwrap();
    assert!(summary.total_tables >= 20);
    assert!(summary.total_rows >= 3);
    assert!(summary.file_name.ends_with(".json"));

    let parsed: serde_json::Value = serde_json::from_slice(&summary.file_bytes).unwrap();
    assert_eq!(parsed["brand"], "VEXORA");
    assert_eq!(parsed["tables"]["players"][0]["user_id"], "b1");
    assert_eq!(parsed["tables"]["players"][0]["wallet"], 1734);

    let (ct, body) = vexora_bot::systems::backup::build_discord_webhook_multipart(&summary);
    assert!(ct.starts_with("multipart/form-data; boundary="));
    let body_str = String::from_utf8_lossy(&body);
    assert!(body_str.contains("vexora_database_backup_"));
    assert!(body_str.contains("payload_json"));
}

#[test]
fn test_vote_and_premium_views_are_valid_v2() {
    for lang in [Lang::En, Lang::Id] {
        validate_v2(&ecosystem_views::render_vote_v2(None, Some("notice"), lang), true).unwrap();
        validate_v2(&ecosystem_views::render_premium_tiers_v2(None, lang), true).unwrap();
    }
    let cmds = build_commands();
    for name in ["vote", "premium"] {
        assert!(cmds.iter().any(|c| c.name == name), "Missing command /{name}");
    }
}

#[test]
fn test_topgg_and_discord_auth_headers_are_distinct() {
    // Regression: the Discord guild counter must use "Bot <token>", never the top.gg Bearer token.
    let discord = vexora_bot::premium::topgg::discord_auth_header("discord_bot_token");
    let topgg = vexora_bot::premium::topgg::topgg_auth_header("top_app_token");
    assert_eq!(discord, "Bot discord_bot_token");
    assert_eq!(topgg, "Bearer top_app_token");
    assert!(discord.starts_with("Bot "));
    assert!(topgg.starts_with("Bearer "));
    assert!(!discord.contains("top_app_"));
    assert!(!topgg.starts_with("Bot "));
}

#[tokio::test]
async fn test_premium_purchase_approval_grants_entitlement() {
    let db = setup_test_db().await;
    db.ensure_player("prem_user", "prem", "Premium User", None).await.unwrap();

    let purchase = vexora_bot::premium::PremiumService::create_purchase(
        &db,
        "prem_user",
        vexora_bot::premium::PremiumTier::Pro,
    )
    .await
    .unwrap();
    assert_eq!(purchase.status, "pending_payment");
    assert_eq!(purchase.amount_usd_cents, 500);

    let dup = vexora_bot::premium::PremiumService::create_purchase(
        &db,
        "prem_user",
        vexora_bot::premium::PremiumTier::Pro,
    )
    .await;
    assert!(dup.is_err(), "duplicate open invoice for the same tier must be rejected");

    let submitted = vexora_bot::premium::PremiumService::submit_proof(
        &db,
        purchase.id,
        "prem_user",
        "QRIS-REF-123",
    )
    .await
    .unwrap();
    assert_eq!(submitted.status, "submitted");

    let approved = vexora_bot::premium::PremiumService::approve_purchase(&db, purchase.id, "admin_1")
        .await
        .unwrap();
    assert_eq!(approved.status, "approved");

    let twice = vexora_bot::premium::PremiumService::approve_purchase(&db, purchase.id, "admin_1").await;
    assert!(twice.is_err(), "approving twice must be rejected");

    let active = vexora_bot::premium::PremiumService::active_tier(&db, "prem_user").await;
    assert_eq!(active.map(|t| t.tier), Some("pro"));

    let (xp_mult, coin_mult) =
        vexora_bot::premium::PremiumService::reward_multipliers(&db, "prem_user").await;
    assert!((xp_mult - 1.25).abs() < f64::EPSILON);
    assert!((coin_mult - 1.25).abs() < f64::EPSILON);
    assert_eq!(
        vexora_bot::premium::PremiumService::daily_bonus(&db, "prem_user").await,
        1_500
    );
}

#[tokio::test]
async fn test_topgg_vote_bonus_and_cooldown() {
    let db = setup_test_db().await;
    db.ensure_player("vote_user", "voter", "Voter", None).await.unwrap();

    let granted = vexora_bot::premium::PremiumService::handle_topgg_vote(&db, "vote_user")
        .await
        .unwrap();
    let ent = granted.expect("first vote should grant Basic premium");
    assert_eq!(ent.tier, "basic");
    assert_eq!(ent.source, "vote");
    assert!(ent.expires_at - ent.starts_at <= vexora_bot::premium::VOTE_BONUS_SECS);

    let again = vexora_bot::premium::PremiumService::handle_topgg_vote(&db, "vote_user")
        .await
        .unwrap();
    assert!(again.is_none(), "second vote inside cooldown must not grant premium");
}

#[tokio::test]
async fn test_premium_daily_bonus_applies_to_claim() {
    let db = setup_test_db().await;
    db.ensure_player("daily_prem", "dp", "Daily Premium", None).await.unwrap();

    let base = EconomyService::claim_daily(&db, "daily_prem").await.unwrap();
    let base_reward = base.amount_delta;

    vexora_bot::premium::PremiumService::grant_tier(
        &db,
        "daily_prem",
        vexora_bot::premium::PremiumTier::Elite,
        "admin_gift",
        vexora_bot::premium::PREMIUM_PERIOD_SECS,
    )
    .await
    .unwrap();

    sqlx::query("DELETE FROM cooldowns WHERE user_id = ? AND action_key = 'daily'")
        .bind("daily_prem")
        .execute(&db.pool)
        .await
        .unwrap();
    let boosted = EconomyService::claim_daily(&db, "daily_prem").await.unwrap();
    assert_eq!(boosted.amount_delta - base_reward, 3_000);
}

#[tokio::test]
async fn test_premium_qris_channel_routing_and_admin_subcommands() {
    assert_eq!(
        vexora_bot::premium::DEFAULT_PROOF_CHANNEL_ID,
        "1577309391462334514"
    );
    let url_with_guild = vexora_bot::premium::proof_channel_url(Some("999888777"));
    assert_eq!(
        url_with_guild,
        format!(
            "https://discord.com/channels/999888777/{}",
            vexora_bot::premium::proof_channel_id()
        )
    );

    let cmds = build_commands();
    let prem = cmds.iter().find(|c| c.name == "premium").unwrap();
    let sub_names: Vec<&str> = prem.options.iter().map(|o| o.name.as_str()).collect();
    for expected in ["status", "tiers", "buy", "invoices", "grant", "approve", "reject", "pending"] {
        assert!(sub_names.contains(&expected), "Missing /premium {expected}");
    }

    let db = setup_test_db().await;
    db.ensure_player("qris_buyer", "qb", "QRIS Buyer", None).await.unwrap();
    let purchase = vexora_bot::premium::PremiumService::create_purchase(
        &db,
        "qris_buyer",
        vexora_bot::premium::PremiumTier::Basic,
    )
    .await
    .unwrap();

    for lang in [Lang::En, Lang::Id] {
        validate_v2(
            &ecosystem_views::render_premium_buy_v2(
                &purchase,
                "⭐ Basic",
                &url_with_guild,
                lang,
            ),
            true,
        )
        .unwrap();
        validate_v2(
            &ecosystem_views::render_premium_pending_v2(std::slice::from_ref(&purchase), lang),
            true,
        )
        .unwrap();
    }
    validate_v2(
        &vexora_bot::notifications::render_premium_invoice_notice_v2(&purchase, None),
        true,
    )
    .unwrap();
    validate_v2(
        &vexora_bot::notifications::render_premium_invoice_notice_with_image_v2(
            &purchase,
            None,
            Some("bukti-tf-1.png"),
        ),
        true,
    )
    .unwrap();

    // Verify base64 PNG data URL decoding + multipart webhook body building
    let sample_data_url = "data:image/png;base64,iVBORw0KGgo=";
    let img = vexora_bot::notifications::decode_proof_image_data_url(
        sample_data_url,
        purchase.id,
        1024 * 1024,
    )
    .unwrap();
    assert_eq!(img.filename, format!("bukti-tf-{}.png", purchase.id));
    assert_eq!(img.content_type, "image/png");
    assert_eq!(&img.bytes[..4], b"\x89PNG");

    let (ct, body) = vexora_bot::notifications::build_discord_webhook_file_multipart(
        &serde_json::json!({"username": "test"}),
        &img.filename,
        &img.content_type,
        &img.bytes,
    );
    assert!(ct.starts_with("multipart/form-data; boundary="));
    assert!(body.windows(img.filename.len()).any(|w| w == img.filename.as_bytes()));

    assert!(
        vexora_bot::notifications::decode_proof_image_data_url(
            "data:application/pdf;base64,JVBERi0=",
            1,
            1024,
        )
        .is_err()
    );

    // Verify PayPal invoice + Elite Permanent entitlement duration
    let pp_purchase = vexora_bot::premium::PremiumService::create_purchase_with_method(
        &db,
        "qris_buyer",
        vexora_bot::premium::PremiumTier::Elite,
        "paypal",
    )
    .await
    .unwrap();
    assert_eq!(pp_purchase.payment_method, "paypal");
    let approved_elite =
        vexora_bot::premium::PremiumService::approve_purchase(&db, pp_purchase.id, "admin1")
            .await
            .unwrap();
    assert_eq!(approved_elite.status, "approved");
    let ent = vexora_bot::premium::PremiumService::active_entitlement(&db, "qris_buyer")
        .await
        .unwrap()
        .unwrap();
    assert!(vexora_bot::premium::is_permanent_entitlement(&ent));
    let embed = vexora_bot::notifications::render_premium_invoice_embed(
        &pp_purchase,
        None,
        Some("bukti-tf-2.png"),
    );
    assert!(embed.image.is_some());

    // Verify Server-based Premium applies to every member of that guild_id
    db.ensure_player("server_member", "sm", "Server Member", None)
        .await
        .unwrap();
    let srv_purchase = vexora_bot::premium::PremiumService::create_purchase_for_server(
        &db,
        "qris_buyer",
        Some("111222333444555"),
        vexora_bot::premium::PremiumTier::Elite,
        "qris",
    )
    .await
    .unwrap();
    assert_eq!(srv_purchase.guild_id.as_deref(), Some("111222333444555"));
    vexora_bot::premium::PremiumService::approve_purchase(&db, srv_purchase.id, "admin1")
        .await
        .unwrap();

    // Another member playing inside guild 111222333444555 gets Elite multipliers & Permanent entitlement
    let srv_tier = vexora_bot::premium::PremiumService::active_tier_for(
        &db,
        Some("111222333444555"),
        Some("server_member"),
    )
    .await
    .unwrap();
    assert_eq!(srv_tier.tier, "elite");
    assert_eq!(
        vexora_bot::premium::PremiumService::reward_multipliers_for(
            &db,
            Some("111222333444555"),
            "server_member",
        )
        .await,
        (1.5, 1.5)
    );
    // Different guild gets 1.0x
    assert_eq!(
        vexora_bot::premium::PremiumService::reward_multipliers_for(
            &db,
            Some("999000111222333"),
            "server_member",
        )
        .await,
        (1.0, 1.0)
    );
    // /daily inside upgraded guild adds Elite +3,000 bonus
    let daily_srv = EconomyService::claim_daily_in_guild(
        &db,
        "server_member",
        Some("111222333444555"),
        Lang::En,
    )
    .await
    .unwrap();
    assert_eq!(daily_srv.amount_delta, 350 + 3_000);

    // Verify Indonesian QRIS admin/tax fee totals per rank
    let tiers = vexora_bot::premium::PremiumService::tiers();
    assert_eq!(tiers[0].total_idr, 34_000);
    assert_eq!(tiers[1].total_idr, 83_000);
    assert_eq!(tiers[2].total_idr, 165_000);

    // Verify submit_proof_with_server can update target guild_id on an open invoice
    let updated_inv = vexora_bot::premium::PremiumService::submit_proof_with_server(
        &db,
        srv_purchase.id,
        "qris_buyer",
        Some("555666777888999"),
        "Server ID: 555666777888999",
    );
    assert!(updated_inv.await.is_err()); // already approved above, rejected properly
}

#[tokio::test]
async fn bot_joined_guilds_cache_tracking() {
    let cache = CacheService::connect(None).await;
    cache.seed_initial_bot_guilds(vec!["200".to_string()]);

    // Startup hydration returns false (not a fresh invite)
    assert!(!cache.upsert_bot_guild(vexora_bot::cache::BotGuildInfo {
        id: "200".to_string(),
        name: "Nusa Studios".to_string(),
        icon: None,
    }));
    // Fresh invite returns true
    assert!(cache.upsert_bot_guild(vexora_bot::cache::BotGuildInfo {
        id: "100".to_string(),
        name: "Anomaly Network".to_string(),
        icon: Some("abc".to_string()),
    }));
    assert!(cache.is_bot_in_guild("100"));
    assert!(cache.is_bot_in_guild("200"));
    assert!(!cache.is_bot_in_guild("999"));

    let listed = cache.list_bot_guilds();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].name, "Anomaly Network");
    assert_eq!(listed[1].name, "Nusa Studios");

    let removed = cache.remove_bot_guild("100");
    assert_eq!(removed.as_ref().map(|g| g.name.as_str()), Some("Anomaly Network"));
    assert!(!cache.is_bot_in_guild("100"));
    assert_eq!(cache.list_bot_guilds().len(), 1);

    assert_eq!(
        vexora_bot::notifications::BOT_ACTIVITY_LOG_CHANNEL_ID,
        1577497527354265702
    );
    let join_embed = vexora_bot::notifications::render_bot_guild_event_embed(
        true,
        "100",
        "Anomaly Network",
        Some("abc"),
        Some("816943973486559304"),
        Some(120),
        2,
    );
    assert!(join_embed.title.as_deref().unwrap_or("").contains("Di-invite"));
    assert!(join_embed.thumbnail.is_some());

    let leave_embed = vexora_bot::notifications::render_bot_guild_event_embed(
        false,
        "100",
        "Anomaly Network",
        Some("abc"),
        None,
        None,
        1,
    );
    assert!(leave_embed.title.as_deref().unwrap_or("").contains("Keluar"));

    cache.replace_bot_guilds(vec![vexora_bot::cache::BotGuildInfo {
        id: "300".to_string(),
        name: "Exomoon Studios".to_string(),
        icon: None,
    }]);
    assert!(!cache.is_bot_in_guild("200"));
    assert!(cache.is_bot_in_guild("300"));
}

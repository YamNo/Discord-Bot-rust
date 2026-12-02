use crate::utils::{Lang, now_unix};
use dashmap::DashMap;
use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::sync::broadcast;
use tracing::{info, warn};

/// Ringkasan server Discord yang sudah di-join oleh bot.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotGuildInfo {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
}

/// Real-time WebSocket event broadcast across Bot and VEXORA Web Dashboard.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum RealtimeEvent {
    GameCompleted {
        game_id: String,
        user_id: String,
        outcome: String,
        coins_delta: i64,
        xp_gained: i64,
    },
    LevelUp {
        user_id: String,
        display_name: String,
        new_level: i64,
    },
    MarketUpdated {
        action: String,
        listing_id: i64,
        title: String,
        price: i64,
    },
    GuildWarUpdated {
        war_id: i64,
        challenger_score: i64,
        defender_score: i64,
    },
    TournamentUpdated {
        tournament_id: i64,
        status: String,
    },
    EventBossHit {
        event_id: i64,
        user_id: String,
        damage: i64,
        remaining_hp: i64,
    },
}

#[derive(Clone)]
pub struct CacheService {
    redis: Option<ConnectionManager>,
    local_ttl: Arc<DashMap<String, (String, i64)>>,
    csrf_states: Arc<DashMap<String, i64>>,
    user_langs: Arc<DashMap<String, Lang>>,
    bot_guilds: Arc<DashMap<String, BotGuildInfo>>,
    initial_bot_guild_ids: Arc<DashMap<String, ()>>,
    bot_guilds_synced_at: Arc<AtomicI64>,
    pub events_tx: broadcast::Sender<RealtimeEvent>,
}

impl std::fmt::Debug for CacheService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheService")
            .field("redis_connected", &self.redis.is_some())
            .finish()
    }
}

impl CacheService {
    /// Connects to Redis if `REDIS_URL` is configured & reachable; otherwise uses in-memory TTL cache.
    pub async fn connect(redis_url: Option<&str>) -> Self {
        let (events_tx, _) = broadcast::channel(256);
        let mut redis_conn = None;
        if let Some(url) = redis_url.filter(|u| !u.trim().is_empty()) {
            match redis::Client::open(url) {
                Ok(client) => match tokio::time::timeout(
                    std::time::Duration::from_millis(1200),
                    ConnectionManager::new(client),
                )
                .await
                {
                    Ok(Ok(mgr)) => {
                        info!("Redis cache connected successfully.");
                        redis_conn = Some(mgr);
                    }
                    Ok(Err(err)) => {
                        warn!(error = ?err, "Redis unreachable; falling back to in-memory TTL cache.");
                    }
                    Err(_) => {
                        warn!("Redis connection timed out (1.2s); using in-memory TTL cache.");
                    }
                },
                Err(err) => {
                    warn!(error = ?err, "Invalid REDIS_URL; falling back to in-memory TTL cache.");
                }
            }
        }
        Self {
            redis: redis_conn,
            local_ttl: Arc::new(DashMap::new()),
            csrf_states: Arc::new(DashMap::new()),
            user_langs: Arc::new(DashMap::new()),
            bot_guilds: Arc::new(DashMap::new()),
            initial_bot_guild_ids: Arc::new(DashMap::new()),
            bot_guilds_synced_at: Arc::new(AtomicI64::new(0)),
            events_tx,
        }
    }

    pub fn is_redis_active(&self) -> bool {
        self.redis.is_some()
    }

    pub fn emit(&self, event: RealtimeEvent) {
        let _ = self.events_tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<RealtimeEvent> {
        self.events_tx.subscribe()
    }

    pub async fn set_json<T: Serialize>(&self, key: &str, value: &T, ttl_secs: i64) {
        let Ok(payload) = serde_json::to_string(value) else {
            return;
        };
        let exp = now_unix() + ttl_secs.max(1);
        self.local_ttl
            .insert(key.to_string(), (payload.clone(), exp));
        if let Some(mut conn) = self.redis.clone() {
            let _: Result<(), _> = conn.set_ex(key, payload, ttl_secs.max(1) as u64).await;
        }
    }

    pub async fn get_json<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let now = now_unix();
        if let Some(entry) = self.local_ttl.get(key) {
            if entry.1 > now {
                if let Ok(val) = serde_json::from_str::<T>(&entry.0) {
                    return Some(val);
                }
            }
        }
        if let Some(mut conn) = self.redis.clone() {
            if let Ok(Some(raw)) = conn.get::<_, Option<String>>(key).await {
                if let Ok(val) = serde_json::from_str::<T>(&raw) {
                    self.local_ttl.insert(key.to_string(), (raw, now + 15));
                    return Some(val);
                }
            }
        }
        None
    }

    pub async fn invalidate(&self, key: &str) {
        self.local_ttl.remove(key);
        if let Some(mut conn) = self.redis.clone() {
            let _: Result<(), _> = conn.del(key).await;
        }
    }

    /// Stores a one-time OAuth2 CSRF state token for 30 minutes.
    pub fn store_csrf(&self, state: &str) {
        let now = now_unix();
        if self.csrf_states.len() > 1000 {
            self.csrf_states.retain(|_, exp| exp.abs() > now);
        }
        self.csrf_states.insert(state.to_string(), now + 1800);
    }

    pub fn should_sync_player(&self, user_id: &str) -> bool {
        let now = now_unix();
        let key = format!("psync:{user_id}");
        if let Some(entry) = self.local_ttl.get(&key) {
            if entry.1 > now {
                return false;
            }
        }
        true
    }

    pub fn mark_player_synced(&self, user_id: &str) {
        let key = format!("psync:{user_id}");
        if self.local_ttl.len() > 5000 {
            let now = now_unix();
            self.local_ttl.retain(|_, (_, exp)| *exp > now);
        }
        self.local_ttl
            .insert(key, ("1".to_string(), now_unix() + 120));
    }

    pub fn get_cached_lang(&self, user_id: &str) -> Option<Lang> {
        self.user_langs.get(user_id).map(|e| *e)
    }

    pub fn set_cached_lang(&self, user_id: &str, lang: Lang) {
        if self.user_langs.len() > 10_000 {
            self.user_langs.clear();
        }
        self.user_langs.insert(user_id.to_string(), lang);
    }

    /// Consumes a one-time OAuth2 CSRF state token (prevents replay/CSRF).
    pub fn consume_csrf(&self, state: &str) -> bool {
        let now = now_unix();
        if let Some(mut entry) = self.csrf_states.get_mut(state) {
            let exp = *entry;
            if exp > now {
                // Negative expiry acts as a single-use tombstone during the state window.
                *entry = -(now + 1800);
                return true;
            }
            return false;
        }
        false
    }

    /// Marks an HMAC-cookie-verified OAuth2 state as used once when server memory lacked it.
    pub fn try_mark_csrf_cookie_consumed(&self, state: &str) -> bool {
        use dashmap::mapref::entry::Entry;
        let now = now_unix();
        match self.csrf_states.entry(state.to_string()) {
            Entry::Occupied(_) => false,
            Entry::Vacant(v) => {
                v.insert(-(now + 1800));
                true
            }
        }
    }

    /// Menandai daftar ID server bawaan dari Gateway `Ready` agar tidak dianggap invite baru saat startup.
    pub fn seed_initial_bot_guilds<I: IntoIterator<Item = String>>(&self, ids: I) {
        self.initial_bot_guild_ids.clear();
        for id in ids {
            self.initial_bot_guild_ids.insert(id, ());
        }
    }

    /// Mencatat / memperbarui satu server Discord tempat bot bergabung.
    /// Mengembalikan `true` jika server ini adalah invite baru (bukan hidrasi startup).
    pub fn upsert_bot_guild(&self, guild: BotGuildInfo) -> bool {
        let was_startup = self.initial_bot_guild_ids.remove(&guild.id).is_some();
        let existed = self.bot_guilds.insert(guild.id.clone(), guild).is_some();
        self.bot_guilds_synced_at.store(now_unix(), Ordering::Relaxed);
        !was_startup && !existed
    }

    /// Menghapus server Discord ketika bot keluar / di-kick dan mengembalikan info lamanya bila ada.
    pub fn remove_bot_guild(&self, guild_id: &str) -> Option<BotGuildInfo> {
        self.initial_bot_guild_ids.remove(guild_id);
        let removed = self.bot_guilds.remove(guild_id).map(|(_, v)| v);
        self.bot_guilds_synced_at.store(now_unix(), Ordering::Relaxed);
        removed
    }

    pub fn bot_guild_count(&self) -> usize {
        self.bot_guilds.len()
    }

    /// Menyinkronkan daftar lengkap server tempat bot bergabung.
    pub fn replace_bot_guilds(&self, guilds: Vec<BotGuildInfo>) {
        let keep_ids: HashSet<String> = guilds.iter().map(|g| g.id.clone()).collect();
        self.bot_guilds.retain(|id, _| keep_ids.contains(id));
        for g in guilds {
            self.bot_guilds.insert(g.id.clone(), g);
        }
        self.bot_guilds_synced_at.store(now_unix(), Ordering::Relaxed);
    }

    /// Mengembalikan daftar server tempat bot bergabung (urut abjad nama).
    pub fn list_bot_guilds(&self) -> Vec<BotGuildInfo> {
        let mut list: Vec<BotGuildInfo> = self.bot_guilds.iter().map(|e| e.value().clone()).collect();
        list.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        list
    }

    pub fn bot_guilds_synced_at(&self) -> i64 {
        self.bot_guilds_synced_at.load(Ordering::Relaxed)
    }

    pub fn is_bot_in_guild(&self, guild_id: &str) -> bool {
        self.bot_guilds.contains_key(guild_id)
    }
}

use crate::database::Database;
use crate::models::VexoraResult;
use crate::utils::now_unix;
use serde_json::{Map, Value};
use sqlx::{AssertSqlSafe, Column, Row, TypeInfo, ValueRef};
use std::collections::BTreeMap;
use std::time::Duration;
use tracing::{error, info, warn};

pub const WEEKLY_BACKUP_INTERVAL_SECS: i64 = 7 * 86_400; // 1 minggu (604,800 detik)

#[derive(Clone, Debug)]
pub struct DbExportSummary {
    pub payload_json: Value,
    pub total_tables: usize,
    pub total_rows: usize,
    pub file_name: String,
    pub file_bytes: Vec<u8>,
}

/// Dynamically exports all tables and rows from SQLite into a single structured JSON snapshot.
pub async fn export_database_json(db: &Database) -> VexoraResult<DbExportSummary> {
    let table_rows: Vec<(String,)> = sqlx::query_as(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx_%' ORDER BY name ASC",
    )
    .fetch_all(&db.pool)
    .await?;

    let mut tables_map: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut total_rows = 0usize;

    for (table_name,) in &table_rows {
        if !table_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let query = format!("SELECT * FROM \"{table_name}\"");
        let rows = sqlx::query(AssertSqlSafe(query)).fetch_all(&db.pool).await?;

        let mut json_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let mut obj = Map::new();
            for col in row.columns() {
                let idx = col.ordinal();
                let val = sqlite_cell_to_json(&row, idx);
                obj.insert(col.name().to_string(), val);
            }
            json_rows.push(Value::Object(obj));
        }
        total_rows += json_rows.len();
        tables_map.insert(table_name.clone(), json_rows);
    }

    let now = now_unix();
    let date_tag = chrono::Utc::now().format("%Y-%m-%d_%H-%M").to_string();
    let file_name = format!("vexora_database_backup_{date_tag}.json");

    let payload_json = serde_json::json!({
        "brand": "VEXORA",
        "studio": "Nusa Studios",
        "exported_at_unix": now,
        "exported_at_utc": chrono::Utc::now().to_rfc3339(),
        "total_tables": tables_map.len(),
        "total_rows": total_rows,
        "tables": tables_map,
    });

    // Use pretty JSON unless size approaches Discord's 8MB regular webhook limit
    let mut file_bytes = serde_json::to_vec_pretty(&payload_json).unwrap_or_default();
    if file_bytes.len() > 7_500_000 {
        file_bytes = serde_json::to_vec(&payload_json).unwrap_or_default();
    }

    Ok(DbExportSummary {
        total_tables: payload_json["total_tables"].as_u64().unwrap_or(0) as usize,
        total_rows,
        payload_json,
        file_name,
        file_bytes,
    })
}

fn sqlite_cell_to_json(row: &sqlx::sqlite::SqliteRow, idx: usize) -> Value {
    let Ok(raw) = row.try_get_raw(idx) else {
        return Value::Null;
    };
    if raw.is_null() {
        return Value::Null;
    }
    match raw.type_info().name() {
        "INTEGER" | "INT" => row
            .try_get::<Option<i64>, _>(idx)
            .ok()
            .flatten()
            .map(|v| serde_json::json!(v))
            .unwrap_or(Value::Null),
        "REAL" | "FLOAT" => row
            .try_get::<Option<f64>, _>(idx)
            .ok()
            .flatten()
            .map(|v| serde_json::json!(v))
            .unwrap_or(Value::Null),
        "BLOB" => row
            .try_get::<Option<Vec<u8>>, _>(idx)
            .ok()
            .flatten()
            .map(|b| Value::String(hex::encode(b)))
            .unwrap_or(Value::Null),
        _ => {
            if let Ok(Some(s)) = row.try_get::<Option<String>, _>(idx) {
                Value::String(s)
            } else if let Ok(Some(i)) = row.try_get::<Option<i64>, _>(idx) {
                serde_json::json!(i)
            } else if let Ok(Some(f)) = row.try_get::<Option<f64>, _>(idx) {
                serde_json::json!(f)
            } else {
                Value::Null
            }
        }
    }
}

/// Builds a pure-Rust RFC 7578 `multipart/form-data` payload for Discord Webhook with `.json` file attachment.
pub fn build_discord_webhook_multipart(summary: &DbExportSummary) -> (String, Vec<u8>) {
    let boundary = format!("----VexoraBackupBoundary{}", now_unix());
    let kb = (summary.file_bytes.len() as f64 / 1024.0).max(0.1);
    let players_count = summary.payload_json["tables"]["players"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);

    let meta_json = serde_json::json!({
        "username": "VEXORA Database Backup",
        "embeds": [{
            "title": "🗄️ VEXORA Weekly Database Backup (JSON)",
            "description": "Automatic database snapshot exported and synced from **VEXORA Bot & Web API**.",
            "color": 0x8B5CF6,
            "fields": [
                { "name": "Total Tables", "value": summary.total_tables.to_string(), "inline": true },
                { "name": "Total Rows", "value": summary.total_rows.to_string(), "inline": true },
                { "name": "Players", "value": players_count.to_string(), "inline": true },
                { "name": "JSON Size", "value": format!("{kb:.1} KB"), "inline": true },
                { "name": "Schedule", "value": "Every 7 Days (Weekly)", "inline": true },
            ],
            "footer": { "text": "VEXORA Ecosystem • Powered by Nusa Studios" },
            "timestamp": chrono::Utc::now().to_rfc3339(),
        }]
    });
    let meta_str = serde_json::to_string(&meta_json).unwrap_or_else(|_| "{}".into());

    let mut body = Vec::with_capacity(meta_str.len() + summary.file_bytes.len() + 512);
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n",
    );
    body.extend_from_slice(meta_str.as_bytes());
    body.extend_from_slice(b"\r\n");

    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"files[0]\"; filename=\"{}\"\r\nContent-Type: application/json\r\n\r\n",
            summary.file_name
        )
        .as_bytes(),
    );
    body.extend_from_slice(&summary.file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    (format!("multipart/form-data; boundary={boundary}"), body)
}

/// Sends a full `.json` database export to the Discord Webhook URL and records the timestamp in `audit_logs`.
pub async fn send_backup_to_webhook(
    db: &Database,
    http: &reqwest::Client,
    webhook_url: &str,
) -> anyhow::Result<DbExportSummary> {
    info!("Exporting database JSON snapshot for Discord webhook...");
    let summary = export_database_json(db).await?;
    let (content_type, body) = build_discord_webhook_multipart(&summary);

    let resp = http
        .post(webhook_url)
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .body(body)
        .send()
        .await?;

    let status = resp.status();
    if !status.is_success() {
        let err_txt = resp.text().await.unwrap_or_default();
        anyhow::bail!("Discord webhook returned HTTP {status}: {err_txt}");
    }

    let _ = db
        .record_audit(
            "SYSTEM",
            "system:backup",
            "weekly_json_backup",
            Some(&format!(
                "file={} tables={} rows={} bytes={}",
                summary.file_name,
                summary.total_tables,
                summary.total_rows,
                summary.file_bytes.len()
            )),
        )
        .await;

    info!(
        file = %summary.file_name,
        tables = summary.total_tables,
        rows = summary.total_rows,
        bytes = summary.file_bytes.len(),
        "Weekly database JSON backup sent to Discord webhook."
    );
    Ok(summary)
}

async fn last_backup_timestamp(db: &Database) -> i64 {
    let row: Option<(Option<i64>,)> = sqlx::query_as(
        "SELECT MAX(created_at) FROM audit_logs WHERE scope = 'system:backup' AND action = 'weekly_json_backup'",
    )
    .fetch_optional(&db.pool)
    .await
    .ok()
    .flatten();
    row.and_then(|(ts,)| ts).unwrap_or(0)
}

/// Spawns persistent weekly backup scheduler (checks every hour, sends when >= interval_secs elapsed since last backup).
pub fn spawn_weekly_backup_scheduler(
    db: Database,
    http: reqwest::Client,
    webhook_url: String,
    interval_secs: i64,
) {
    let interval_secs = interval_secs.max(300);
    tokio::spawn(async move {
        // Check right after startup, then check hourly so restarts never reset the 7-day schedule
        let mut ticker = tokio::time::interval(Duration::from_secs(3600));
        loop {
            ticker.tick().await;
            let last_ts = last_backup_timestamp(&db).await;
            let elapsed = now_unix() - last_ts;
            if elapsed >= interval_secs {
                if let Err(err) = send_backup_to_webhook(&db, &http, &webhook_url).await {
                    error!(error = ?err, "Gagal mengirim backup database JSON ke Discord webhook");
                }
            } else {
                let remaining_h = (interval_secs - elapsed) / 3600;
                if last_ts == 0 {
                    warn!("Webhook backup belum tercatat; menjadwalkan ulang.");
                } else {
                    info!(next_backup_in_hours = remaining_h, "Weekly database backup schedule active.");
                }
            }
        }
    });
}

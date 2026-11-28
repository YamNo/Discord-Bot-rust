use crate::models::{VexoraError, VexoraResult};

pub const MAX_BET_AMOUNT: i64 = 100_000;
pub const MAX_TRANSFER_AMOUNT: i64 = 1_000_000;

/// Parses and validates a positive integer amount from user input.
pub fn parse_positive_amount(raw: &str, max: i64) -> VexoraResult<i64> {
    let cleaned = raw.trim().replace([',', '_', '.'], "");
    let amount: i64 = cleaned
        .parse()
        .map_err(|_| VexoraError::Validation("Masukkan angka bulat yang valid.".into()))?;
    if amount <= 0 {
        return Err(VexoraError::Validation("Jumlah harus lebih dari 0.".into()));
    }
    if amount > max {
        return Err(VexoraError::Validation(format!(
            "Jumlah melebihi batas maksimum ({max})."
        )));
    }
    Ok(amount)
}

/// Validates a wager amount (`0` allowed if optional, otherwise `1..=MAX_BET_AMOUNT`).
pub fn validate_wager(amount: i64, allow_zero: bool) -> VexoraResult<i64> {
    if amount < 0 || (!allow_zero && amount == 0) {
        return Err(VexoraError::Validation(
            "Taruhan harus bernilai positif.".into(),
        ));
    }
    if amount > MAX_BET_AMOUNT {
        return Err(VexoraError::Validation(format!(
            "Taruhan maksimum adalah {MAX_BET_AMOUNT} Coins."
        )));
    }
    Ok(amount)
}

/// Validates a 5-letter ASCII Wordle guess.
pub fn validate_wordle_guess(raw: &str) -> VexoraResult<String> {
    let word = raw.trim().to_ascii_uppercase();
    if word.len() != 5 || !word.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(VexoraError::Validation(
            "Kata Wordle harus terdiri dari tepat 5 huruf alfabet (A-Z).".into(),
        ));
    }
    Ok(word)
}

/// Normalizes a multiplayer room code (`NX4K9A`).
pub fn normalize_room_code(raw: &str) -> VexoraResult<String> {
    let code: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if code.len() < 4 || code.len() > 8 {
        return Err(VexoraError::Validation(
            "Kode room tidak valid (harus 4-8 karakter alfanumerik).".into(),
        ));
    }
    Ok(code)
}

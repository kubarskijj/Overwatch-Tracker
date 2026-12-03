//! Enums are stored as the same text they have over IPC (`"damage"`, `"flashpoint"`, …).
//! The serde attributes on the domain types are the single source of that text.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::AppError;

/// The serde string of a unit enum value, e.g. `Role::Damage` → `"damage"`.
pub fn to_text<T: Serialize>(value: &T) -> Result<String, AppError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        other => Err(AppError::Internal(format!(
            "expected a string enum, got {other:?}"
        ))),
    }
}

/// The enum value for stored text; unknown text means the DB was written by other code.
pub fn from_text<T: DeserializeOwned>(text: String) -> Result<T, AppError> {
    serde_json::from_value(serde_json::Value::String(text))
        .map_err(|error| AppError::Storage(format!("unknown stored value: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{MapMode, RankTier, Role};

    #[test]
    fn round_trips_enum_text() -> Result<(), AppError> {
        assert_eq!(to_text(&Role::Damage)?, "damage");
        assert_eq!(to_text(&RankTier::Grandmaster)?, "grandmaster");
        assert_eq!(
            from_text::<MapMode>("flashpoint".to_owned())?,
            MapMode::Flashpoint
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_text() {
        assert!(matches!(
            from_text::<Role>("healer".to_owned()),
            Err(AppError::Storage(_))
        ));
    }
}

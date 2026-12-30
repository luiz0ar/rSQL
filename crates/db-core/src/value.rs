use std::fmt::Write as _;

use mysql_async::consts::ColumnType;
use mysql_async::{Column, Value};

/// MySQL `binary` character set ID (used by `BINARY`, `VARBINARY`, and `BLOB` columns).
const BINARY_CHARSET_ID: u16 = 63;

/// Returns `true` when the column holds raw binary data that should be formatted as hex.
#[must_use]
pub(crate) fn is_binary_column(column: &Column) -> bool {
    is_binary_type(column.column_type(), column.character_set())
}

/// Pure helper deciding whether a `(ColumnType, character_set)` pair represents binary bytes.
///
/// Numeric and temporal MySQL columns also report `character_set == 63` on the wire,
/// so we check the column type explicitly instead of relying on the charset alone.
#[must_use]
pub(crate) const fn is_binary_type(column_type: ColumnType, character_set: u16) -> bool {
    match column_type {
        ColumnType::MYSQL_TYPE_BIT
        | ColumnType::MYSQL_TYPE_GEOMETRY
        | ColumnType::MYSQL_TYPE_VECTOR => true,
        ColumnType::MYSQL_TYPE_TINY_BLOB
        | ColumnType::MYSQL_TYPE_MEDIUM_BLOB
        | ColumnType::MYSQL_TYPE_LONG_BLOB
        | ColumnType::MYSQL_TYPE_BLOB
        | ColumnType::MYSQL_TYPE_VARCHAR
        | ColumnType::MYSQL_TYPE_VAR_STRING
        | ColumnType::MYSQL_TYPE_STRING => character_set == BINARY_CHARSET_ID,
        _ => false,
    }
}

/// Formats a MySQL [`Value`] into a displayable grid cell (`None` for `NULL`).
///
/// Text values with invalid UTF-8 sequences are decoded lossily (`String::from_utf8_lossy`)
/// so displaying a row never fails on legacy encodings.
#[must_use]
pub(crate) fn to_cell(value: &Value, is_binary: bool) -> Option<String> {
    match value {
        Value::NULL => None,
        Value::Bytes(bytes) => {
            if is_binary {
                Some(encode_hex(bytes))
            } else {
                Some(String::from_utf8_lossy(bytes).into_owned())
            }
        }
        Value::Int(n) => Some(n.to_string()),
        Value::UInt(n) => Some(n.to_string()),
        Value::Float(n) => Some(n.to_string()),
        Value::Double(n) => Some(n.to_string()),
        Value::Date(year, month, day, hour, minute, second, micro) => Some(format_date(
            *year, *month, *day, *hour, *minute, *second, *micro,
        )),
        Value::Time(is_neg, days, hours, minutes, seconds, micro) => Some(format_time(
            *is_neg, *days, *hours, *minutes, *seconds, *micro,
        )),
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(2 + bytes.len() * 2);
    out.push_str("0x");
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02X}");
    }
    out
}

fn format_date(
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    micro: u32,
) -> String {
    if hour == 0 && minute == 0 && second == 0 && micro == 0 {
        format!("{year:04}-{month:02}-{day:02}")
    } else if micro == 0 {
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
    } else {
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{micro:06}")
    }
}

fn format_time(is_neg: bool, days: u32, hours: u8, minutes: u8, seconds: u8, micro: u32) -> String {
    let sign = if is_neg { "-" } else { "" };
    let total_hours = u64::from(days) * 24 + u64::from(hours);
    if micro == 0 {
        format!("{sign}{total_hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{sign}{total_hours:02}:{minutes:02}:{seconds:02}.{micro:06}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_null_to_none() {
        assert_eq!(to_cell(&Value::NULL, false), None);
        assert_eq!(to_cell(&Value::NULL, true), None);
    }

    #[test]
    fn converts_empty_text_to_some_empty_string() {
        assert_eq!(
            to_cell(&Value::Bytes(Vec::new()), false),
            Some(String::new())
        );
    }

    #[test]
    fn converts_utf8_bytes_to_string() {
        assert_eq!(
            to_cell(&Value::Bytes(b"Ana".to_vec()), false),
            Some("Ana".to_owned())
        );
    }

    #[test]
    fn converts_binary_bytes_to_uppercase_hex() {
        assert_eq!(
            to_cell(&Value::Bytes(vec![0xDE, 0xAD, 0xBE, 0xEF]), true),
            Some("0xDEADBEEF".to_owned())
        );
        assert_eq!(
            to_cell(&Value::Bytes(Vec::new()), true),
            Some("0x".to_owned())
        );
    }

    #[test]
    fn converts_invalid_utf8_lossily() {
        let cell = to_cell(&Value::Bytes(vec![0xFF, b'a']), false);
        assert_eq!(cell, Some("\u{FFFD}a".to_owned()));
    }

    #[test]
    fn converts_numeric_and_temporal_values() {
        assert_eq!(to_cell(&Value::Int(-42), false), Some("-42".to_owned()));
        assert_eq!(to_cell(&Value::UInt(42), false), Some("42".to_owned()));
        assert_eq!(
            to_cell(&Value::Date(2026, 12, 29, 0, 0, 0, 0), false),
            Some("2026-12-29".to_owned())
        );
        assert_eq!(
            to_cell(&Value::Date(2026, 12, 29, 14, 5, 9, 0), false),
            Some("2026-12-29 14:05:09".to_owned())
        );
        assert_eq!(
            to_cell(&Value::Time(true, 1, 2, 3, 4, 0), false),
            Some("-26:03:04".to_owned())
        );
    }

    #[test]
    fn identifies_binary_and_non_binary_column_types() {
        assert!(is_binary_type(
            ColumnType::MYSQL_TYPE_VAR_STRING,
            BINARY_CHARSET_ID
        ));
        assert!(is_binary_type(
            ColumnType::MYSQL_TYPE_BLOB,
            BINARY_CHARSET_ID
        ));
        assert!(is_binary_type(
            ColumnType::MYSQL_TYPE_BIT,
            BINARY_CHARSET_ID
        ));

        // TEXT uses MYSQL_TYPE_BLOB with a UTF-8 charset (e.g. 45 / 255)
        assert!(!is_binary_type(ColumnType::MYSQL_TYPE_BLOB, 45));
        assert!(!is_binary_type(ColumnType::MYSQL_TYPE_VAR_STRING, 255));
        // INT and DATE report charset 63 on the wire, yet are not binary blobs
        assert!(!is_binary_type(
            ColumnType::MYSQL_TYPE_LONG,
            BINARY_CHARSET_ID
        ));
        assert!(!is_binary_type(
            ColumnType::MYSQL_TYPE_DATE,
            BINARY_CHARSET_ID
        ));
    }
}

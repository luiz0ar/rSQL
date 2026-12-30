use crate::error::DbError;

/// Validates that `sql` contains exactly one non-empty SQL statement.
///
/// Ignores semicolons inside single-quoted strings, double-quoted strings,
/// backtick identifiers, line comments (`--`, `#`), and block comments (`/* ... */`).
///
/// # Errors
/// - [`DbError::EmptyStatement`] when `sql` contains only whitespace or comments.
/// - [`DbError::MultipleStatements`] when another statement follows a top-level `;`.
pub(crate) fn validate_single_statement(sql: &str) -> Result<(), DbError> {
    let bytes = sql.as_bytes();
    let mut i = 0;
    let mut has_token = false;
    let mut ended = false;

    while i < bytes.len() {
        let b = bytes[i];

        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        if let Some(next_i) = skip_comment(bytes, i) {
            i = next_i;
            continue;
        }

        if ended {
            return Err(DbError::MultipleStatements);
        }

        if b == b';' {
            if has_token {
                ended = true;
            }
            i += 1;
            continue;
        }

        has_token = true;
        if b == b'\'' || b == b'"' || b == b'`' {
            i = skip_quoted(bytes, i, b);
        } else {
            i += 1;
        }
    }

    if !has_token {
        return Err(DbError::EmptyStatement);
    }

    Ok(())
}

fn skip_comment(bytes: &[u8], start: usize) -> Option<usize> {
    let b = bytes[start];
    // Hash line comment: # ...
    if b == b'#' {
        return Some(skip_until_newline(bytes, start + 1));
    }
    // Dash line comment: -- ... (MySQL requires whitespace or EOF after --)
    if b == b'-'
        && bytes.get(start + 1) == Some(&b'-')
        && bytes.get(start + 2).is_none_or(u8::is_ascii_whitespace)
    {
        return Some(skip_until_newline(bytes, start + 2));
    }
    // Block comment: /* ... */
    if b == b'/' && bytes.get(start + 1) == Some(&b'*') {
        let mut i = start + 2;
        while i + 1 < bytes.len() {
            if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                return Some(i + 2);
            }
            i += 1;
        }
        return Some(bytes.len());
    }
    None
}

fn skip_until_newline(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn skip_quoted(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && quote != b'`' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b == quote {
            // Doubled quote escape: '' or "" or ``
            if bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_comment_only_sql() {
        assert!(matches!(
            validate_single_statement(""),
            Err(DbError::EmptyStatement)
        ));
        assert!(matches!(
            validate_single_statement("   \n\t  "),
            Err(DbError::EmptyStatement)
        ));
        assert!(matches!(
            validate_single_statement(";"),
            Err(DbError::EmptyStatement)
        ));
        assert!(matches!(
            validate_single_statement("-- comment\n/* block */"),
            Err(DbError::EmptyStatement)
        ));
    }

    #[test]
    fn accepts_single_statement_with_or_without_semicolon() {
        assert!(validate_single_statement("SELECT 1").is_ok());
        assert!(validate_single_statement("SELECT 1;").is_ok());
        assert!(validate_single_statement("SELECT 1; -- trailing comment\n").is_ok());
    }

    #[test]
    fn ignores_semicolons_inside_literals_and_comments() {
        assert!(validate_single_statement("SELECT 'a;b'").is_ok());
        assert!(validate_single_statement("SELECT 'it\\'s;ok'").is_ok());
        assert!(validate_single_statement("SELECT 'a'';b'").is_ok());
        assert!(validate_single_statement("SELECT `col;1` FROM t").is_ok());
        assert!(validate_single_statement("SELECT 1 /* ; SELECT 2 */").is_ok());
        assert!(validate_single_statement("SELECT 1 # ; SELECT 2").is_ok());
    }

    #[test]
    fn rejects_multiple_statements() {
        assert!(matches!(
            validate_single_statement("SELECT 1; SELECT 2"),
            Err(DbError::MultipleStatements)
        ));
        assert!(matches!(
            validate_single_statement("SELECT 1; SELECT 2;"),
            Err(DbError::MultipleStatements)
        ));
    }
}

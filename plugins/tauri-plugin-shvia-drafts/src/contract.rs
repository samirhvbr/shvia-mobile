use std::io::{Error, ErrorKind, Result};

const LIMIT: usize = 4 * 1024 * 1024;

pub(super) fn check_exchange(origin: &str, ticket: &str) -> Result<()> {
    if !matches!(
        origin,
        "https://ai.shvia.org" | "https://ia.shvia.org" | "https://ia.blue3.com.br"
    ) || ticket.len() != 64
        || !ticket.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Invalid draft exchange",
        ));
    }
    Ok(())
}

pub(super) fn key(value: &str) -> Result<String> {
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::new(ErrorKind::InvalidInput, "Invalid draft key"));
    }
    Ok(value.to_ascii_lowercase())
}

pub(super) fn check_value(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > LIMIT {
        return Err(Error::new(ErrorKind::InvalidData, "Invalid draft size"));
    }
    Ok(())
}

pub(super) fn checked_read(found: bool, value: Option<String>) -> Result<Option<String>> {
    match (found, value) {
        (true, Some(value)) => {
            check_value(&value)?;
            Ok(Some(value))
        }
        (false, None) => Ok(None),
        _ => Err(Error::new(ErrorKind::InvalidData, "Invalid draft response")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickets_are_bound_to_the_exact_https_origins() {
        let ticket = "ab01".repeat(16);
        for origin in [
            "https://ai.shvia.org",
            "https://ia.shvia.org",
            "https://ia.blue3.com.br",
        ] {
            assert!(check_exchange(origin, &ticket).is_ok());
            assert!(check_exchange(origin, &ticket[1..]).is_err());
            assert!(check_exchange(origin, &"x".repeat(64)).is_err());
        }
        for origin in [
            "http://ai.shvia.org",
            "https://ai.shvia.org/",
            "https://ai.shvia.org:443",
            "https://ai.shvia.org.example.org",
        ] {
            assert!(check_exchange(origin, &ticket).is_err());
        }
    }

    #[test]
    fn canonical_account_key_only() {
        assert_eq!(key(&"Af09".repeat(16)).unwrap(), "af09".repeat(16));
        for bad in [
            "a".repeat(63),
            "f".repeat(65),
            "ç".repeat(32),
            "/".repeat(64),
            "../".repeat(22),
        ] {
            assert!(key(&bad).is_err());
        }
    }

    #[test]
    fn utf8_limit_and_no_partial_success() {
        let full = "🚀".repeat(LIMIT / 4);
        assert!(check_value(&full).is_ok());
        assert!(check_value(&(full + "a")).is_err());
        assert!(checked_read(true, None).is_err());
        assert!(checked_read(true, Some(String::new())).is_err());
        assert!(checked_read(false, Some("{}".into())).is_err());
        assert_eq!(checked_read(false, None).unwrap(), None);
        assert_eq!(
            checked_read(true, Some("{}".into())).unwrap().as_deref(),
            Some("{}")
        );
    }
}

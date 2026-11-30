use std::fmt;

use secrecy::{ExposeSecret, SecretString};

/// A .ROBLOSECURITY value. Zeroed on drop; Debug never prints it.
/// It crosses IPC only inbound (pasted by the user) and is never serialized.
pub struct Cookie(SecretString);

impl Cookie {
    /// Accepts the raw value, `.ROBLOSECURITY=value`, quoted forms, a trailing `;`, and whitespace.
    pub fn parse(line: &str) -> Option<Cookie> {
        fn unwrap(s: &str) -> &str {
            let s = s.trim();
            let s = s.strip_suffix(';').unwrap_or(s);
            s.trim().trim_matches(|c| c == '"' || c == '\'').trim()
        }
        let s = unwrap(line);
        let s = unwrap(s.strip_prefix(".ROBLOSECURITY=").unwrap_or(s));
        (!s.is_empty() && !s.starts_with('#')).then(|| Cookie(SecretString::from(s.to_owned())))
    }

    pub fn from_secret(s: SecretString) -> Cookie {
        Cookie(s)
    }

    pub fn expose(&self) -> &str {
        self.0.expose_secret()
    }
}

impl fmt::Debug for Cookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cookie([redacted])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cookie_forms() {
        for line in [
            "abc",
            " abc ",
            ".ROBLOSECURITY=abc",
            "\".ROBLOSECURITY=abc\"",
            ".ROBLOSECURITY=\"abc\";",
            "'abc'",
        ] {
            assert_eq!(
                Cookie::parse(line).map(|c| c.expose().to_owned()),
                Some("abc".into()),
                "{line:?}"
            );
        }
        assert!(Cookie::parse("   ").is_none());
        assert!(Cookie::parse("# comment").is_none());
    }

    #[test]
    fn keeps_roblox_warning_prefix() {
        let v = "_|WARNING:-DO-NOT-SHARE-THIS.|_ABC";
        assert_eq!(Cookie::parse(v).unwrap().expose(), v);
    }

    #[test]
    fn debug_is_redacted() {
        assert_eq!(
            format!("{:?}", Cookie::parse("secret").unwrap()),
            "Cookie([redacted])"
        );
    }
}

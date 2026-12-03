use std::sync::OnceLock;
use std::time::Duration;

static SHARED_AGENT: OnceLock<ureq::Agent> = OnceLock::new();

/// Shared HTTP client (`rustls` trust store initialized once across all workers to save RAM).
pub fn http_agent() -> &'static ureq::Agent {
    SHARED_AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into()
    })
}

/// Percent-encodes query parameter values according to RFC 3986 unreserved characters.
pub fn url_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encode_escapes_spaces_and_symbols() {
        assert_eq!(url_encode("Sova A+B!"), "Sova%20A%2BB%21");
        assert_eq!(
            url_encode("Statue of The Seven"),
            "Statue%20of%20The%20Seven"
        );
    }
}

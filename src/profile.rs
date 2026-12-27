//! Minimal reader for the AWS shared credentials file (INI format).

use s3presign::Credentials;

/// Returns the credentials of `profile`, or `None` when the profile or one
/// of its keys is missing. Both `[name]` and `[profile name]` headers are
/// accepted; comments start with `#` or `;`.
pub(crate) fn lookup(text: &str, profile: &str) -> Option<Credentials> {
    let mut in_section = false;
    let mut id = None;
    let mut secret = None;
    let mut token = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = header.trim();
            let name = name.strip_prefix("profile ").map_or(name, str::trim);
            in_section = name == profile;
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim().to_string();
        match k.trim().to_ascii_lowercase().as_str() {
            "aws_access_key_id" => id = Some(v),
            "aws_secret_access_key" => secret = Some(v),
            "aws_session_token" => token = Some(v),
            _ => {}
        }
    }
    let mut c = Credentials::new(id?, secret?);
    if let Some(t) = token.filter(|t| !t.is_empty()) {
        c = c.with_session_token(t);
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "\
# comment
[default]
aws_access_key_id = AKIDDEFAULT
aws_secret_access_key = secret/default

[profile minio]
; local server
AWS_ACCESS_KEY_ID=minioadmin
aws_secret_access_key=minio=secret
aws_session_token =

[partial]
aws_access_key_id = ONLYID
";

    #[test]
    fn reads_default_profile() {
        let c = lookup(FILE, "default").unwrap();
        assert_eq!(c.access_key_id(), "AKIDDEFAULT");
    }

    #[test]
    fn reads_named_profile_with_prefix_and_equals_in_value() {
        let c = lookup(FILE, "minio").unwrap();
        assert_eq!(c.access_key_id(), "minioadmin");
        assert!(!format!("{c:?}").contains("minio=secret"));
    }

    #[test]
    fn missing_profile_or_key() {
        assert!(lookup(FILE, "nope").is_none());
        assert!(lookup(FILE, "partial").is_none());
        assert!(lookup("", "default").is_none());
    }
}

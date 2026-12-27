use std::fmt::Write as _;

/// Percent-encodes `s` the way SigV4 requires: every byte except the
/// unreserved characters `A-Z a-z 0-9 - . _ ~` becomes `%XX` (upper-case
/// hex). `/` is kept when `keep_slash` is true, which is what S3 expects
/// for object keys in the path.
pub(crate) fn uri_encode(s: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b'/' if keep_slash => out.push('/'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// Lower-case hex encoding.
pub(crate) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreserved_characters_pass_through() {
        assert_eq!(uri_encode("AZaz09-._~", false), "AZaz09-._~");
    }

    #[test]
    fn everything_else_is_encoded() {
        assert_eq!(uri_encode("a b+c=d&e", false), "a%20b%2Bc%3Dd%26e");
        assert_eq!(uri_encode("a/b", false), "a%2Fb");
        assert_eq!(uri_encode("a/b", true), "a/b");
        assert_eq!(uri_encode("*", true), "%2A");
    }

    #[test]
    fn utf8_is_encoded_bytewise() {
        assert_eq!(uri_encode("ảnh", true), "%E1%BA%A3nh");
    }

    #[test]
    fn hex_is_lower_case() {
        assert_eq!(hex(&[0x00, 0xab, 0xff]), "00abff");
    }
}

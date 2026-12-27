use crate::Error;

/// How the bucket name is placed in the URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressingStyle {
    /// `https://endpoint/bucket/key`. The default for most S3-compatible
    /// servers (MinIO, Ceph RGW, Garage) and for IP-address endpoints.
    Path,
    /// `https://bucket.endpoint/key`. The default on Amazon S3.
    VirtualHosted,
}

/// A parsed S3 endpoint such as `https://s3.eu-west-1.amazonaws.com` or
/// `http://127.0.0.1:9000`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    scheme: String,
    host: String,
    port: Option<u16>,
}

impl Endpoint {
    /// Parses `scheme://host[:port][/]`. Only `http` and `https` are
    /// accepted, and the endpoint may not carry a path, query or user info.
    pub fn parse(url: &str) -> Result<Self, Error> {
        let bad = |why: &str| Error::InvalidEndpoint(format!("{url:?}: {why}"));
        let (scheme, rest) = url
            .split_once("://")
            .ok_or_else(|| bad("expected scheme://host"))?;
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return Err(bad("scheme must be http or https"));
        }
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        if authority.is_empty() {
            return Err(bad("missing host"));
        }
        if authority.contains(['/', '?', '#', '@']) {
            return Err(bad(
                "endpoints with a path, query or user info are not supported",
            ));
        }
        let (host, port) = if let Some(after) = authority.strip_prefix('[') {
            let (h, tail) = after
                .split_once(']')
                .ok_or_else(|| bad("unterminated IPv6 literal"))?;
            let port = match tail {
                "" => None,
                t => Some(
                    parse_port(
                        t.strip_prefix(':')
                            .ok_or_else(|| bad("junk after IPv6 literal"))?,
                    )
                    .ok_or_else(|| bad("invalid port"))?,
                ),
            };
            (format!("[{h}]"), port)
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (
                    h.to_string(),
                    Some(parse_port(p).ok_or_else(|| bad("invalid port"))?),
                ),
                None => (authority.to_string(), None),
            }
        };
        if host.is_empty() || host == "[]" {
            return Err(bad("missing host"));
        }
        let default = if scheme == "https" { 443 } else { 80 };
        Ok(Endpoint {
            port: port.filter(|p| *p != default),
            host: host.to_ascii_lowercase(),
            scheme,
        })
    }

    /// The endpoint for an AWS region, e.g. `https://s3.eu-west-1.amazonaws.com`.
    pub fn aws(region: &str) -> Self {
        Endpoint {
            scheme: "https".into(),
            host: format!("s3.{region}.amazonaws.com"),
            port: None,
        }
    }

    /// `http` or `https`.
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// The host as it appears in the `Host` header, including a
    /// non-default port.
    pub fn authority(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.host),
            None => self.host.clone(),
        }
    }

    /// The style S3 clients normally use for this endpoint: virtual-hosted
    /// for `amazonaws.com`, path style for everything else.
    pub fn default_style(&self) -> AddressingStyle {
        if self.host.ends_with(".amazonaws.com") {
            AddressingStyle::VirtualHosted
        } else {
            AddressingStyle::Path
        }
    }

    /// Host for a bucket in the given style.
    pub(crate) fn host_for(&self, bucket: &str, style: AddressingStyle) -> Result<String, Error> {
        match style {
            AddressingStyle::Path => Ok(self.authority()),
            AddressingStyle::VirtualHosted => {
                if !is_dns_compatible(bucket) {
                    return Err(Error::InvalidBucket(format!(
                        "{bucket:?} is not a DNS-compatible name; use path-style addressing"
                    )));
                }
                if self.host.starts_with('[') || self.host.parse::<std::net::Ipv4Addr>().is_ok() {
                    return Err(Error::InvalidBucket(
                        "virtual-hosted addressing needs a DNS endpoint, not an IP address".into(),
                    ));
                }
                let host = format!("{bucket}.{}", self.host);
                Ok(match self.port {
                    Some(p) => format!("{host}:{p}"),
                    None => host,
                })
            }
        }
    }
}

fn parse_port(p: &str) -> Option<u16> {
    if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    p.parse().ok().filter(|n| *n != 0)
}

/// Bucket names usable as a DNS label prefix: 3-63 characters of lower-case
/// letters, digits, hyphens and dots, starting and ending alphanumerically.
fn is_dns_compatible(b: &str) -> bool {
    let ok_len = (3..=63).contains(&b.len());
    let ok_chars = b
        .bytes()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'.');
    let ends = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    ok_len && ok_chars && ends(b.bytes().next()) && ends(b.bytes().last()) && !b.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        let e = Endpoint::parse("https://S3.Example.com/").unwrap();
        assert_eq!(e.scheme(), "https");
        assert_eq!(e.authority(), "s3.example.com");

        let e = Endpoint::parse("http://127.0.0.1:9000").unwrap();
        assert_eq!(e.authority(), "127.0.0.1:9000");

        let e = Endpoint::parse("https://[2001:db8::1]:9443").unwrap();
        assert_eq!(e.authority(), "[2001:db8::1]:9443");

        let e = Endpoint::parse("https://[2001:db8::1]").unwrap();
        assert_eq!(e.authority(), "[2001:db8::1]");
    }

    #[test]
    fn default_ports_are_dropped() {
        assert_eq!(
            Endpoint::parse("https://s3.example.com:443")
                .unwrap()
                .authority(),
            "s3.example.com"
        );
        assert_eq!(
            Endpoint::parse("http://s3.example.com:80")
                .unwrap()
                .authority(),
            "s3.example.com"
        );
        assert_eq!(
            Endpoint::parse("http://s3.example.com:443")
                .unwrap()
                .authority(),
            "s3.example.com:443"
        );
    }

    #[test]
    fn rejects_bad_endpoints() {
        for u in [
            "s3.example.com",
            "ftp://s3.example.com",
            "https://",
            "https://s3.example.com/prefix",
            "https://user@s3.example.com",
            "https://s3.example.com:0",
            "https://s3.example.com:99999",
            "https://s3.example.com:abc",
            "https://[2001:db8::1",
            "https://[2001:db8::1]x",
            "https://:9000",
        ] {
            assert!(Endpoint::parse(u).is_err(), "{u:?} should be rejected");
        }
    }

    #[test]
    fn default_style() {
        assert_eq!(
            Endpoint::aws("eu-west-1").default_style(),
            AddressingStyle::VirtualHosted
        );
        assert_eq!(
            Endpoint::parse("https://minio.example.com")
                .unwrap()
                .default_style(),
            AddressingStyle::Path
        );
    }

    #[test]
    fn virtual_hosted_host() {
        let e = Endpoint::parse("https://s3.example.com:8443").unwrap();
        assert_eq!(
            e.host_for("my-bucket", AddressingStyle::VirtualHosted)
                .unwrap(),
            "my-bucket.s3.example.com:8443"
        );
        assert!(e
            .host_for("My_Bucket", AddressingStyle::VirtualHosted)
            .is_err());
        assert!(e.host_for("ab", AddressingStyle::VirtualHosted).is_err());
        assert!(e.host_for("a..b", AddressingStyle::VirtualHosted).is_err());
        assert!(e.host_for("-ab", AddressingStyle::VirtualHosted).is_err());
        let ip = Endpoint::parse("http://192.0.2.10:9000").unwrap();
        assert!(ip
            .host_for("bucket", AddressingStyle::VirtualHosted)
            .is_err());
        assert_eq!(
            ip.host_for("bucket", AddressingStyle::Path).unwrap(),
            "192.0.2.10:9000"
        );
    }
}

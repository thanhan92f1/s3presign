use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::encode::{hex, uri_encode};
use crate::{AddressingStyle, Endpoint, Error, Timestamp};

type HmacSha256 = Hmac<Sha256>;

/// The longest expiry SigV4 accepts: 7 days, in seconds.
pub const MAX_EXPIRES: u64 = 7 * 24 * 3600;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";
const SERVICE: &str = "s3";

/// Access key, secret key and optional session token.
#[derive(Clone)]
pub struct Credentials {
    access_key_id: String,
    secret_access_key: String,
    session_token: Option<String>,
}

impl Credentials {
    /// Long-term credentials.
    pub fn new(access_key_id: impl Into<String>, secret_access_key: impl Into<String>) -> Self {
        Credentials {
            access_key_id: access_key_id.into(),
            secret_access_key: secret_access_key.into(),
            session_token: None,
        }
    }

    /// Adds a session token (temporary credentials from STS or SSO).
    pub fn with_session_token(mut self, token: impl Into<String>) -> Self {
        self.session_token = Some(token.into());
        self
    }

    /// The access key id.
    pub fn access_key_id(&self) -> &str {
        &self.access_key_id
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("access_key_id", &self.access_key_id)
            .field("secret_access_key", &"<redacted>")
            .field(
                "session_token",
                &self.session_token.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

/// A presigned request under construction.
#[derive(Debug, Clone)]
pub struct Presign<'a> {
    method: String,
    endpoint: &'a Endpoint,
    bucket: String,
    key: String,
    region: String,
    expires: u64,
    style: Option<AddressingStyle>,
    timestamp: Option<Timestamp>,
    headers: Vec<(String, String)>,
    query: Vec<(String, String)>,
}

impl<'a> Presign<'a> {
    /// Starts a request for `method` on `bucket`/`key`. An empty key
    /// addresses the bucket itself (for example `PUT` to create it, or
    /// `GET` to list it).
    pub fn new(method: &str, endpoint: &'a Endpoint, bucket: &str, key: &str) -> Self {
        Presign {
            method: method.to_ascii_uppercase(),
            endpoint,
            bucket: bucket.to_string(),
            key: key.to_string(),
            region: "us-east-1".into(),
            expires: 3600,
            style: None,
            timestamp: None,
            headers: Vec::new(),
            query: Vec::new(),
        }
    }

    /// Region used in the credential scope. Defaults to `us-east-1`, which
    /// is also what most S3-compatible servers expect.
    pub fn region(mut self, region: &str) -> Self {
        self.region = region.to_string();
        self
    }

    /// Lifetime in seconds (1 to [`MAX_EXPIRES`]). Defaults to one hour.
    pub fn expires(mut self, seconds: u64) -> Self {
        self.expires = seconds;
        self
    }

    /// Addressing style. Defaults to [`Endpoint::default_style`].
    pub fn style(mut self, style: AddressingStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Signing time. Defaults to [`Timestamp::now`].
    pub fn timestamp(mut self, ts: Timestamp) -> Self {
        self.timestamp = Some(ts);
        self
    }

    /// Adds a header that becomes part of the signature. The client using
    /// the URL must send exactly this header and value (for example
    /// `Content-Type` on an upload).
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    /// Adds a query parameter, such as `response-content-disposition`.
    pub fn query(mut self, name: &str, value: &str) -> Self {
        self.query.push((name.to_string(), value.to_string()));
        self
    }

    /// Signs the request and returns the URL.
    pub fn url(&self, creds: &Credentials) -> Result<String, Error> {
        if self.expires == 0 || self.expires > MAX_EXPIRES {
            return Err(Error::InvalidExpiry(self.expires));
        }
        if self.method.is_empty() || !self.method.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(Error::InvalidMethod(self.method.clone()));
        }
        if self.bucket.is_empty() || self.bucket.contains('/') {
            return Err(Error::InvalidBucket(format!("{:?}", self.bucket)));
        }
        let style = self.style.unwrap_or_else(|| self.endpoint.default_style());
        let host = self.endpoint.host_for(&self.bucket, style)?;
        let ts = self.timestamp.unwrap_or_else(Timestamp::now);
        let amz_date = ts.to_string();
        let date = ts.date_stamp();
        let scope = format!("{date}/{}/{SERVICE}/aws4_request", self.region);

        let path = match style {
            AddressingStyle::Path if self.key.is_empty() => {
                format!("/{}", uri_encode(&self.bucket, false))
            }
            AddressingStyle::Path => format!(
                "/{}/{}",
                uri_encode(&self.bucket, false),
                uri_encode(&self.key, true)
            ),
            AddressingStyle::VirtualHosted => format!("/{}", uri_encode(&self.key, true)),
        };

        // Signed headers: host plus any caller-supplied ones.
        let mut headers: Vec<(String, String)> = vec![("host".into(), host.clone())];
        for (name, value) in &self.headers {
            let lname = name.trim().to_ascii_lowercase();
            if lname.is_empty() || !lname.bytes().all(is_token_byte) {
                return Err(Error::InvalidHeader(format!("bad header name {name:?}")));
            }
            if lname == "host" {
                return Err(Error::InvalidHeader(
                    "host is derived from the endpoint".into(),
                ));
            }
            if value.contains(['\r', '\n']) {
                return Err(Error::InvalidHeader(format!(
                    "value of {name} contains a line break"
                )));
            }
            let canonical_value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            match headers.iter_mut().find(|(n, _)| *n == lname) {
                Some((_, v)) => {
                    v.push(',');
                    v.push_str(&canonical_value);
                }
                None => headers.push((lname, canonical_value)),
            }
        }
        headers.sort();
        let signed_headers = headers
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let canonical_headers: String = headers.iter().map(|(n, v)| format!("{n}:{v}\n")).collect();

        let mut params: Vec<(String, String)> = vec![
            ("X-Amz-Algorithm".into(), ALGORITHM.into()),
            (
                "X-Amz-Credential".into(),
                format!("{}/{scope}", creds.access_key_id),
            ),
            ("X-Amz-Date".into(), amz_date.clone()),
            ("X-Amz-Expires".into(), self.expires.to_string()),
            ("X-Amz-SignedHeaders".into(), signed_headers.clone()),
        ];
        if let Some(token) = &creds.session_token {
            params.push(("X-Amz-Security-Token".into(), token.clone()));
        }
        params.extend(self.query.iter().cloned());
        let mut encoded: Vec<(String, String)> = params
            .iter()
            .map(|(k, v)| (uri_encode(k, false), uri_encode(v, false)))
            .collect();
        encoded.sort();
        let canonical_query = encoded
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");

        let canonical_request = format!(
            "{}\n{path}\n{canonical_query}\n{canonical_headers}\n{signed_headers}\nUNSIGNED-PAYLOAD",
            self.method
        );
        let string_to_sign = format!(
            "{ALGORITHM}\n{amz_date}\n{scope}\n{}",
            hex(&Sha256::digest(canonical_request.as_bytes()))
        );
        let key = signing_key(&creds.secret_access_key, &date, &self.region);
        let signature = hex(&hmac(&key, string_to_sign.as_bytes()));

        Ok(format!(
            "{}://{host}{path}?{canonical_query}&X-Amz-Signature={signature}",
            self.endpoint.scheme()
        ))
    }
}

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(data);
    mac.finalize().into_bytes().to_vec()
}

fn signing_key(secret: &str, date: &str, region: &str) -> Vec<u8> {
    let k_date = hmac(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let k_region = hmac(&k_date, region.as_bytes());
    let k_service = hmac(&k_region, SERVICE.as_bytes());
    hmac(&k_service, b"aws4_request")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_key_matches_aws_documentation() {
        // "Examples of how to derive a signing key for Signature Version 4"
        // from the AWS General Reference (service iam, 2012-02-15).
        let k_date = hmac(b"AWS4wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", b"20120215");
        let k_region = hmac(&k_date, b"us-east-1");
        let k_service = hmac(&k_region, b"iam");
        let k_signing = hmac(&k_service, b"aws4_request");
        assert_eq!(
            hex(&k_signing),
            "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d"
        );
    }

    #[test]
    fn debug_redacts_secrets() {
        let c = Credentials::new("AKID", "very-secret").with_session_token("tok");
        let s = format!("{c:?}");
        assert!(s.contains("AKID"));
        assert!(!s.contains("very-secret"));
        assert!(!s.contains("tok\""));
    }
}

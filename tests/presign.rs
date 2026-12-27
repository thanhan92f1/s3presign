use s3presign::{AddressingStyle, Credentials, Endpoint, Error, Presign, Timestamp, MAX_EXPIRES};

fn ts(s: &str) -> Timestamp {
    Timestamp::parse(s).unwrap()
}

/// The query-string authentication example from the Amazon S3 API
/// reference ("Authenticating Requests: Using Query Parameters").
#[test]
fn matches_aws_documented_example() {
    let endpoint = Endpoint::parse("https://s3.amazonaws.com").unwrap();
    let creds = Credentials::new(
        "AKIAIOSFODNN7EXAMPLE",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
    );
    let url = Presign::new("GET", &endpoint, "examplebucket", "test.txt")
        .region("us-east-1")
        .expires(86_400)
        .timestamp(ts("20130524T000000Z"))
        .url(&creds)
        .unwrap();
    assert_eq!(
        url,
        "https://examplebucket.s3.amazonaws.com/test.txt\
         ?X-Amz-Algorithm=AWS4-HMAC-SHA256\
         &X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request\
         &X-Amz-Date=20130524T000000Z\
         &X-Amz-Expires=86400\
         &X-Amz-SignedHeaders=host\
         &X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
    );
}

#[test]
fn path_style_with_port_and_encoded_key() {
    let endpoint = Endpoint::parse("http://127.0.0.1:9000").unwrap();
    let creds = Credentials::new("minioadmin", "minioadmin");
    let url = Presign::new("put", &endpoint, "photos", "2026 trip/ảnh+1.jpg")
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    assert!(
        url.starts_with("http://127.0.0.1:9000/photos/2026%20trip/%E1%BA%A3nh%2B1.jpg?X-Amz-Algorithm=AWS4-HMAC-SHA256&"),
        "{url}"
    );
    assert!(url.contains("&X-Amz-Expires=3600&"));
    let sig = url.rsplit_once("X-Amz-Signature=").unwrap().1;
    assert_eq!(sig.len(), 64);
    assert!(sig
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
}

#[test]
fn signature_depends_on_method_key_and_time() {
    let endpoint = Endpoint::parse("https://s3.example.com").unwrap();
    let creds = Credentials::new("AKID", "SECRET");
    let base = |m: &str, k: &str, t: &str| {
        Presign::new(m, &endpoint, "bucket", k)
            .timestamp(ts(t))
            .url(&creds)
            .unwrap()
    };
    let a = base("GET", "a.txt", "20260101T000000Z");
    assert_eq!(
        a,
        base("GET", "a.txt", "20260101T000000Z"),
        "signing must be deterministic"
    );
    assert_ne!(a, base("PUT", "a.txt", "20260101T000000Z"));
    assert_ne!(a, base("GET", "b.txt", "20260101T000000Z"));
    assert_ne!(a, base("GET", "a.txt", "20260101T000001Z"));
}

#[test]
fn empty_key_addresses_the_bucket() {
    let endpoint = Endpoint::parse("http://192.0.2.10:9000").unwrap();
    let creds = Credentials::new("AKID", "SECRET");
    let url = Presign::new("PUT", &endpoint, "new-bucket", "")
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    assert!(
        url.starts_with("http://192.0.2.10:9000/new-bucket?"),
        "{url}"
    );

    let aws = Endpoint::aws("eu-west-1");
    let url = Presign::new("GET", &aws, "my-bucket", "")
        .region("eu-west-1")
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    assert!(
        url.starts_with("https://my-bucket.s3.eu-west-1.amazonaws.com/?"),
        "{url}"
    );
    assert!(url.contains("%2Feu-west-1%2Fs3%2Faws4_request"));
}

#[test]
fn signed_headers_and_extra_query() {
    let endpoint = Endpoint::parse("https://s3.example.com").unwrap();
    let creds = Credentials::new("AKID", "SECRET").with_session_token("FQoG/token+value=");
    let url = Presign::new("PUT", &endpoint, "bucket", "upload.png")
        .header("Content-Type", "  image/png ")
        .header("x-amz-meta-owner", "alice")
        .query(
            "response-content-disposition",
            "attachment; filename=\"a b.png\"",
        )
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    assert!(
        url.contains("X-Amz-SignedHeaders=content-type%3Bhost%3Bx-amz-meta-owner"),
        "{url}"
    );
    assert!(
        url.contains("X-Amz-Security-Token=FQoG%2Ftoken%2Bvalue%3D"),
        "{url}"
    );
    assert!(
        url.contains("response-content-disposition=attachment%3B%20filename%3D%22a%20b.png%22"),
        "{url}"
    );
    // Query parameters are sorted, and the signature is always last.
    let query = url.split_once('?').unwrap().1;
    let names: Vec<&str> = query
        .split('&')
        .map(|p| p.split_once('=').unwrap().0)
        .collect();
    let mut sorted = names[..names.len() - 1].to_vec();
    sorted.sort_unstable();
    assert_eq!(&names[..names.len() - 1], sorted.as_slice());
    assert_eq!(names.last(), Some(&"X-Amz-Signature"));
}

#[test]
fn header_order_and_case_do_not_matter() {
    let endpoint = Endpoint::parse("https://s3.example.com").unwrap();
    let creds = Credentials::new("AKID", "SECRET");
    let a = Presign::new("PUT", &endpoint, "bucket", "k")
        .header("Content-Type", "text/plain")
        .header("X-Amz-Meta-A", "1")
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    let b = Presign::new("PUT", &endpoint, "bucket", "k")
        .header("x-amz-meta-a", "1")
        .header("content-type", "text/plain")
        .timestamp(ts("20260101T000000Z"))
        .url(&creds)
        .unwrap();
    assert_eq!(a, b);
}

#[test]
fn rejects_invalid_input() {
    let endpoint = Endpoint::parse("https://s3.example.com").unwrap();
    let creds = Credentials::new("AKID", "SECRET");
    let p = || Presign::new("GET", &endpoint, "bucket", "k").timestamp(ts("20260101T000000Z"));

    assert_eq!(p().expires(0).url(&creds), Err(Error::InvalidExpiry(0)));
    assert_eq!(
        p().expires(MAX_EXPIRES + 1).url(&creds),
        Err(Error::InvalidExpiry(MAX_EXPIRES + 1))
    );
    assert!(p().expires(MAX_EXPIRES).url(&creds).is_ok());
    assert!(matches!(
        Presign::new("GE T", &endpoint, "bucket", "k").url(&creds),
        Err(Error::InvalidMethod(_))
    ));
    assert!(matches!(
        Presign::new("GET", &endpoint, "", "k").url(&creds),
        Err(Error::InvalidBucket(_))
    ));
    assert!(matches!(
        p().header("Host", "evil").url(&creds),
        Err(Error::InvalidHeader(_))
    ));
    assert!(matches!(
        p().header("Bad Name", "x").url(&creds),
        Err(Error::InvalidHeader(_))
    ));
    assert!(matches!(
        p().header("X-A", "a\r\nb").url(&creds),
        Err(Error::InvalidHeader(_))
    ));
    assert!(matches!(
        p().style(AddressingStyle::VirtualHosted)
            .url(&creds)
            .and_then(|_| Presign::new("GET", &endpoint, "Bad_Bucket", "k")
                .style(AddressingStyle::VirtualHosted)
                .url(&creds)),
        Err(Error::InvalidBucket(_))
    ));
}

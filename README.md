# s3presign

[![CI](https://github.com/thanhan92f1/s3presign/actions/workflows/ci.yml/badge.svg)](https://github.com/thanhan92f1/s3presign/actions/workflows/ci.yml)

Create presigned URLs for Amazon S3 and S3-compatible storage (MinIO, Ceph
RGW, Garage, Wasabi, Cloudflare R2, ...) from the command line, **offline**,
for any method: `GET`, `PUT`, `HEAD` or `DELETE`.

```console
$ export AWS_ACCESS_KEY_ID=... AWS_SECRET_ACCESS_KEY=...
$ s3presign put s3://uploads/report.csv --endpoint https://minio.example.com -e 1h
https://minio.example.com/uploads/report.csv?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=...&X-Amz-Signature=...

$ curl -T report.csv "$URL"
```

## Why

* `aws s3 presign` only creates **download** (GET) URLs. Handing someone an
  upload URL usually means writing a script against an SDK.
* `mc share upload` exists for MinIO but produces a POST policy form, not a
  plain `PUT` URL, and needs an alias configured against a reachable server.
* Presigning is pure computation (HMAC-SHA256 over a canonical request), so
  it should not need network access, an SDK or a running server. That also
  makes it handy in CI jobs and on air-gapped admin hosts.

s3presign is a small static binary (and a Rust library) that implements the
SigV4 query-string algorithm from the Amazon S3 API reference. Its output is
checked against AWS's published example and, in CI, against a real MinIO
server (create bucket, upload, HEAD, download, delete, expired and tampered
URLs).

## Install

Download an archive for Linux (x86_64, aarch64; static musl), macOS or
Windows from the [releases page](https://github.com/thanhan92f1/s3presign/releases)
and verify it:

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

Or build with Rust 1.74 or newer:

```sh
cargo install --git https://github.com/thanhan92f1/s3presign
```

## Usage

```text
s3presign [OPTIONS] <METHOD> <TARGET>

  METHOD   get | put | head | delete
  TARGET   s3://bucket/key   (s3://bucket/ addresses the bucket itself)

  -e, --expires <DURATION>      seconds, or 90s / 15m / 12h / 7d (max 7d) [default: 15m]
      --endpoint <URL>          [env: AWS_ENDPOINT_URL_S3, then AWS_ENDPOINT_URL]
      --region <REGION>         [env: AWS_REGION] [default: us-east-1]
      --profile <NAME>          [env: AWS_PROFILE] [default: default]
      --credentials-file <PATH> [env: AWS_SHARED_CREDENTIALS_FILE]
      --style <path|virtual>    default: virtual for *.amazonaws.com, path otherwise
  -H, --header <NAME: VALUE>    header the client must send, signed into the URL
  -q, --query <NAME=VALUE>      extra query parameter, e.g. response-content-disposition
      --curl                    print a ready-to-run curl command
```

Examples:

```sh
# Let a customer upload one file to MinIO for the next 30 minutes, and force
# the content type they must use.
s3presign put s3://inbox/acme/invoice.pdf --endpoint https://minio.example.com \
  -e 30m -H 'Content-Type: application/pdf'

# Download link on AWS that saves under a friendly file name.
s3presign get s3://my-bucket/exports/2026-12.csv --region eu-west-1 -e 7d \
  -q 'response-content-disposition=attachment; filename="december.csv"'

# Temporary credentials (STS / SSO) are picked up from AWS_SESSION_TOKEN.
s3presign head s3://my-bucket/big.iso

# Print a curl command instead of the URL.
s3presign delete s3://scratch/tmp.bin --endpoint http://192.0.2.10:9000 --curl
```

Credentials are read from `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and
`AWS_SESSION_TOKEN`, or else from the named profile in the shared
credentials file (`~/.aws/credentials`). They are deliberately not
accepted as command-line flags, which would leak into shell history and
process listings.

## Library

```rust
use s3presign::{Credentials, Endpoint, Presign};

fn upload_url() -> Result<String, s3presign::Error> {
    let endpoint = Endpoint::parse("https://minio.example.com")?;
    let creds = Credentials::new("AKID", "SECRET");
    Presign::new("PUT", &endpoint, "uploads", "a/b.txt")
        .expires(900)
        .header("Content-Type", "text/plain")
        .url(&creds)
}
```

The library has no I/O and two dependencies (`hmac`, `sha2`).

## Limitations

* Only SigV4 query-string signing with `UNSIGNED-PAYLOAD`. No SigV2, no
  SigV4A (multi-region access points), no POST policies.
* Profiles must contain static keys; `credential_process`, SSO and
  `role_arn` entries in `~/.aws/config` are not resolved. Export the
  temporary credentials into the environment instead.
* Endpoints with a path prefix (`https://example.com/s3/`) are not
  supported.
* The URL is only as valid as the clock it was signed with; a skewed clock
  produces URLs that are rejected or expire early.
* Anyone holding a presigned URL can use it until it expires. Keep lifetimes
  short, and sign `Content-Type` (`-H`) for uploads you will serve back.

## License

MIT, see [LICENSE](LICENSE).

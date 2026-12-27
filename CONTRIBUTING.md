# Contributing

Thanks for your interest in s3presign.

## Ground rules

* The library must stay free of I/O and keep its dependency list short
  (`hmac`, `sha2`). The CLI may use `clap`.
* Signing changes need a test with a known-good vector. Prefer vectors
  published by AWS; otherwise add a step to `tests/minio-roundtrip.sh` so a
  real server confirms the behaviour.
* Never commit real credentials. Use the AWS documentation keys
  (`AKIAIOSFODNN7EXAMPLE`) or obviously fake values, and `example.com` /
  `192.0.2.0/24` for endpoints.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

CI also runs the tests on Windows and Linux aarch64, checks the minimum
supported Rust version (1.74) and runs the MinIO round trip.

## Pull requests

Keep pull requests focused, describe the motivation, and update
`CHANGELOG.md` under "Unreleased".

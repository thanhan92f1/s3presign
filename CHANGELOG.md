# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-27

### Fixed

- Release workflow: macOS binaries are cross-compiled on Linux with
  cargo-zigbuild instead of waiting for macOS runners, which never picked
  up the v0.1.0 build, so v0.1.0 was never published. v0.1.1 is the first
  published release and has the same code.

## [0.1.0] - 2026-12-27

### Added

- `s3presign` command: `get|put|head|delete s3://bucket/key` with
  `--expires`, `--endpoint`, `--region`, `--style`, signed `-H` headers,
  extra `-q` query parameters and `--curl` output. Credentials come from the
  standard AWS environment variables or a profile in the shared credentials
  file.
- CI round trip against a real MinIO server, and release archives for Linux
  (x86_64, aarch64, static musl), macOS (x86_64, arm64) and Windows with
  SHA256SUMS.

- SigV4 query-string presigning (`Presign`) for any method, path-style and
  virtual-hosted addressing, signed headers, extra query parameters and
  session tokens, verified against the example in the Amazon S3 API
  reference.
- `Endpoint` parsing with IPv6 literals and default-port normalisation,
  `Timestamp` without a date/time dependency, `parse_duration`.

[Unreleased]: https://github.com/thanhan92f1/s3presign/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/thanhan92f1/s3presign/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/thanhan92f1/s3presign/releases/tag/v0.1.0

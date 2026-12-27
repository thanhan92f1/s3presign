# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- SigV4 query-string presigning (`Presign`) for any method, path-style and
  virtual-hosted addressing, signed headers, extra query parameters and
  session tokens, verified against the example in the Amazon S3 API
  reference.
- `Endpoint` parsing with IPv6 literals and default-port normalisation,
  `Timestamp` without a date/time dependency, `parse_duration`.

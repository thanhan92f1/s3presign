//! Offline AWS Signature Version 4 presigned URLs for Amazon S3 and
//! S3-compatible object storage (MinIO, Ceph RGW, Garage, Wasabi, R2, ...).
//!
//! The crate does no I/O: give it credentials, a target and a timestamp and
//! it returns the URL. It implements the query-string variant of SigV4
//! described in the Amazon S3 API reference ("Authenticating Requests: Using
//! Query Parameters"), with `UNSIGNED-PAYLOAD` as the payload hash.
//!
//! ```
//! use s3presign::{AddressingStyle, Credentials, Endpoint, Presign, Timestamp};
//!
//! let endpoint = Endpoint::parse("https://minio.example.com:9000").unwrap();
//! let creds = Credentials::new("AKIDEXAMPLE", "secret");
//! let url = Presign::new("PUT", &endpoint, "uploads", "reports/2026.csv")
//!     .region("us-east-1")
//!     .expires(900)
//!     .style(AddressingStyle::Path)
//!     .timestamp(Timestamp::parse("20260101T000000Z").unwrap())
//!     .url(&creds)
//!     .unwrap();
//! assert!(url.starts_with("https://minio.example.com:9000/uploads/reports/2026.csv?X-Amz-Algorithm="));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod duration;
mod encode;
mod endpoint;
mod error;
mod sigv4;
mod timestamp;

pub use duration::parse_duration;
pub use endpoint::{AddressingStyle, Endpoint};
pub use error::Error;
pub use sigv4::{Credentials, Presign, MAX_EXPIRES};
pub use timestamp::Timestamp;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use s3presign::{parse_duration, AddressingStyle, Credentials, Endpoint, Presign, Timestamp};

mod profile;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Method {
    Get,
    Put,
    Head,
    Delete,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Put => "PUT",
            Method::Head => "HEAD",
            Method::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Style {
    Path,
    Virtual,
}

/// Create presigned URLs for S3 and S3-compatible storage, offline.
///
/// Credentials come from AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY /
/// AWS_SESSION_TOKEN or from a profile in the shared credentials file.
#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// HTTP method the URL will be used with.
    #[arg(value_enum, ignore_case = true)]
    method: Method,

    /// Target as s3://bucket/key (s3://bucket/ for the bucket itself).
    target: String,

    /// Lifetime: seconds or a number with s, m, h or d (max 7d).
    #[arg(short, long, default_value = "15m")]
    expires: String,

    /// S3 endpoint URL (default: the AWS endpoint for the region).
    #[arg(long, env = "AWS_ENDPOINT_URL_S3")]
    endpoint: Option<String>,

    /// Region for the signature.
    #[arg(long, env = "AWS_REGION", default_value = "us-east-1")]
    region: String,

    /// Profile in the shared credentials file, used when no credentials are
    /// set in the environment.
    #[arg(long, env = "AWS_PROFILE", default_value = "default")]
    profile: String,

    /// Shared credentials file (default: ~/.aws/credentials).
    #[arg(long, env = "AWS_SHARED_CREDENTIALS_FILE")]
    credentials_file: Option<PathBuf>,

    /// Addressing style (default: virtual for amazonaws.com, path otherwise).
    #[arg(long, value_enum)]
    style: Option<Style>,

    /// Header the client must send, signed into the URL ("Name: value").
    /// Repeatable.
    #[arg(short = 'H', long = "header", value_name = "NAME: VALUE")]
    headers: Vec<String>,

    /// Extra query parameter ("name=value"), e.g.
    /// response-content-disposition=attachment. Repeatable.
    #[arg(short = 'q', long = "query", value_name = "NAME=VALUE")]
    query: Vec<String>,

    /// Print a ready-to-run curl command instead of the bare URL.
    #[arg(long)]
    curl: bool,

    /// Sign as of this time (YYYYMMDDTHHMMSSZ) instead of now.
    #[arg(long, hide = true)]
    date: Option<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("s3presign: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: &Cli) -> Result<String, String> {
    let (bucket, key) = parse_target(&cli.target)?;
    let endpoint_url = cli.endpoint.clone().or_else(|| {
        std::env::var("AWS_ENDPOINT_URL")
            .ok()
            .filter(|s| !s.is_empty())
    });
    let endpoint = match endpoint_url {
        Some(u) => Endpoint::parse(&u).map_err(|e| e.to_string())?,
        None => Endpoint::aws(&cli.region),
    };
    let creds = credentials(cli)?;
    let expires = parse_duration(&cli.expires).map_err(|e| e.to_string())?;

    let mut req = Presign::new(cli.method.as_str(), &endpoint, &bucket, &key)
        .region(&cli.region)
        .expires(expires);
    if let Some(style) = cli.style {
        req = req.style(match style {
            Style::Path => AddressingStyle::Path,
            Style::Virtual => AddressingStyle::VirtualHosted,
        });
    }
    if let Some(d) = &cli.date {
        req = req.timestamp(Timestamp::parse(d).map_err(|e| e.to_string())?);
    }
    let mut headers = Vec::new();
    for h in &cli.headers {
        let (name, value) = h
            .split_once(':')
            .ok_or_else(|| format!("header {h:?} must look like \"Name: value\""))?;
        req = req.header(name.trim(), value.trim());
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }
    for q in &cli.query {
        let (name, value) = q
            .split_once('=')
            .ok_or_else(|| format!("query parameter {q:?} must look like name=value"))?;
        req = req.query(name, value);
    }
    let url = req.url(&creds).map_err(|e| e.to_string())?;
    if !cli.curl {
        return Ok(url);
    }
    let mut cmd = String::from("curl --fail-with-body");
    match cli.method {
        Method::Get => cmd.push_str(" -o OUTPUT"),
        Method::Put => cmd.push_str(" -T FILE"),
        Method::Head => cmd.push_str(" -I"),
        Method::Delete => cmd.push_str(" -X DELETE"),
    }
    for (n, v) in headers {
        cmd.push_str(&format!(" -H {}", shell_quote(&format!("{n}: {v}"))));
    }
    cmd.push(' ');
    cmd.push_str(&shell_quote(&url));
    Ok(cmd)
}

fn parse_target(target: &str) -> Result<(String, String), String> {
    let rest = target
        .strip_prefix("s3://")
        .ok_or_else(|| format!("target {target:?} must start with s3://"))?;
    let (bucket, key) = rest.split_once('/').unwrap_or((rest, ""));
    if bucket.is_empty() {
        return Err(format!("target {target:?} has no bucket"));
    }
    Ok((bucket.to_string(), key.to_string()))
}

fn credentials(cli: &Cli) -> Result<Credentials, String> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    if let (Some(id), Some(secret)) = (env("AWS_ACCESS_KEY_ID"), env("AWS_SECRET_ACCESS_KEY")) {
        let mut c = Credentials::new(id, secret);
        if let Some(t) = env("AWS_SESSION_TOKEN") {
            c = c.with_session_token(t);
        }
        return Ok(c);
    }
    let path = match &cli.credentials_file {
        Some(p) => p.clone(),
        None => {
            let home = env("HOME")
                .or_else(|| env("USERPROFILE"))
                .ok_or("no credentials in the environment and no home directory to find ~/.aws/credentials")?;
            PathBuf::from(home).join(".aws").join("credentials")
        }
    };
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "no credentials in the environment (AWS_ACCESS_KEY_ID/AWS_SECRET_ACCESS_KEY) and cannot read {}: {e}",
            path.display()
        )
    })?;
    profile::lookup(&text, &cli.profile).ok_or_else(|| {
        format!(
            "profile {:?} in {} has no aws_access_key_id/aws_secret_access_key",
            cli.profile,
            path.display()
        )
    })
}

/// Single-quotes a string for POSIX shells.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        assert_eq!(
            parse_target("s3://b/k/x.txt").unwrap(),
            ("b".into(), "k/x.txt".into())
        );
        assert_eq!(parse_target("s3://b").unwrap(), ("b".into(), String::new()));
        assert_eq!(
            parse_target("s3://b/").unwrap(),
            ("b".into(), String::new())
        );
        assert!(parse_target("b/k").is_err());
        assert!(parse_target("s3:///k").is_err());
    }

    #[test]
    fn quoting() {
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn cli_definition_is_valid() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }
}

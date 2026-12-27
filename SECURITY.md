# Security policy

## Supported versions

Only the latest release receives security fixes.

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub's
[private vulnerability reporting](https://github.com/thanhan92f1/s3presign/security/advisories/new)
("Report a vulnerability" on the Security tab). Do not open a public issue.

Relevant issues include anything that leaks the secret key (for example in
error messages, `Debug` output or URLs), URLs that grant more than was asked
for (a different method, key, bucket or lifetime), and signing that can be
manipulated through crafted keys, headers or query parameters.

Please never include real credentials in a report.

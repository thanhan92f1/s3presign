#!/usr/bin/env bash
# End-to-end check against a real MinIO server: create a bucket, upload,
# inspect, download and delete an object using only presigned URLs.
set -euo pipefail

bin=${1:?usage: minio-roundtrip.sh path/to/s3presign}
bucket=presign-ci-$RANDOM
key='folder with spaces/ảnh+1.txt'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
printf 'hello from s3presign %s\n' "$(date -u +%s)" > "$work/in.txt"

step() { printf '\n== %s\n' "$*"; }

step "create bucket with a presigned PUT on the bucket"
curl --fail-with-body -sS -X PUT "$("$bin" put "s3://$bucket/")"

step "upload with a signed Content-Type"
url=$("$bin" put "s3://$bucket/$key" -H 'Content-Type: text/plain' -e 5m)
curl --fail-with-body -sS -T "$work/in.txt" -H 'Content-Type: text/plain' "$url"

step "the signature must cover Content-Type"
url=$("$bin" put "s3://$bucket/$key" -H 'Content-Type: text/plain')
code=$(curl -sS -o /dev/null -w '%{http_code}' -T "$work/in.txt" -H 'Content-Type: image/png' "$url")
[ "$code" = 403 ] || { echo "expected 403 for a mismatched header, got $code"; exit 1; }

step "HEAD"
curl --fail-with-body -sS -I "$("$bin" head "s3://$bucket/$key")" | tee "$work/head.txt"
grep -qi '^content-type: text/plain' "$work/head.txt"

step "GET with response-content-disposition"
url=$("$bin" get "s3://$bucket/$key" -q 'response-content-disposition=attachment; filename="x.txt"')
curl --fail-with-body -sS -D "$work/get-headers.txt" -o "$work/out.txt" "$url"
cmp "$work/in.txt" "$work/out.txt"
grep -qi '^content-disposition: attachment' "$work/get-headers.txt"

step "--curl output runs as printed"
cmd=$("$bin" get "s3://$bucket/$key" --curl)
eval "${cmd/OUTPUT/$work/out2.txt}"
cmp "$work/in.txt" "$work/out2.txt"

step "an expired URL is rejected"
url=$("$bin" get "s3://$bucket/$key" -e 1s --date 20200101T000000Z)
code=$(curl -sS -o /dev/null -w '%{http_code}' "$url")
[ "$code" = 403 ] || { echo "expected 403 for an expired URL, got $code"; exit 1; }

step "a wrong secret is rejected"
url=$(AWS_SECRET_ACCESS_KEY=wrong "$bin" get "s3://$bucket/$key")
code=$(curl -sS -o /dev/null -w '%{http_code}' "$url")
[ "$code" = 403 ] || { echo "expected 403 for a bad signature, got $code"; exit 1; }

step "DELETE object and bucket"
curl --fail-with-body -sS -X DELETE "$("$bin" delete "s3://$bucket/$key")"
curl --fail-with-body -sS -X DELETE "$("$bin" delete "s3://$bucket/")"

echo
echo "all MinIO round-trip checks passed"

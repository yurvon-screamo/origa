#!/usr/bin/env bash
# Sourced by the cargo steps of origa_ui/Dockerfile. Enables the S3 backend
# of sccache when both BuildKit secrets are present and non-empty; otherwise
# leaves the wrapper on the local disk cache (SCCACHE_DIR). Never `set -u`
# here: the caller's shell is the build shell.
key_id_file=/run/secrets/sccache_key_id
secret_file=/run/secrets/sccache_secret
if [ -s "$key_id_file" ] && [ -s "$secret_file" ]; then
	export SCCACHE_S3_KEY_ID
	SCCACHE_S3_KEY_ID="$(tr -d '[:space:]' <"$key_id_file")"
	export SCCACHE_S3_SECRET_ACCESS_KEY
	SCCACHE_S3_SECRET_ACCESS_KEY="$(tr -d '[:space:]' <"$secret_file")"
	# Same bucket and endpoint as .github/actions/setup-rust.
	export SCCACHE_BUCKET=origa-sccache
	export SCCACHE_ENDPOINT=https://t3.storage.dev
	export SCCACHE_REGION=auto
	# S3-compatible backends reject the trailing CRC32 the recent AWS SDKs
	# send by default.
	export AWS_REQUEST_CHECKSUM_CALCULATION=when_required
	export AWS_RESPONSE_CHECKSUM_CALCULATION=when_required
	export CARGO_INCREMENTAL=0
	echo "sccache: S3 backend enabled (bucket ${SCCACHE_BUCKET})"
else
	echo "sccache: no S3 credentials mounted — disk cache only"
fi

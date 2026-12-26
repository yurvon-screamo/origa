#!/usr/bin/env bash
# Sourced by the cargo steps of origa_ui/Dockerfile. Enables the S3 backend
# of sccache when both BuildKit secrets are present and non-empty; otherwise
# leaves the wrapper on the local disk cache (SCCACHE_DIR). The cache is an
# optimization: when the S3 server does not start, the build continues on
# the disk cache instead of failing. Never `set -u` here: the caller's
# shell is the build shell.
key_id_file="${SCCACHE_SECRETS_DIR:-/run/secrets}/sccache_key_id"
secret_file="${SCCACHE_SECRETS_DIR:-/run/secrets}/sccache_secret"
if [ -s "$key_id_file" ] && [ -s "$secret_file" ]; then
	# The same variable names as .github/actions/setup-rust: the S3 client
	# reads the AWS_* pair, and the host CI jobs are the known-good setup.
	export AWS_ACCESS_KEY_ID
	AWS_ACCESS_KEY_ID="$(tr -d '[:space:]' <"$key_id_file")"
	export AWS_SECRET_ACCESS_KEY
	AWS_SECRET_ACCESS_KEY="$(tr -d '[:space:]' <"$secret_file")"
	export SCCACHE_BUCKET=origa-sccache
	export SCCACHE_ENDPOINT=https://t3.storage.dev
	export SCCACHE_REGION=auto
	# S3-compatible backends reject the trailing CRC32 the recent AWS SDKs
	# send by default.
	export AWS_REQUEST_CHECKSUM_CALCULATION=when_required
	export AWS_RESPONSE_CHECKSUM_CALCULATION=when_required
	if sccache --show-stats >/dev/null 2>&1; then
		# Incremental units are not cacheable and poison the bucket for
		# everyone sharing it; the host sets the same flag. No `exit` or
		# `return` here: this file is sourced by the build shell, and an
		# exit would end the RUN step before cargo ever ran (the font
		# guard at the end of the image was the only thing that noticed).
		export CARGO_INCREMENTAL=0
		echo "sccache: S3 backend enabled (bucket ${SCCACHE_BUCKET})"
	else
		unset SCCACHE_BUCKET SCCACHE_ENDPOINT SCCACHE_REGION
		unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY
		echo "sccache: S3 backend did not start — disk cache only"
	fi
else
	echo "sccache: no S3 credentials mounted — disk cache only"
fi

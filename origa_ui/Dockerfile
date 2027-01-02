# syntax=docker/dockerfile:1.4

ARG TRUNK_VERSION=0.21.14
# Keep in sync with the trunk@ pin in .github/actions/setup-frontend
# (CI installs this same release via cargo-binstall; that file carries
# the mirrored comment). docker.yml builds with no-cache, so the curl
# below runs on every image build — hence the --retry flags on it.

FROM ubuntu:26.04 AS builder

SHELL ["/bin/bash", "-o", "pipefail", "-c"]

ARG TRUNK_VERSION
ARG TAILWINDCSS_VERSION=3.4.17

ARG ORIGA_VERSION=dev
ARG ORIGA_COMMIT=unknown
ARG ORIGA_BUILD_DATE=unknown
ARG ORIGA_CDN_BASE_URL
ARG ORIGA_CDN_REGION=auto
ARG TRAILBASE_URL=http://localhost:8080
ARG ORIGA_API_URL

ENV ORIGA_VERSION=${ORIGA_VERSION}
ENV ORIGA_COMMIT=${ORIGA_COMMIT}
ENV ORIGA_BUILD_DATE=${ORIGA_BUILD_DATE}
ENV ORIGA_CDN_BASE_URL=${ORIGA_CDN_BASE_URL}
ENV ORIGA_CDN_REGION=${ORIGA_CDN_REGION}
ENV TRAILBASE_URL=${TRAILBASE_URL}
ENV ORIGA_API_URL=${ORIGA_API_URL}

ENV DEBIAN_FRONTEND=noninteractive

RUN apt-get update && apt-get install -y --no-install-recommends \
    binaryen \
    build-essential \
    ca-certificates \
    clang \
    curl \
    libssl-dev \
    lld \
    nodejs \
    npm \
    pkg-config \
    protobuf-compiler \
    && rm -rf /var/lib/apt/lists/* \
    && curl --retry 5 --retry-delay 2 --retry-all-errors -fsSL https://github.com/mozilla/sccache/releases/download/v0.20.1/sccache-v0.20.1-x86_64-unknown-linux-musl.tar.gz | tar xz \
    && mv sccache-v0.20.1-x86_64-unknown-linux-musl/sccache /usr/local/bin/ \
    && chmod +x /usr/local/bin/sccache

ENV RUSTC_WRAPPER=sccache
ENV SCCACHE_DIR=/sccache

# Shared compile cache with the host CI jobs (setup-rust): the same bucket,
# the same sccache version, the same toolchain pin. The local /sccache
# cache mount dies with the runner and the registry build cache never
# exports it, so every PR rebuilt the dependency tree from scratch (deps
# 137 s + origa/origa_ui 370 s + trunk 471 s, 25.12.2026). The S3
# credentials arrive as BuildKit secrets and never enter a layer; without
# them (a local build, a fork, dependabot) the wrapper keeps the disk-only
# behaviour. CARGO_INCREMENTAL=0 matches the host: incremental units are
# not cacheable and poison the bucket for everyone.
COPY origa_ui/sccache-env.sh /usr/local/bin/sccache-env.sh
RUN chmod +x /usr/local/bin/sccache-env.sh

# Toolchain version from rust-toolchain.toml — the same carrier rustup and
# .github/actions/setup-rust read (the RUST_VERSION ARG was a second,
# silently drifting source). COPY must precede the rustup install: the file
# also governs every later cargo step in the image via rustup's lookup.
COPY rust-toolchain.toml /rust-toolchain.toml
RUN curl --retry 5 --retry-delay 2 --retry-all-errors --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain "$(sed -n 's/^channel *= *"\(.*\)"/\1/p' /rust-toolchain.toml)"
ENV PATH="/root/.cargo/bin:${PATH}"

WORKDIR /app

RUN rustup target add wasm32-unknown-unknown && \
    curl --retry 5 --retry-delay 2 --retry-all-errors -fsSL https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz \
    | tar -xzf - -C /usr/local/bin

RUN npm install -g tailwindcss@${TAILWINDCSS_VERSION} \
    && tailwindcss --help > /dev/null

# Copy ALL workspace Cargo.toml files (required for workspace resolution)
COPY Cargo.toml Cargo.lock ./
COPY utils/Cargo.toml ./utils/
COPY tauri/Cargo.toml ./tauri/
COPY tauri-plugin-aswebauth/Cargo.toml ./tauri-plugin-aswebauth/
COPY origa/Cargo.toml ./origa/
COPY origa_ui/Cargo.toml ./origa_ui/
COPY origa_ui/stage_fonts/Cargo.toml ./origa_ui/stage_fonts/
COPY origa_landing/Cargo.toml ./origa_landing/
COPY origa_backend/Cargo.toml ./origa_backend/
COPY .cargo .cargo

# Dummy source for ALL workspace members
RUN mkdir -p origa/src && echo "pub fn dummy() {}" > origa/src/lib.rs && \
    mkdir -p origa_ui/src && echo "pub fn dummy() {}" > origa_ui/src/lib.rs && \
    echo "fn main() {}" > origa_ui/src/main.rs && \
    mkdir -p origa_ui/stage_fonts/src && echo "fn main() {}" > origa_ui/stage_fonts/src/main.rs && \
    mkdir -p utils/src && echo "pub fn dummy() {}" > utils/src/lib.rs && \
    mkdir -p tauri/src && echo "pub fn dummy() {}" > tauri/src/lib.rs && \
    mkdir -p tauri-plugin-aswebauth/src && echo "pub fn dummy() {}" > tauri-plugin-aswebauth/src/lib.rs && \
    echo "fn main() {}" > tauri-plugin-aswebauth/build.rs && \
    mkdir -p origa_landing/src && echo "pub fn dummy() {}" > origa_landing/src/lib.rs && \
    echo "fn main() {}" > origa_landing/src/main.rs && \
    echo "fn main() {}" > origa_landing/build.rs && \
    mkdir -p origa_backend/src && echo "pub fn dummy() {}" > origa_backend/src/lib.rs && \
    echo "fn main() {}" > origa_backend/src/main.rs

# Dummy build - only origa_ui (wasm)
RUN --mount=type=cache,target=/sccache,sharing=locked \
    --mount=type=cache,target=/root/.cargo/registry,sharing=locked \
    --mount=type=secret,id=sccache_key_id \
    --mount=type=secret,id=sccache_secret \
    set -eux; . /usr/local/bin/sccache-env.sh; \
    cargo build --release -p origa_ui --target wasm32-unknown-unknown && \
    rm -rf origa origa_ui && \
    sccache --show-stats

# Real source
COPY origa ./origa
COPY origa_ui ./origa_ui
COPY build_defaults.rs ./

# Point the build scripts' corpus root (ORIGA_CDN_DIR override of the
# cdn_dir() contract mirrored from origa::corpus::cdn_dir, corpus migration
# #912) at the fonts staged below — a container has no seeded machine-local
# corpus, the only corpus content it needs is the font subsets.
ENV ORIGA_CDN_DIR=/app/cdn

# Stage brand fonts for the web build. The corpus is machine-local state
# outside the repository (and outside the Docker context), so without this
# step FONT_FILES compiles empty and font_face.rs silently degrades to system
# fallback typography (the bug this fixes). The canonical filename list lives
# in the FONTS block of end2end/cdn-manifest.txt (refreshed by
# scripts/subset_fonts.py; guarded by the font_face.rs manifest test),
# filenames are content-hashed, so the CDN URLs are immutable and a layer
# built from them is cache-safe. The fallback base mirrors build.rs
# resolve_cdn() (DEFAULT_CDN in build_defaults.rs). curl --fail turns a
# missing CDN file into a failed build — loud instead of the silent
# degradation this step exists to prevent (ADR-028 staging pattern, Tauri
# already gets its fonts from the local corpus).
COPY end2end/cdn-manifest.txt ./end2end/cdn-manifest.txt

# pipefail comes from the SHELL instruction above (bash); POSIX set lacks the
# flag (hadolint SC3040).
RUN set -eux; \
    cdn_base="${ORIGA_CDN_BASE_URL:-https://s3.origa.jp}"; \
    mkdir -p "${ORIGA_CDN_DIR}/fonts"; \
    sed -n '/# FONTS-START/,/# FONTS-END/p' end2end/cdn-manifest.txt \
      | grep '\.woff2$' \
      | while read -r rel; do \
          curl --retry 5 --retry-delay 2 --retry-all-errors --fail -sS \
            -o "${ORIGA_CDN_DIR}/fonts/$(basename "$rel")" "${cdn_base}/${rel}"; \
        done

# Real build - origa + origa_ui (wasm)
RUN --mount=type=cache,target=/sccache,sharing=locked \
    --mount=type=cache,target=/root/.cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,sharing=locked \
    --mount=type=secret,id=sccache_key_id \
    --mount=type=secret,id=sccache_secret \
    set -eux; . /usr/local/bin/sccache-env.sh; \
    rm -rf /app/target/wasm32-unknown-unknown/release/.fingerprint/origa* && \
    rm -rf /app/target/wasm32-unknown-unknown/release/deps/origa* && \
    rm -rf /app/target/wasm32-unknown-unknown/release/deps/liboriga* && \
    rm -rf /app/target/wasm32-unknown-unknown/release/build/origa* && \
    cargo build --release -p origa --target wasm32-unknown-unknown && \
    cargo build --release -p origa_ui --target wasm32-unknown-unknown && \
    sccache --show-stats

# Trunk build
WORKDIR /app/origa_ui

RUN --mount=type=cache,target=/root/.cargo/registry,sharing=locked \
    --mount=type=cache,target=/app/target,sharing=locked \
    --mount=type=cache,target=/root/.cache/trunk,sharing=locked \
    --mount=type=secret,id=sccache_key_id \
    --mount=type=secret,id=sccache_secret \
    set -eux; . /usr/local/bin/sccache-env.sh; \
    trunk build --release --dist dist && \
    sccache --show-stats

# Post-build guard: the staging above is only meaningful if the subsets made
# it through build.rs -> public/fonts -> trunk copy-dir into the distribution
# (copy-dir href="public" mirrors the folder as dist/public/, not dist/).
# An empty dir or an empty FONT_FILES registry would mean the build silently
# degraded to system fallback typography again (the exact bug this file
# fixes) — fail loudly instead.
# pipefail comes from the SHELL instruction above (bash); POSIX set lacks the
# flag (hadolint SC3040).
RUN set -eu; \
    expected=$(sed -n '/# FONTS-START/,/# FONTS-END/p' ../end2end/cdn-manifest.txt \
      | grep -c '\.woff2$'); \
    staged=$(find dist/public/fonts -name '*.woff2' 2>/dev/null | wc -l || true); \
    if [ "$staged" -lt "$expected" ]; then \
      echo "FAIL: expected >= ${expected} woff2 in dist/public/fonts, found ${staged}" >&2; \
      exit 1; \
    fi; \
    if ! grep -q "cormorant-garamond" dist/*.wasm 2>/dev/null; then \
      echo "FAIL: FONT_FILES registry is empty in the built wasm" >&2; \
      exit 1; \
    fi; \
    echo "Fonts staged into dist/public/fonts: ${staged}/${expected}+, registry present in wasm"

# Stage: static THP-disable launcher, built separately so Rust/WASM rebuilds
# don't invalidate it (see origa_ui/thp_off.c for the rationale).
FROM alpine:3.24 AS thp_off

# hadolint ignore=DL3018
RUN apk add --no-cache gcc musl-dev

COPY origa_ui/thp_off.c /tmp/thp_off.c

RUN gcc -O2 -Wall -Wextra -s -static -o /tmp/thp_off /tmp/thp_off.c

# Static: the application UI alone on its own host (app.origa.jp, task
# origa#3581). nginx serves the trunk dist with an SPA fallback; no
# TrailBase binary, no entrypoint machinery. Railway injects PORT.
FROM nginx:1.27-alpine AS static

COPY --from=builder /app/origa_ui/dist /usr/share/nginx/html

# hadolint ignore=SC2016
RUN printf '%s\n' \
      'server {' \
      '  listen 8080;' \
      '  server_name _;' \
      '  root /usr/share/nginx/html;' \
      '  location / { try_files $uri $uri/ /index.html; }' \
      '  location ~* \.(wasm|js|css)$ { expires 1y; add_header Cache-Control "public, immutable"; try_files $uri =404; }' \
      '}' > /etc/nginx/conf.d/default.conf

EXPOSE 8080

CMD ["sh", "-c", "sed -i \"s/listen 8080/listen ${PORT:-8080}/\" /etc/nginx/conf.d/default.conf && exec nginx -g \"daemon off;\""]

# Runtime: official TrailBase release artifacts + SPA static files.
# TrailBase publishes no official Docker image, so the runtime stage
# assembles the official release artifacts on alpine (same layout as
# upstream's own image): static musl `trail` binary.
# NOTE: the upstream auth-UI WASM component is intentionally NOT shipped.
# Origa serves its own SPA (public-dir) and talks to the core API; the
# component costs ~250 MB of resident memory (wasmtime engine + JIT
# compilation on every boot) and is only needed for TrailBase's own
# admin/auth UI, which this deployment does not expose.
FROM alpine:3.24

ARG TRAILBASE_VERSION=v0.35.10

USER root
WORKDIR /app

# hadolint ignore=DL3018
RUN apk add --no-cache tini curl sqlite aws-cli ca-certificates unzip

ADD https://github.com/trailbaseio/trailbase/releases/download/${TRAILBASE_VERSION}/trailbase_${TRAILBASE_VERSION}_x86_64_linux.zip /tmp/trail.zip

RUN unzip -o /tmp/trail.zip -d /app \
 && rm -f /app/CHANGELOG.md /app/LICENSE /tmp/trail.zip \
 && chmod +x /app/trail \
 && adduser -D trailbase \
 && chown -R trailbase:trailbase /app

ARG ORIGA_CDN_BASE_URL
ENV ORIGA_CDN_BASE_URL=${ORIGA_CDN_BASE_URL}

COPY --from=builder /app/origa_ui/dist /app/public

# THP-disable launcher (activated by THP_DISABLE=1, see entrypoint.sh)
COPY --from=thp_off /tmp/thp_off /app/thp_off

# Backup machinery: GFS-rotation script, custom entrypoint (crond + trail), crontab
# GeoIP provisioning for log geo enrichment (see geoip.sh)
COPY origa_ui/backup.sh     /app/backup.sh
COPY origa_ui/geoip.sh      /app/geoip.sh
COPY origa_ui/entrypoint.sh /app/entrypoint.sh
COPY origa_ui/crontab       /app/crontab
RUN chmod +x /app/backup.sh /app/entrypoint.sh /app/geoip.sh /app/thp_off \
 && chmod 600 /app/crontab \
 && chown trailbase:trailbase /app/backup.sh /app/entrypoint.sh /app/geoip.sh /app/crontab /app/thp_off

USER trailbase

ENV BACKUP_BUCKET_PATH=trailbase

EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD ["curl", "--fail", "http://localhost:8080/api/healthcheck"]

ENTRYPOINT ["tini", "--", "/app/entrypoint.sh"]
CMD ["/app/trail", "run", "--address", "0.0.0.0:8080", "--public-dir", "/app/public", "--spa"]

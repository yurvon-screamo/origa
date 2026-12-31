# origa-backend: Railway image (root directory of the service = repository root,
# build context = origa_backend/ is NOT used; see the compose in the repo root
# notes). Build from the repository root:
#   docker build -f origa_backend/Dockerfile -t origa-backend .
FROM rust:1-slim AS build
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates g++ gcc libc6-dev pkg-config libssl-dev perl \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/build/target \
    cargo build --release -p origa_backend --bin origa-backend \
    && cp /build/target/release/origa-backend /usr/local/bin/origa-backend

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libstdc++6 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /usr/local/bin/origa-backend /usr/local/bin/origa-backend
EXPOSE 8787
ENTRYPOINT ["/usr/local/bin/origa-backend"]

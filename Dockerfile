# syntax=docker/dockerfile:1
# Dockerfile — stmary-server multi-stage build (RUST_REBUILD_PLAN §10.2):
# a Rust builder compiles the release binary, then it lands in a minimal
# Debian runtime image. The wasm web crate is NOT part of this image.

FROM rust:1.100 AS builder
WORKDIR /app
# Copy manifests first so dependency compilation caches on source changes.
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release -p stmary-server

FROM debian:bookworm-slim AS runtime
# ca-certificates kept for any future native-roots need; the server itself
# uses rustls with bundled webpki roots, so TLS works without it too.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/stmary-server /usr/local/bin/stmary-server
ENV PORT=3000 \
    RUST_LOG=info
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/stmary-server"]

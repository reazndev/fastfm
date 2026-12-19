# The web UI, which the server embeds at compile time.
FROM node:24-bookworm-slim AS web
COPY --from=oven/bun:1.5.0@sha256:01967713f1169462f5d7a800801b3371a1061262bb44b9425a9049cee5d8eed8 /usr/local/bin/bun /usr/local/bin/bun
WORKDIR /src/web
COPY web/package.json web/bun.lock ./
COPY web/vendor/ vendor/
RUN sha256sum -c vendor/SHA256SUMS && bun install --frozen-lockfile
COPY web/ ./
RUN bun run build

# The server binary.
FROM rust:1-bookworm AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates/ crates/
COPY migrations/ migrations/
COPY --from=web /src/web/dist/ web/dist/
RUN cargo build --release --locked -p lfm-mirror \
    && cp target/release/lfm-mirror /usr/local/bin/lfm-mirror

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /data lfm \
    && mkdir /data && chown lfm /data
COPY --from=server /usr/local/bin/lfm-mirror /usr/local/bin/lfm-mirror
USER lfm
WORKDIR /data
ENV LFM_DATA_DIR=/data \
    SQLITE_TMPDIR=/data \
    LFM_BIND=0.0.0.0:3055 \
    RUST_LOG=info
VOLUME /data
EXPOSE 3055
HEALTHCHECK --interval=30s --timeout=3s --start-period=5m \
    CMD curl -fsS http://127.0.0.1:3055/healthz || exit 1
ENTRYPOINT ["/usr/local/bin/lfm-mirror"]

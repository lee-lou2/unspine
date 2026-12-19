# syntax=docker/dockerfile:1

# Builder uses Rust 1.x on Debian Bookworm to match the runtime glibc
# and satisfy pinned crate MSRVs (e.g. zip 9.10 requires Rust >= 1.89).
FROM rust:1-slim-bookworm AS builder

WORKDIR /src

# aws-lc-sys (via reqwest/rustls) requires cmake and a C toolchain at build time.
RUN apt-get update \
    && apt-get install -y --no-install-recommends cmake build-essential \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked -p unspine-app --bin unspine \
    && strip /src/target/release/unspine

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        poppler-utils \
        fonts-noto-cjk \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 unspine \
    && useradd --system --uid 10001 --gid unspine --home-dir /data --shell /usr/sbin/nologin unspine \
    && mkdir -p /data/cache /data/jobs \
    && chown -R unspine:unspine /data

COPY --from=builder /src/target/release/unspine /usr/local/bin/unspine

ENV UNSPINE_DATA_DIR=/data/jobs
ENV UNSPINE_CACHE_DIR=/data/cache
ENV UNSPINE_HOST=0.0.0.0
ENV UNSPINE_PORT=8787
WORKDIR /data
USER unspine

EXPOSE 8787

ENTRYPOINT ["unspine"]
CMD ["serve", "--host", "0.0.0.0", "--port", "8787"]

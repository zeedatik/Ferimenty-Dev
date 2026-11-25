# syntax=docker/dockerfile:1
FROM rust:1.99.1-slim-bookworm AS builder
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential cmake pkg-config \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates crates
COPY deploy/profiles deploy/profiles
COPY docs/02-playbook-escenas-png.md docs/02-playbook-escenas-png.md
ARG CARGO_BUILD_JOBS=2
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --locked --release --jobs "${CARGO_BUILD_JOBS}" -p ferimenty \
    && install -m 0755 target/release/ferimenty /usr/local/bin/ferimenty \
    && cargo clean

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates chromium curl ffmpeg fonts-liberation fonts-noto-core procps \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 ferimenty \
    && useradd --uid 10001 --gid 10001 --no-create-home ferimenty \
    && install -d -o 10001 -g 10001 /data \
    && ffmpeg -hide_banner -filters | grep -qw subtitles

FROM runtime AS app
COPY --from=builder /usr/local/bin/ferimenty /usr/local/bin/ferimenty
WORKDIR /opt/ferimenty
COPY front front
COPY deploy/profiles/docker.toml docker.toml
COPY deploy/profiles/docker-smoke.toml docker-smoke.toml
ENV HOME=/tmp
USER 10001:10001
ENTRYPOINT ["ferimenty"]
CMD ["serve", "--profile", "docker.toml"]

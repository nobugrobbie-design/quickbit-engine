# syntax=docker/dockerfile:1.7

FROM rust:1-bookworm AS builder

WORKDIR /app
ENV CARGO_TERM_COLOR=always

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --locked --release -p quickbit-engine-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home quickbit

COPY --from=builder /app/target/release/quickbit-engine-server /usr/local/bin/quickbit-engine-server

USER quickbit
ENV BIND=0.0.0.0:8080 \
    RUST_LOG=info,actix_web=info
EXPOSE 8080

ENTRYPOINT ["quickbit-engine-server"]

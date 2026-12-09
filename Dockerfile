# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS build
WORKDIR /src
COPY server/Cargo.toml ./Cargo.toml
COPY server/src ./src
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --uid 10001 appuser \
    && mkdir -p /app/static /data \
    && chown -R appuser:appuser /app /data

COPY --from=build /src/target/release/statement-server /app/statement-server
COPY static/ /app/static/

ENV PORT=8000 \
    DATA_DIR=/data \
    STATIC_DIR=/app/static

USER appuser
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8000/health || exit 1

CMD ["/app/statement-server"]

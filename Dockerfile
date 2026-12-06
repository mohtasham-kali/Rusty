# Multi-stage hardened container for Rusty + FastAPI + RustyFirewallMiddleware
FROM rust:1.85-bookworm AS builder

WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends python3-dev && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock pyproject.toml ./
COPY rusty-core ./rusty-core
COPY rusty-cli ./rusty-cli
COPY rusty-pm ./rusty-pm
COPY rusty-py-bridge ./rusty-py-bridge

RUN cargo build --release --locked -p rusty-core -p rusty-cli -p rusty-pm

FROM python:3.13-slim-bookworm AS runtime

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    LD_LIBRARY_PATH=/usr/local/lib

RUN groupadd --gid 10001 rusty && useradd --uid 10001 --gid 10001 --create-home rusty

WORKDIR /app

COPY --from=builder /app/target/release/rusty /usr/local/bin/rusty
COPY --from=builder /app/target/release/rusty-pm /usr/local/bin/rusty-pm
COPY --from=builder /app/target/release/librusty_core.so /usr/local/lib/librusty_core.so
COPY rusty-py-bridge /opt/rusty-py-bridge

RUN ldconfig && \
    pip install --no-cache-dir fastapi uvicorn /opt/rusty-py-bridge

USER 10001:10001
EXPOSE 8000

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD python -c "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/health')" || exit 1

CMD ["python", "-m", "uvicorn", "server:app", "--host", "0.0.0.0", "--port", "8000"]


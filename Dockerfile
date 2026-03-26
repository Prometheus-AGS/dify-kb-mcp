# ─────────────────────────────────────────────────────────────────────────────
# Stage 1: Builder
# ─────────────────────────────────────────────────────────────────────────────
FROM rust:1.87-slim-bookworm AS builder

WORKDIR /build

# Cache dependency compilation separately from source
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main(){}' > src/main.rs \
    && cargo build --release \
    && rm -rf src

# Build the real source
COPY src ./src
RUN touch src/main.rs && cargo build --release

# ─────────────────────────────────────────────────────────────────────────────
# Stage 2: Runtime
# ─────────────────────────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

# TLS root certificates (required for HTTPS calls to Dify)
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /build/target/release/dify-kb-mcp /usr/local/bin/dify-kb-mcp

# Config is mounted at runtime — do not bake credentials into the image
VOLUME ["/app/config"]

# HTTP mode by default in Docker
EXPOSE 3456

ENV DIFY_MCP_HOST=0.0.0.0
ENV DIFY_MCP_PORT=3456
ENV DIFY_KB_MCP_CONFIG=/app/config/config.toml

ENTRYPOINT ["/usr/local/bin/dify-kb-mcp"]
CMD ["--http"]

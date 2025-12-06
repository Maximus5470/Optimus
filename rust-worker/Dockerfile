# Rust Worker Dockerfile - Native Execution Mode
# This container runs the Rust worker with native Java execution (no nested Docker)
FROM rust:1.83-slim as builder

# Install dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    capnproto \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy manifests
COPY Cargo.toml Cargo.lock ./
COPY build.rs ./

# Copy source
COPY src ./src

# Build release
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install runtime dependencies + Java for native execution
RUN apt-get update && apt-get install -y \
    ca-certificates \
    openjdk-17-jdk-headless \
    && rm -rf /var/lib/apt/lists/*

# Set JAVA_HOME
ENV JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
ENV PATH="${JAVA_HOME}/bin:${PATH}"

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/worker /app/worker

# Create work directory for Java compilation/execution
RUN mkdir -p /app/work && chmod 755 /app/work

# Run as non-root
RUN useradd -m -u 1000 worker && chown -R worker:worker /app
USER worker

# Configure for native execution by default
ENV USE_NATIVE_EXECUTION=true
ENV AUTO_SCALE_WORKERS=true
ENV MIN_WORKERS=4

CMD ["/app/worker"]

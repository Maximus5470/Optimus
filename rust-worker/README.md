# Rust Worker

Secure Java code execution worker built with Rust.

## Features

- ✅ Consumes jobs from Redis queue
- ✅ Validates source code and test cases
- ✅ Executes code in Docker sandbox
- ✅ Enforces resource limits (CPU, memory, time)
- ✅ Returns detailed verdicts
- ✅ Handles errors gracefully

## Setup

### Prerequisites

- Rust 1.75+
- Docker
- Redis
- Cap'n Proto compiler

### Installation

```bash
# Install Cap'n Proto (Ubuntu/Debian)
sudo apt-get install capnproto

# Install Cap'n Proto (macOS)
brew install capnp

# Install Cap'n Proto (Windows)
# Download from https://capnproto.org/install.html
```

### Configuration

```bash
# Copy environment template
cp .env.example .env

# Edit configuration
nano .env
```

### Build

```bash
# Build in debug mode
cargo build

# Build in release mode (optimized)
cargo build --release
```

### Run

```bash
# Run worker
cargo run --release

# Or run the binary directly
./target/release/worker
```

## Development

### Running Tests

```bash
# Run unit tests
cargo test

# Run with output
cargo test -- --nocapture

# Run specific test
cargo test test_validate_source_code
```

### Code Structure

```
src/
├── main.rs          # Entry point, worker loop
├── config.rs        # Configuration management
├── error.rs         # Error types
├── validator.rs     # Input validation
├── queue.rs         # Redis queue management
├── sandbox.rs       # Docker sandbox execution
└── executor.rs      # Job execution orchestration
```

## Job Flow

```
1. Fetch job from Redis (BRPOP)
2. Validate request
3. For each test case:
   a. Create sandbox
   b. Write source code and input
   c. Run Docker container
   d. Collect output
   e. Determine verdict
4. Aggregate results
5. Publish response to Redis
```

## Monitoring

### Logs

```bash
# View logs with JSON formatting
RUST_LOG=debug cargo run

# Filter logs
RUST_LOG=executor=debug,sandbox=info cargo run
```

### Metrics

Worker logs include:
- Jobs processed
- Success/failure rates
- Execution times
- Error details

## Deployment

### Docker

```bash
# Build worker image
docker build -t java-executor-worker:latest .

# Run worker
docker run --rm \
  -e REDIS_URL=redis://redis:6379 \
  -v /var/run/docker.sock:/var/run/docker.sock \
  java-executor-worker:latest
```

### Docker Compose

```bash
# Start all services
docker-compose up -d

# Scale workers
docker-compose up -d --scale worker=4

# View logs
docker-compose logs -f worker
```

## Troubleshooting

### Worker won't start

- Check Redis connection
- Verify Docker daemon is running
- Ensure sandbox image exists

### Jobs not processing

- Check Redis queue has jobs
- Verify queue names match
- Check worker logs for errors

### Sandbox failures

- Verify java-sandbox image is built
- Check Docker socket permissions
- Review container logs

## Performance Tuning

### Concurrency

Adjust `WORKER_CONCURRENCY` to process multiple jobs in parallel:

```env
WORKER_CONCURRENCY=8
```

### Resource Limits

Tune default limits based on your hardware:

```env
DEFAULT_TIME_LIMIT_MS=5000
DEFAULT_MEMORY_LIMIT_MB=256
DEFAULT_CPU_LIMIT_PERCENT=50
```

### Poll Interval

Adjust how often worker checks for jobs:

```env
POLL_INTERVAL_MS=100  # Lower = more responsive, higher = less CPU
```

## Security

### Validation

- Source code size limits
- Test case count limits
- Resource limit validation
- Dangerous pattern detection

### Sandbox Isolation

- Network disabled
- Filesystem restrictions
- Process limits
- Resource quotas

### Error Handling

- User errors vs system errors
- Graceful degradation
- Detailed logging

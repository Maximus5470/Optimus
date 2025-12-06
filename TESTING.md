# Testing Guide

Comprehensive testing strategy for the Optimus Java Code Execution Agent.

## Unit Tests

### Running Unit Tests

```bash
cd rust-worker
cargo test
```

### Test Coverage

```bash
# Install tarpaulin
cargo install cargo-tarpaulin

# Run with coverage
cargo tarpaulin --out Html
```

### Key Test Areas

#### 1. Validator Tests

```bash
cargo test validator
```

Tests:
- Source code size limits
- Dangerous pattern detection
- Test case count validation
- Resource limit validation
- Class name validation

#### 2. Queue Tests

```bash
cargo test queue --ignored
```

Note: Requires running Redis instance.

#### 3. Executor Tests

```bash
cargo test executor
```

## Integration Tests

### Prerequisites

1. Docker running
2. Redis running
3. Java sandbox image built

### Test Suite

```bash
# Run all integration tests
cargo test --test integration_tests

# Run specific integration test
cargo test --test integration_tests test_hello_world
```

### Manual Integration Tests

#### Test 1: Hello World (AC)

```bash
python scripts/submit_job.py examples/job-hello-world.json
```

Expected: `Accepted`

#### Test 2: Multiple Test Cases (AC)

```bash
python scripts/submit_job.py examples/job-add-numbers.json
```

Expected: All test cases `Accepted`

#### Test 3: Wrong Answer (WA)

Create `examples/job-wrong-answer.json`:
```json
{
  "job_id": "test-wa",
  "source_code": "public class Main { public static void main(String[] args) { System.out.println(\"Wrong!\"); } }",
  "test_cases": [
    {"input": "", "expected_output": "Correct!", "time_limit": null}
  ],
  "global_time_limit": 5000,
  "memory_limit": 256,
  "cpu_limit": 50,
  "class_name": "Main"
}
```

```bash
python scripts/submit_job.py examples/job-wrong-answer.json
```

Expected: `WrongAnswer`

#### Test 4: Compilation Error (CE)

```bash
# Submit invalid Java code
redis-cli LPUSH execution:requests '{"job_id":"test-ce","source_code":"public class Main { invalid syntax }","test_cases":[{"input":"","expected_output":"","time_limit":null}],"global_time_limit":5000,"memory_limit":256,"cpu_limit":50,"class_name":"Main"}'
```

Expected: `CompilationError`

#### Test 5: Runtime Error (RTE)

```bash
redis-cli LPUSH execution:requests '{"job_id":"test-rte","source_code":"public class Main { public static void main(String[] args) { int x = 10 / 0; } }","test_cases":[{"input":"","expected_output":"","time_limit":null}],"global_time_limit":5000,"memory_limit":256,"cpu_limit":50,"class_name":"Main"}'
```

Expected: `RuntimeError`

#### Test 6: Time Limit Exceeded (TLE)

```bash
redis-cli LPUSH execution:requests '{"job_id":"test-tle","source_code":"public class Main { public static void main(String[] args) { while(true) {} } }","test_cases":[{"input":"","expected_output":"","time_limit":null}],"global_time_limit":1000,"memory_limit":256,"cpu_limit":50,"class_name":"Main"}'
```

Expected: `TimeLimitExceeded`

## Load Testing

### Basic Load Test

```bash
cd rust-worker
NUM_JOBS=100 cargo run --release --bin load_test
```

### Stress Test

```bash
# 1000 jobs
NUM_JOBS=1000 cargo run --release --bin load_test

# With multiple workers
docker-compose up -d --scale worker=4
NUM_JOBS=1000 cargo run --release --bin load_test
```

### Performance Benchmarks

Expected performance (on modern hardware):
- Simple programs: 50-100 jobs/second
- Complex programs: 20-50 jobs/second
- With 4 workers: 200-400 jobs/second

## Security Testing

### Test 1: Network Access (Should Fail)

```java
import java.net.*;
public class Main {
    public static void main(String[] args) throws Exception {
        URL url = new URL("http://google.com");
        url.openConnection();
    }
}
```

Expected: `RuntimeError` (network disabled)

### Test 2: File System Access (Should Fail)

```java
import java.io.*;
public class Main {
    public static void main(String[] args) throws Exception {
        new File("/etc/passwd").delete();
    }
}
```

Expected: `RuntimeError` (read-only filesystem)

### Test 3: Process Execution (Should Fail)

```java
public class Main {
    public static void main(String[] args) throws Exception {
        Runtime.getRuntime().exec("ls");
    }
}
```

Expected: `CompilationError` or `RuntimeError` (blocked by validator)

### Test 4: Memory Bomb (Should Fail)

```java
public class Main {
    public static void main(String[] args) {
        int[][] arr = new int[100000][100000];
    }
}
```

Expected: `MemoryLimitExceeded` or `RuntimeError`

### Test 5: Fork Bomb (Should Fail)

```java
public class Main {
    public static void main(String[] args) {
        while(true) {
            new Thread(() -> {
                while(true) {}
            }).start();
        }
    }
}
```

Expected: Container limits prevent excessive processes

## Monitoring Tests

### Health Check

```bash
# Check Redis
redis-cli PING

# Check Docker
docker ps

# Check worker logs
docker-compose logs worker | tail -20

# Check queue length
redis-cli LLEN execution:requests
redis-cli LLEN execution:responses
```

### Performance Monitoring

```bash
# Monitor Docker resources
docker stats

# Monitor Redis memory
redis-cli INFO memory

# Monitor worker CPU/Memory
top -p $(pgrep worker)
```

## Regression Testing

Create a test suite with known good/bad programs:

```bash
# Create test suite
mkdir -p tests/regression

# Add test cases
cp examples/*.json tests/regression/

# Run all regression tests
for file in tests/regression/*.json; do
    echo "Testing $file"
    python scripts/submit_job.py "$file"
done
```

## Continuous Integration

### GitHub Actions Example

```yaml
name: CI

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    
    services:
      redis:
        image: redis:7-alpine
        ports:
          - 6379:6379
    
    steps:
      - uses: actions/checkout@v2
      
      - name: Install Rust
        uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
      
      - name: Install Cap'n Proto
        run: sudo apt-get install -y capnproto
      
      - name: Build sandbox
        run: |
          cd java-sandbox
          docker build -t java-sandbox:latest .
      
      - name: Run tests
        run: |
          cd rust-worker
          cargo test
      
      - name: Run integration tests
        run: |
          cd rust-worker
          cargo test --test integration_tests
```

## Test Checklist

Before deploying:

- [ ] All unit tests pass
- [ ] All integration tests pass
- [ ] Load test with 100+ jobs succeeds
- [ ] All verdict types work correctly (AC, WA, CE, RTE, TLE, MLE)
- [ ] Security tests prevent malicious code
- [ ] Worker handles errors gracefully
- [ ] Redis connection is stable
- [ ] Docker containers are cleaned up
- [ ] Resource limits are enforced
- [ ] Logs are clear and helpful
- [ ] Performance meets requirements

## Debugging Tips

### Enable Debug Logging

```bash
RUST_LOG=debug cargo run
```

### Inspect Container

```bash
# List all containers (including stopped)
docker ps -a

# Inspect container
docker inspect <container_id>

# View container logs
docker logs <container_id>
```

### Monitor Redis

```bash
# Monitor all commands
redis-cli MONITOR

# Check queue contents
redis-cli LRANGE execution:requests 0 -1
```

### Profile Performance

```bash
# Install flamegraph
cargo install flamegraph

# Generate flamegraph
cargo flamegraph --bin worker
```

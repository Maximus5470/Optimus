# Optimus Implementation Guide

This guide walks you through implementing and deploying the Java Code Execution Agent.

## Phase 1: Setup & Prerequisites

### 1.1 Install Prerequisites

**Windows:**
```powershell
# Install Rust
winget install Rustlang.Rust.MSVC

# Install Docker Desktop
winget install Docker.DockerDesktop

# Install Cap'n Proto (download from https://capnproto.org/install.html)
```

**Linux:**
```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Docker
curl -fsSL https://get.docker.com | sh

# Install Cap'n Proto
sudo apt-get install capnproto
```

**macOS:**
```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Docker Desktop
brew install --cask docker

# Install Cap'n Proto
brew install capnp
```

### 1.2 Verify Installation

```bash
rustc --version
docker --version
capnp --version
```

## Phase 2: Build the Java Sandbox

### 2.1 Build Docker Image

```bash
cd java-sandbox
docker build -t java-sandbox:latest .
```

### 2.2 Test the Sandbox

```bash
# Create a test file
echo 'public class Main { public static void main(String[] args) { System.out.println("Hello!"); } }' > /tmp/Main.java

# Run sandbox
docker run --rm \
  -v /tmp/Main.java:/sandbox/code/Main.java:ro \
  -v /tmp/output:/sandbox/output \
  -e CLASS_NAME=Main \
  -e TIMEOUT=5 \
  --memory=256m \
  --cpus=0.5 \
  --network=none \
  java-sandbox:latest

# Check output
cat /tmp/output/output.txt
```

## Phase 3: Set Up Redis

### 3.1 Start Redis with Docker Compose

```bash
docker-compose up -d redis
```

### 3.2 Verify Redis

```bash
docker-compose exec redis redis-cli ping
# Should return: PONG
```

## Phase 4: Build the Rust Worker

### 4.1 Configure Environment

```bash
cd rust-worker
cp .env.example .env

# Edit .env if needed
nano .env
```

### 4.2 Build Worker

```bash
# Debug build (faster compilation)
cargo build

# Release build (optimized)
cargo build --release
```

### 4.3 Run Tests

```bash
cargo test
```

## Phase 5: Run the System

### 5.1 Start Worker

```bash
cd rust-worker
cargo run --release
```

You should see:
```
Starting Java Executor Agent
Configuration loaded: worker_id=worker-xxx
Connected to Redis
Connected to Docker daemon
Verified sandbox image: java-sandbox:latest
Worker started, polling for jobs...
```

### 5.2 Submit a Test Job

**Option A: Using Python Script**
```bash
python scripts/submit_job.py examples/job-hello-world.json
```

**Option B: Using Redis CLI**
```bash
# In another terminal
redis-cli LPUSH execution:requests "$(cat examples/job-hello-world.json)"

# Wait for response
redis-cli BRPOP execution:responses 10
```

**Option C: Using Node.js (for Next.js integration)**
```javascript
const redis = require('redis');
const client = redis.createClient();

const job = {
  job_id: 'test-1',
  source_code: 'public class Main { public static void main(String[] args) { System.out.println("Hello!"); } }',
  test_cases: [{ input: '', expected_output: 'Hello!', time_limit: null }],
  global_time_limit: 5000,
  memory_limit: 256,
  cpu_limit: 50,
  class_name: 'Main'
};

client.lPush('execution:requests', JSON.stringify(job));
```

## Phase 6: Load Testing

### 6.1 Run Load Test

```bash
cd rust-worker
NUM_JOBS=100 cargo run --release --bin load_test
```

### 6.2 Scale Workers

```bash
# Run multiple workers
docker-compose up -d --scale worker=4
```

## Phase 7: Production Deployment

### 7.1 Build for Production

```bash
# Build optimized worker
cd rust-worker
cargo build --release --target x86_64-unknown-linux-gnu

# Build Docker image
docker build -t optimus-worker:latest .
```

### 7.2 Deploy with Docker Compose

```bash
# Start all services
docker-compose up -d

# View logs
docker-compose logs -f worker

# Scale workers
docker-compose up -d --scale worker=8
```

### 7.3 Monitor

```bash
# Check worker health
docker-compose ps

# View Redis queue length
redis-cli LLEN execution:requests

# View worker logs
docker-compose logs --tail=100 -f worker
```

## Phase 8: Integration with Next.js

### 8.1 Install Redis Client

```bash
npm install ioredis
```

### 8.2 Create API Route

```typescript
// pages/api/execute.ts
import { NextApiRequest, NextApiResponse } from 'next';
import Redis from 'ioredis';

const redis = new Redis(process.env.REDIS_URL || 'redis://localhost:6379');

export default async function handler(req: NextApiRequest, res: NextApiResponse) {
  if (req.method !== 'POST') {
    return res.status(405).json({ error: 'Method not allowed' });
  }

  const { sourceCode, testCases } = req.body;
  
  const job = {
    job_id: `job-${Date.now()}`,
    source_code: sourceCode,
    test_cases: testCases,
    global_time_limit: 5000,
    memory_limit: 256,
    cpu_limit: 50,
    class_name: 'Main'
  };

  // Submit job
  await redis.lpush('execution:requests', JSON.stringify(job));

  // Wait for response (with timeout)
  const response = await redis.brpop('execution:responses', 30);
  
  if (response) {
    const [, data] = response;
    return res.json(JSON.parse(data));
  }

  return res.status(408).json({ error: 'Timeout' });
}
```

## Troubleshooting

### Worker won't start

1. Check Docker is running: `docker ps`
2. Check Redis is running: `docker-compose ps`
3. Verify sandbox image exists: `docker images | grep java-sandbox`
4. Check logs: `RUST_LOG=debug cargo run`

### Jobs not processing

1. Check queue: `redis-cli LLEN execution:requests`
2. Verify job format matches schema
3. Check worker logs for errors
4. Ensure worker is running: `ps aux | grep worker`

### Sandbox failures

1. Verify Docker socket permissions
2. Check container logs: `docker logs <container_id>`
3. Test sandbox manually (see Phase 2.2)
4. Verify resource limits are reasonable

### Performance issues

1. Scale workers: `docker-compose up -d --scale worker=4`
2. Increase worker concurrency in `.env`
3. Optimize Redis connection pooling
4. Monitor system resources: `docker stats`

## Next Steps

1. **Add monitoring**: Integrate Prometheus/Grafana
2. **Add authentication**: Secure Redis with password
3. **Add rate limiting**: Prevent abuse
4. **Add caching**: Cache compilation results
5. **Add more languages**: Python, C++, etc.
6. **Add web UI**: Dashboard for monitoring
7. **Add webhooks**: Notify on completion
8. **Add persistence**: Store results in database

## Resources

- [Cap'n Proto Documentation](https://capnproto.org/)
- [Bollard (Docker SDK)](https://docs.rs/bollard/)
- [Redis Documentation](https://redis.io/docs/)
- [Tokio Async Runtime](https://tokio.rs/)

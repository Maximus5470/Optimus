# 🚀 Optimus Quick Start Guide

Get up and running with Optimus in 5 minutes!

## Prerequisites Check

Before starting, ensure you have:

- ✅ **Docker Desktop** installed and running
- ✅ **Rust** (1.75+) installed
- ✅ **Cap'n Proto** compiler installed
- ✅ **Git** (optional, for version control)

### Quick Install (Windows)

```powershell
# Install Rust
winget install Rustlang.Rust.MSVC

# Install Docker Desktop
winget install Docker.DockerDesktop

# Cap'n Proto: Download from https://capnproto.org/install.html
```

### Quick Install (Linux)

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Docker
curl -fsSL https://get.docker.com | sh

# Install Cap'n Proto
sudo apt-get install capnproto
```

### Quick Install (macOS)

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install Docker Desktop
brew install --cask docker

# Install Cap'n Proto
brew install capnp
```

## Step 1: Build the Java Sandbox (2 minutes)

```bash
cd java-sandbox
docker build -t java-sandbox:latest .
```

Expected output:
```
Successfully built xxx
Successfully tagged java-sandbox:latest
```

## Step 2: Start Redis (30 seconds)

```bash
cd ..
docker-compose up -d redis
```

Verify:
```bash
docker-compose exec redis redis-cli ping
# Should return: PONG
```

## Step 3: Configure the Worker (30 seconds)

```bash
cd rust-worker
cp .env.example .env
```

The default configuration works out of the box!

## Step 4: Build the Worker (3-5 minutes)

```bash
cargo build --release
```

This will:
- Download Rust dependencies
- Compile Cap'n Proto schema
- Build optimized binary

## Step 5: Start the Worker (10 seconds)

```bash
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

## Step 6: Submit Your First Job! (30 seconds)

Open a **new terminal** and run:

### Option A: Using Python

```bash
cd ..
python scripts/submit_job.py examples/job-hello-world.json
```

### Option B: Using Node.js

```bash
cd scripts
npm install
node submit-job.js ../examples/job-hello-world.json
```

### Option C: Using Redis CLI

```bash
redis-cli LPUSH execution:requests "$(cat examples/job-hello-world.json)"
redis-cli BRPOP execution:responses 10
```

## Expected Result

You should see:
```json
{
  "job_id": "test-hello-world",
  "final_verdict": "Accepted",
  "test_case_results": [
    {
      "test_case_index": 0,
      "verdict": "Accepted",
      "actual_output": "Hello, World!",
      "execution_time": 234
    }
  ],
  "total_execution_time": 234,
  "worker_info": "worker-xxx"
}
```

🎉 **Congratulations!** You've successfully executed your first Java program with Optimus!

## Next Steps

### Try More Examples

```bash
# Test with input/output
python scripts/submit_job.py examples/job-add-numbers.json

# Test compilation error
redis-cli LPUSH execution:requests '{"job_id":"test-ce","source_code":"invalid java","test_cases":[{"input":"","expected_output":""}],"global_time_limit":5000,"memory_limit":256,"cpu_limit":50,"class_name":"Main"}'

# Test time limit
redis-cli LPUSH execution:requests '{"job_id":"test-tle","source_code":"public class Main { public static void main(String[] args) { while(true) {} } }","test_cases":[{"input":"","expected_output":""}],"global_time_limit":1000,"memory_limit":256,"cpu_limit":50,"class_name":"Main"}'
```

### Run Load Test

```bash
cd rust-worker
NUM_JOBS=100 cargo run --release --bin load_test
```

### Scale Workers

```bash
# Stop the manual worker (Ctrl+C)
cd ..

# Start multiple workers with Docker Compose
docker-compose up -d --scale worker=4

# View logs
docker-compose logs -f worker
```

### Integrate with Your Application

See `IMPLEMENTATION.md` for Next.js integration examples.

## Troubleshooting

### Worker won't start

**Problem**: `Failed to connect to Docker`
**Solution**: Make sure Docker Desktop is running

**Problem**: `Sandbox image not found`
**Solution**: Build the sandbox image (Step 1)

**Problem**: `Failed to connect to Redis`
**Solution**: Start Redis (Step 2)

### Jobs not processing

**Problem**: No response received
**Solution**: Check worker is running and logs for errors

**Problem**: Compilation errors
**Solution**: Verify Java syntax in your source code

### Performance issues

**Problem**: Slow execution
**Solution**: 
- Use release build: `cargo build --release`
- Scale workers: `docker-compose up -d --scale worker=4`
- Check system resources: `docker stats`

## Common Commands

```bash
# Check Redis queue
redis-cli LLEN execution:requests

# View worker logs
docker-compose logs -f worker

# Stop everything
docker-compose down

# Restart worker
docker-compose restart worker

# View all containers
docker ps -a

# Clean up stopped containers
docker container prune
```

## Architecture Recap

```
Your App → Redis Queue → Rust Worker → Docker Sandbox → Java Execution
                ↓                              ↓
            Results ← ← ← ← ← ← ← ← ← ← ← ← ← ←
```

## What You've Built

✅ **Secure Java execution environment**
- Network isolated
- Resource limited
- Filesystem restricted

✅ **Scalable worker system**
- Async processing
- Multiple workers
- Queue-based distribution

✅ **Comprehensive verdict system**
- AC (Accepted)
- WA (Wrong Answer)
- CE (Compilation Error)
- RTE (Runtime Error)
- TLE (Time Limit Exceeded)
- MLE (Memory Limit Exceeded)

## Resources

- 📖 **Full Documentation**: See `IMPLEMENTATION.md`
- 🧪 **Testing Guide**: See `TESTING.md`
- 🏗️ **Project Structure**: See `PROJECT_STRUCTURE.md`
- 📦 **Schema Details**: See `schema/README.md`
- 🐳 **Sandbox Details**: See `java-sandbox/README.md`
- 🦀 **Worker Details**: See `rust-worker/README.md`

## Need Help?

1. Check the documentation files
2. Review example programs in `examples/`
3. Check worker logs: `docker-compose logs worker`
4. Verify Redis: `redis-cli PING`
5. Test sandbox manually: See `java-sandbox/README.md`

## Production Deployment

When ready for production:

```bash
# Build optimized images
docker-compose build

# Deploy with multiple workers
docker-compose up -d --scale worker=8

# Monitor
docker-compose logs -f
docker stats
```

---

**You're all set!** Start building amazing code execution features! 🚀

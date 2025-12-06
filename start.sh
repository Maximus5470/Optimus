#!/bin/bash

# Quick start script for Optimus

set -e

echo "🚀 Optimus - Java Code Execution Agent"
echo "======================================"
echo ""

# Check prerequisites
echo "Checking prerequisites..."

if ! command -v docker &> /dev/null; then
    echo "❌ Docker not found. Please install Docker first."
    exit 1
fi

if ! command -v cargo &> /dev/null; then
    echo "❌ Rust/Cargo not found. Please install Rust first."
    exit 1
fi

if ! command -v capnp &> /dev/null; then
    echo "⚠️  Cap'n Proto not found. Installing..."
    # Try to install based on OS
    if [[ "$OSTYPE" == "linux-gnu"* ]]; then
        sudo apt-get update && sudo apt-get install -y capnproto
    elif [[ "$OSTYPE" == "darwin"* ]]; then
        brew install capnp
    else
        echo "❌ Please install Cap'n Proto manually: https://capnproto.org/install.html"
        exit 1
    fi
fi

echo "✅ All prerequisites met"
echo ""

# Build Java sandbox
echo "📦 Building Java sandbox Docker image..."
cd java-sandbox
docker build -t java-sandbox:latest .
cd ..
echo "✅ Java sandbox built"
echo ""

# Start Redis
echo "🔴 Starting Redis..."
docker-compose up -d redis
echo "✅ Redis started"
echo ""

# Setup Rust worker
echo "🦀 Setting up Rust worker..."
cd rust-worker
if [ ! -f .env ]; then
    cp .env.example .env
    echo "✅ Created .env file"
fi

echo "Building worker (this may take a few minutes)..."
cargo build --release
echo "✅ Worker built"
cd ..
echo ""

# Run worker
echo "🎯 Starting worker..."
cd rust-worker
cargo run --release &
WORKER_PID=$!
cd ..

echo ""
echo "✅ Optimus is running!"
echo ""
echo "Worker PID: $WORKER_PID"
echo "Redis: localhost:6379"
echo ""
echo "To stop:"
echo "  kill $WORKER_PID"
echo "  docker-compose down"
echo ""
echo "To submit a job, push to Redis queue 'execution:requests'"
echo "Results will be in 'execution:responses'"

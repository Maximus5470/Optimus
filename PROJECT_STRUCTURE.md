# Optimus Project Structure

```
d:/Optimus/
├── README.md                      # Project overview
├── IMPLEMENTATION.md              # Step-by-step implementation guide
├── TESTING.md                     # Testing guide
├── .gitignore                     # Git ignore rules
├── docker-compose.yml             # Docker Compose configuration
├── start.sh                       # Quick start script
│
├── schema/                        # Cap'n Proto schemas
│   ├── execution.capnp            # Main execution contract
│   └── README.md                  # Schema documentation
│
├── java-sandbox/                  # Docker sandbox for Java execution
│   ├── Dockerfile                 # Sandbox image definition
│   ├── runner.sh                  # Execution script
│   └── README.md                  # Sandbox documentation
│
├── rust-worker/                   # Rust worker agent
│   ├── Cargo.toml                 # Rust dependencies
│   ├── Cargo.lock                 # Locked dependencies
│   ├── build.rs                   # Build script (Cap'n Proto)
│   ├── Dockerfile                 # Worker Docker image
│   ├── .env.example               # Environment template
│   ├── README.md                  # Worker documentation
│   │
│   └── src/                       # Source code
│       ├── main.rs                # Entry point
│       ├── config.rs              # Configuration
│       ├── error.rs               # Error types
│       ├── validator.rs           # Input validation
│       ├── queue.rs               # Redis queue management
│       ├── sandbox.rs             # Docker sandbox interface
│       ├── executor.rs            # Job execution logic
│       │
│       └── bin/                   # Binary utilities
│           └── load_test.rs       # Load testing tool
│
├── examples/                      # Example programs and jobs
│   ├── HelloWorld.java            # Simple test program
│   ├── AddNumbers.java            # I/O test program
│   ├── TimeLimit.java             # TLE test program
│   ├── RuntimeError.java          # RTE test program
│   ├── job-hello-world.json       # Example job request
│   └── job-add-numbers.json       # Multi-test case job
│
└── scripts/                       # Utility scripts
    └── submit_job.py              # Job submission script
```

## Component Overview

### 1. Schema Layer (`schema/`)
- **Purpose**: Define communication contract
- **Technology**: Cap'n Proto
- **Key Files**:
  - `execution.capnp`: Request/response structures
  - Defines verdicts, test cases, limits

### 2. Java Sandbox (`java-sandbox/`)
- **Purpose**: Secure Java code execution
- **Technology**: Docker, Alpine Linux, OpenJDK
- **Security Features**:
  - Non-root user
  - Network isolation
  - Resource limits (CPU, memory, time)
  - Read-only filesystem
  - tmpfs for temporary files

### 3. Rust Worker (`rust-worker/`)
- **Purpose**: Job orchestration and execution
- **Technology**: Rust, Tokio, Bollard, Redis
- **Modules**:
  - `main.rs`: Worker loop, job polling
  - `config.rs`: Environment configuration
  - `error.rs`: Error handling
  - `validator.rs`: Input validation
  - `queue.rs`: Redis integration
  - `sandbox.rs`: Docker container management
  - `executor.rs`: Test case execution

### 4. Examples (`examples/`)
- **Purpose**: Testing and demonstration
- **Contents**:
  - Sample Java programs
  - Job request JSONs
  - Test cases for all verdicts

### 5. Scripts (`scripts/`)
- **Purpose**: Development utilities
- **Contents**:
  - Job submission tool
  - Testing helpers

## Data Flow

```
1. Job Submission
   ↓
2. Redis Queue (execution:requests)
   ↓
3. Worker polls queue (BRPOP)
   ↓
4. Validator checks input
   ↓
5. For each test case:
   a. Create temp directory
   b. Write source code & input
   c. Create Docker container
   d. Run with resource limits
   e. Collect output
   f. Determine verdict
   ↓
6. Aggregate results
   ↓
7. Publish to Redis (execution:responses)
   ↓
8. Client receives response
```

## Key Technologies

| Component | Technology | Purpose |
|-----------|-----------|---------|
| Schema | Cap'n Proto | Binary serialization |
| Worker | Rust + Tokio | Async execution |
| Queue | Redis | Job distribution |
| Sandbox | Docker | Isolation |
| Container | Alpine + OpenJDK | Java runtime |

## File Sizes (Approximate)

- Total project: ~50KB (source code)
- Rust binary (release): ~15MB
- Java sandbox image: ~200MB
- Worker Docker image: ~50MB

## Development Workflow

1. **Edit code** in `rust-worker/src/`
2. **Run tests**: `cargo test`
3. **Build**: `cargo build --release`
4. **Test locally**: Submit example jobs
5. **Deploy**: Build Docker images
6. **Scale**: Use Docker Compose

## Production Deployment

```
┌─────────────────┐
│   Load Balancer │
└────────┬────────┘
         │
    ┌────┴────┐
    │  Redis  │
    └────┬────┘
         │
    ┌────┴─────────┬─────────┬─────────┐
    │   Worker 1   │ Worker 2│ Worker 3│
    └──────────────┴─────────┴─────────┘
```

## Security Layers

1. **Input Validation** (Rust)
   - Size limits
   - Pattern detection
   - Resource validation

2. **Docker Isolation**
   - Network disabled
   - Read-only filesystem
   - Resource quotas

3. **Container Runtime**
   - Process limits
   - Memory limits
   - CPU limits
   - Timeout enforcement

## Monitoring Points

- Redis queue length
- Worker processing rate
- Container creation/cleanup
- Error rates by type
- Execution times
- Resource usage

## Extension Points

1. **Add languages**: Create new sandbox images
2. **Custom validators**: Extend `validator.rs`
3. **Advanced limits**: Modify sandbox config
4. **Result storage**: Add database integration
5. **Webhooks**: Add notification system
6. **UI Dashboard**: Create monitoring interface

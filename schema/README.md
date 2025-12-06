# Schema Documentation

This directory contains the Cap'n Proto schema definitions that serve as the communication contract between the Next.js backend and the Rust worker.

## Files

- `execution.capnp` - Main schema for execution requests and responses

## Schema Overview

### ExecutionRequest
Sent from the backend to the worker via Redis queue.

**Fields:**
- `jobId` - Unique job identifier
- `sourceCode` - Java source code
- `testCases` - Array of test cases
- `globalTimeLimit` - Default time limit per test case (ms)
- `memoryLimit` - Memory limit (MB)
- `cpuLimit` - CPU limit (%)
- `className` - Main class name (default: "Main")

### ExecutionResponse
Sent from the worker back to the backend.

**Fields:**
- `jobId` - Matching job identifier
- `finalVerdict` - Overall result (AC/WA/CE/RTE/TLE/MLE/SE)
- `testCaseResults` - Individual test case results
- `compilationLog` - Compiler output
- `totalExecutionTime` - Total execution time
- `timestamp` - Completion timestamp
- `workerInfo` - Worker identification

### Verdict Types

| Verdict | Code | Description |
|---------|------|-------------|
| Accepted | AC | All test cases passed |
| Wrong Answer | WA | Output mismatch |
| Compilation Error | CE | Failed to compile |
| Runtime Error | RTE | Program crashed |
| Time Limit Exceeded | TLE | Execution timeout |
| Memory Limit Exceeded | MLE | Out of memory |
| System Error | SE | Internal error |

## Generating Code

### For Rust
```bash
capnp compile -orust execution.capnp
```

### For TypeScript (Next.js backend)
```bash
capnp compile -ots execution.capnp
```

## Validation Rules

### Request Validation
- Source code: Max 100KB
- Test cases: Max 100 per submission
- Test case input: Max 10MB per test case
- Time limit: 1ms - 30000ms (30 seconds)
- Memory limit: 16MB - 1024MB
- CPU limit: 10% - 100%

### Response Guarantees
- Every request gets exactly one response
- Response `jobId` always matches request
- At least one test case result is returned
- Compilation log is always populated (even if empty)

## Message Flow

```
Backend                Redis Queue              Worker
   │                       │                       │
   │──ExecutionRequest────▶│                       │
   │                       │                       │
   │                       │◀──Pull Job───────────│
   │                       │                       │
   │                       │                       │──Execute
   │                       │                       │
   │                       │──ExecutionResponse───▶│
   │◀─────────────────────│                       │
```

## Example Usage

### Creating a Request (TypeScript)
```typescript
const request: ExecutionRequest = {
  jobId: "job-123",
  sourceCode: "public class Main { ... }",
  testCases: [
    { input: "5", expectedOutput: "120", timeLimit: 1000 }
  ],
  globalTimeLimit: 2000,
  memoryLimit: 256,
  cpuLimit: 50,
  className: "Main"
};
```

### Parsing a Response (Rust)
```rust
let response: execution_capnp::execution_response::Reader = ...;
let verdict = response.get_final_verdict()?;
match verdict {
    Verdict::Accepted => println!("All tests passed!"),
    Verdict::WrongAnswer => println!("Wrong answer"),
    // ... handle other verdicts
}
```

@0xf8a3b2c1d4e5f6a7;

# Cap'n Proto schema for Java code execution
# This defines the communication contract between the Next.js backend and Rust worker

struct TestCase {
  input @0 :Text;
  # The input to be provided to the program via stdin

  expectedOutput @1 :Text;
  # The expected output that the program should produce

  timeLimit @2 :UInt32;
  # Time limit in milliseconds for this specific test case
}

struct ExecutionRequest {
  jobId @0 :Text;
  # Unique identifier for this execution job

  sourceCode @1 :Text;
  # Java source code to compile and execute

  testCases @2 :List(TestCase);
  # List of test cases to run against the code

  globalTimeLimit @3 :UInt32;
  # Global time limit in milliseconds (default per test case)

  memoryLimit @4 :UInt32;
  # Memory limit in megabytes (e.g., 256 for 256MB)

  cpuLimit @5 :UInt32;
  # CPU limit as percentage (e.g., 50 for 50% of one core)

  className @6 :Text;
  # Main class name (defaults to "Main" if not provided)
}

enum Verdict {
  accepted @0;           # AC - All test cases passed
  wrongAnswer @1;        # WA - Output doesn't match expected
  compilationError @2;   # CE - Failed to compile
  runtimeError @3;       # RTE - Program crashed
  timeLimitExceeded @4;  # TLE - Took too long
  memoryLimitExceeded @5; # MLE - Used too much memory
  systemError @6;        # SE - Internal error (sandbox failure, etc.)
}

struct TestCaseResult {
  testCaseIndex @0 :UInt32;
  # Index of the test case (0-based)

  verdict @1 :Verdict;
  # Verdict for this specific test case

  actualOutput @2 :Text;
  # The actual output produced by the program

  errorMessage @3 :Text;
  # Error message if any (stderr, exception, etc.)

  executionTime @4 :UInt32;
  # Actual execution time in milliseconds

  memoryUsed @5 :UInt32;
  # Memory used in kilobytes
}

struct ExecutionResponse {
  jobId @0 :Text;
  # Job identifier (matches the request)

  finalVerdict @1 :Verdict;
  # Overall verdict for the submission

  testCaseResults @2 :List(TestCaseResult);
  # Individual results for each test case

  compilationLog @3 :Text;
  # Compilation output (errors or warnings)

  totalExecutionTime @4 :UInt32;
  # Total time spent across all test cases (milliseconds)

  timestamp @5 :Int64;
  # Unix timestamp when execution completed

  workerInfo @6 :Text;
  # Information about which worker processed this job
}

struct HealthCheck {
  workerId @0 :Text;
  # Unique identifier for the worker

  status @1 :Text;
  # "healthy", "degraded", "unhealthy"

  activeJobs @2 :UInt32;
  # Number of jobs currently being processed

  totalProcessed @3 :UInt64;
  # Total jobs processed since worker started

  uptime @4 :UInt64;
  # Worker uptime in seconds

  lastError @5 :Text;
  # Last error message if any
}

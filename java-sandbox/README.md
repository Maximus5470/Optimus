# Java Sandbox

Minimal, secure Docker container for executing untrusted Java code.

## Features

- ✅ **Non-root execution** - Runs as `sandbox` user
- ✅ **Resource limits** - CPU, memory, and time constraints
- ✅ **Network isolation** - No network access
- ✅ **Filesystem restrictions** - Limited to `/sandbox` directory
- ✅ **Proper error handling** - Distinguishes CE, RTE, TLE

## Directory Structure

```
/sandbox/
├── code/          # Java source and compiled classes
├── input/         # Input files for test cases
├── output/        # Program output
└── logs/          # Compilation and execution logs
```

## Building

```bash
docker build -t java-sandbox:latest .
```

## Usage

### Basic Execution

```bash
docker run --rm \
  -v /path/to/Main.java:/sandbox/code/Main.java:ro \
  -v /path/to/input.txt:/sandbox/input/input.txt:ro \
  -v /path/to/output:/sandbox/output \
  -e CLASS_NAME=Main \
  -e TIMEOUT=5 \
  -e MEMORY_LIMIT=256 \
  --memory=256m \
  --cpus=0.5 \
  --network=none \
  --read-only \
  --tmpfs /sandbox/code:rw,exec,size=50m \
  --tmpfs /sandbox/output:rw,size=10m \
  --tmpfs /sandbox/logs:rw,size=5m \
  java-sandbox:latest
```

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `CLASS_NAME` | Main class name | `Main` |
| `TIMEOUT` | Execution timeout (seconds) | `10` |
| `MEMORY_LIMIT` | JVM memory limit (MB) | `256` |

### Docker Runtime Limits

| Flag | Purpose | Example |
|------|---------|---------|
| `--memory` | Container memory limit | `256m` |
| `--cpus` | CPU limit | `0.5` |
| `--network` | Network access | `none` |
| `--read-only` | Read-only filesystem | - |
| `--tmpfs` | Temporary writable mounts | `/sandbox/code:rw,exec,size=50m` |

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 2 | Compilation error |
| 3 | Time limit exceeded |
| 4 | Runtime error |

## Output Files

### `/sandbox/output/output.txt`
- Program's stdout
- Or special markers: `COMPILATION_ERROR`, `TIME_LIMIT_EXCEEDED`

### `/sandbox/output/error.txt`
- Program's stderr
- Compilation errors
- Runtime exceptions

### `/sandbox/logs/compile.log`
- Compiler output
- Warnings and errors

## Security Considerations

### Prevented Attacks

1. **Fork Bombs** - Process limits via cgroups
2. **Disk Fill** - tmpfs with size limits
3. **Network Attacks** - Network disabled
4. **Privilege Escalation** - Non-root user
5. **File System Escape** - Read-only root + tmpfs

### Resource Limits

```bash
# CPU: 50% of one core
--cpus=0.5

# Memory: 256MB hard limit
--memory=256m

# Disk: tmpfs with size limits
--tmpfs /sandbox/code:size=50m

# Time: Enforced by timeout command
TIMEOUT=5
```

## Testing

### Test 1: Simple Hello World
```java
public class Main {
    public static void main(String[] args) {
        System.out.println("Hello, World!");
    }
}
```

### Test 2: Input/Output
```java
import java.util.Scanner;

public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        int n = sc.nextInt();
        System.out.println(n * 2);
    }
}
```

### Test 3: Time Limit (should TLE)
```java
public class Main {
    public static void main(String[] args) {
        while(true) {
            // Infinite loop
        }
    }
}
```

### Test 4: Memory Limit (should MLE)
```java
public class Main {
    public static void main(String[] args) {
        int[][] arr = new int[100000][100000];
    }
}
```

### Test 5: Runtime Error
```java
public class Main {
    public static void main(String[] args) {
        int x = 10 / 0;
    }
}
```

## Troubleshooting

### Container won't start
- Check Docker daemon is running
- Verify image was built successfully
- Check volume mount paths exist

### Compilation fails
- Verify Java file is named correctly (matches CLASS_NAME)
- Check file permissions (must be readable)
- Review `/sandbox/logs/compile.log`

### Execution hangs
- Check TIMEOUT is set appropriately
- Verify program doesn't have infinite loops
- Check input file is provided if program expects input

### Permission denied
- Ensure volumes are mounted with correct permissions
- Check tmpfs mounts are configured properly
- Verify sandbox user has access

#!/bin/bash
set -e

# Java Sandbox Runner Script - Batch Mode
# Compiles once, runs all test cases in sequence

WORK_DIR="/sandbox"
CODE_DIR="$WORK_DIR/code"
INPUT_DIR="$WORK_DIR/input"
OUTPUT_DIR="$WORK_DIR/output"
LOGS_DIR="$WORK_DIR/logs"
CLASS_NAME="${CLASS_NAME:-Main}"
TIMEOUT_SEC="${TIMEOUT:-10}"
MEMORY_LIMIT="${MEMORY_LIMIT:-256}"

# Ensure output directories exist
mkdir -p "$OUTPUT_DIR" "$LOGS_DIR"

# Function to write error and exit
error_exit() {
    echo "$1" > "$OUTPUT_DIR/error.txt"
    exit 1
}

# Check if source file exists
if [ ! -f "$CODE_DIR/${CLASS_NAME}.java" ]; then
    error_exit "Source file ${CLASS_NAME}.java not found"
fi

# Compile the Java code (ONCE)
echo "Compiling ${CLASS_NAME}.java..." >&2
if ! javac -d "$CODE_DIR" "$CODE_DIR/${CLASS_NAME}.java" 2> "$LOGS_DIR/compile.log"; then
    echo "COMPILATION_ERROR" > "$OUTPUT_DIR/output_0.txt"
    cat "$LOGS_DIR/compile.log" > "$OUTPUT_DIR/error_0.txt"
    # Write compilation status
    echo "COMPILATION_FAILED" > "$OUTPUT_DIR/status.txt"
    exit 2
fi

# Check if compilation produced the class file
if [ ! -f "$CODE_DIR/${CLASS_NAME}.class" ]; then
    error_exit "Compilation succeeded but ${CLASS_NAME}.class not found"
fi

echo "Compilation successful" > "$LOGS_DIR/compile.log"
echo "COMPILATION_OK" > "$OUTPUT_DIR/status.txt"

# Run all test cases
cd "$CODE_DIR"

# Find all input files and process them
for INPUT_FILE in "$INPUT_DIR"/input_*.txt; do
    if [ ! -f "$INPUT_FILE" ]; then
        continue
    fi
    
    # Extract index from filename (input_0.txt -> 0)
    BASENAME=$(basename "$INPUT_FILE")
    INDEX="${BASENAME#input_}"
    INDEX="${INDEX%.txt}"
    
    OUTPUT_FILE="$OUTPUT_DIR/output_${INDEX}.txt"
    ERROR_FILE="$OUTPUT_DIR/error_${INDEX}.txt"
    TIME_FILE="$OUTPUT_DIR/time_${INDEX}.txt"
    
    echo "Running test case $INDEX..." >&2
    
    # Measure execution time
    START_TIME=$(date +%s%N)
    
    if timeout ${TIMEOUT_SEC}s java -Xmx${MEMORY_LIMIT}m "$CLASS_NAME" < "$INPUT_FILE" > "$OUTPUT_FILE" 2> "$ERROR_FILE"; then
        END_TIME=$(date +%s%N)
        ELAPSED_MS=$(( (END_TIME - START_TIME) / 1000000 ))
        echo "$ELAPSED_MS" > "$TIME_FILE"
        echo "0" >> "$TIME_FILE"  # exit code
    else
        EXIT_CODE=$?
        END_TIME=$(date +%s%N)
        ELAPSED_MS=$(( (END_TIME - START_TIME) / 1000000 ))
        echo "$ELAPSED_MS" > "$TIME_FILE"
        
        if [ $EXIT_CODE -eq 124 ]; then
            echo "TIME_LIMIT_EXCEEDED" >> "$ERROR_FILE"
            echo "3" >> "$TIME_FILE"  # TLE exit code
        else
            echo "RUNTIME_ERROR" >> "$ERROR_FILE"
            echo "4" >> "$TIME_FILE"  # RTE exit code
        fi
    fi
done

# Success
echo "All test cases executed" >&2
exit 0

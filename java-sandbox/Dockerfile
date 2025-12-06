# High-performance Java sandbox with TCP daemon
FROM eclipse-temurin:17-jdk-alpine

# Install necessary tools
RUN apk add --no-cache \
    bash \
    coreutils \
    && rm -rf /var/cache/apk/*

# Create non-root user for execution
RUN addgroup -S sandbox && adduser -S sandbox -G sandbox

# Create working directories
RUN mkdir -p /sandbox/code /sandbox/input /sandbox/output /sandbox/logs /sandbox/work \
    && chown -R sandbox:sandbox /sandbox

# Copy and compile the Daemon
COPY Daemon.java /sandbox/Daemon.java
RUN cd /sandbox && javac Daemon.java && chown sandbox:sandbox /sandbox/*.class

# Copy the runner script (for backward compatibility)
COPY runner.sh /sandbox/runner.sh
RUN chmod +x /sandbox/runner.sh && chown sandbox:sandbox /sandbox/runner.sh

# Expose TCP port for fast communication
EXPOSE 9000

# Switch to non-root user
USER sandbox

# Set working directory
WORKDIR /sandbox

# Default command - run the TCP daemon
CMD ["java", "-Xmx256m", "-XX:+UseSerialGC", "-XX:TieredStopAtLevel=1", "Daemon", "9000"]

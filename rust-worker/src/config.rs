use anyhow::{Context, Result};
use serde::Deserialize;
use std::env;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    // Redis
    pub redis_url: String,
    pub redis_request_queue: String,
    pub redis_response_queue: String,

    // Worker
    pub worker_id: String,
    pub worker_concurrency: usize,
    pub poll_interval_ms: u64,
    pub auto_scale_workers: bool,
    pub min_workers: usize,
    pub max_workers: usize,

    // Docker (legacy - kept for backward compatibility)
    pub docker_image: String,
    pub docker_network_mode: String,
    pub use_native_execution: bool,

    // Resource Limits
    pub default_time_limit_ms: u32,
    pub default_memory_limit_mb: u32,
    pub default_cpu_limit_percent: u32,
    pub max_time_limit_ms: u32,
    pub max_memory_limit_mb: u32,
    pub max_cpu_limit_percent: u32,

    // Validation
    pub max_source_code_size_kb: usize,
    pub max_test_cases: usize,
    pub max_test_case_input_size_mb: usize,
    pub max_test_case_output_size_mb: usize,

    // Container Pool
    pub pool_size: usize,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Config {
            redis_url: env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://localhost:6379".to_string()),
            redis_request_queue: env::var("REDIS_REQUEST_QUEUE")
                .unwrap_or_else(|_| "execution:requests".to_string()),
            redis_response_queue: env::var("REDIS_RESPONSE_QUEUE")
                .unwrap_or_else(|_| "execution:responses".to_string()),

            worker_id: env::var("WORKER_ID")
                .unwrap_or_else(|_| format!("worker-{}", uuid::Uuid::new_v4())),
            worker_concurrency: env::var("WORKER_CONCURRENCY")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| {
                    // Auto-detect based on CPU cores
                    num_cpus::get().max(4)
                }),
            poll_interval_ms: env::var("POLL_INTERVAL_MS")
                .unwrap_or_else(|_| "100".to_string())
                .parse()
                .context("Invalid POLL_INTERVAL_MS")?,
            auto_scale_workers: env::var("AUTO_SCALE_WORKERS")
                .unwrap_or_else(|_| "true".to_string())
                .parse()
                .unwrap_or(true),
            min_workers: env::var("MIN_WORKERS")
                .unwrap_or_else(|_| "4".to_string())
                .parse()
                .context("Invalid MIN_WORKERS")?,
            max_workers: env::var("MAX_WORKERS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| num_cpus::get() * 2),

            docker_image: env::var("DOCKER_IMAGE")
                .unwrap_or_else(|_| "java-sandbox:latest".to_string()),
            docker_network_mode: env::var("DOCKER_NETWORK_MODE")
                .unwrap_or_else(|_| "none".to_string()),
            use_native_execution: env::var("USE_NATIVE_EXECUTION")
                .unwrap_or_else(|_| "true".to_string())
                .parse()
                .unwrap_or(true),

            default_time_limit_ms: env::var("DEFAULT_TIME_LIMIT_MS")
                .unwrap_or_else(|_| "5000".to_string())
                .parse()
                .context("Invalid DEFAULT_TIME_LIMIT_MS")?,
            default_memory_limit_mb: env::var("DEFAULT_MEMORY_LIMIT_MB")
                .unwrap_or_else(|_| "256".to_string())
                .parse()
                .context("Invalid DEFAULT_MEMORY_LIMIT_MB")?,
            default_cpu_limit_percent: env::var("DEFAULT_CPU_LIMIT_PERCENT")
                .unwrap_or_else(|_| "50".to_string())
                .parse()
                .context("Invalid DEFAULT_CPU_LIMIT_PERCENT")?,
            max_time_limit_ms: env::var("MAX_TIME_LIMIT_MS")
                .unwrap_or_else(|_| "30000".to_string())
                .parse()
                .context("Invalid MAX_TIME_LIMIT_MS")?,
            max_memory_limit_mb: env::var("MAX_MEMORY_LIMIT_MB")
                .unwrap_or_else(|_| "1024".to_string())
                .parse()
                .context("Invalid MAX_MEMORY_LIMIT_MB")?,
            max_cpu_limit_percent: env::var("MAX_CPU_LIMIT_PERCENT")
                .unwrap_or_else(|_| "100".to_string())
                .parse()
                .context("Invalid MAX_CPU_LIMIT_PERCENT")?,

            max_source_code_size_kb: env::var("MAX_SOURCE_CODE_SIZE_KB")
                .unwrap_or_else(|_| "100".to_string())
                .parse()
                .context("Invalid MAX_SOURCE_CODE_SIZE_KB")?,
            max_test_cases: env::var("MAX_TEST_CASES")
                .unwrap_or_else(|_| "100".to_string())
                .parse()
                .context("Invalid MAX_TEST_CASES")?,
            max_test_case_input_size_mb: env::var("MAX_TEST_CASE_INPUT_SIZE_MB")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .context("Invalid MAX_TEST_CASE_INPUT_SIZE_MB")?,
            max_test_case_output_size_mb: env::var("MAX_TEST_CASE_OUTPUT_SIZE_MB")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .context("Invalid MAX_TEST_CASE_OUTPUT_SIZE_MB")?,

            pool_size: env::var("POOL_SIZE")
                .unwrap_or_else(|_| "3".to_string())
                .parse()
                .context("Invalid POOL_SIZE")?,
        })
    }
}

use crate::config::Config;
use crate::pool::ContainerPool;
use crate::native_executor::NativeExecutor;
use crate::validator::Validator;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCase {
    pub input: String,
    pub expected_output: String,
    pub time_limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRequest {
    pub job_id: String,
    pub source_code: String,
    pub test_cases: Vec<TestCase>,
    pub global_time_limit: Option<u32>,
    pub memory_limit: Option<u32>,
    pub cpu_limit: Option<u32>,
    pub class_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Verdict {
    Accepted,
    WrongAnswer,
    CompilationError,
    RuntimeError,
    TimeLimitExceeded,
    MemoryLimitExceeded,
    SystemError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestCaseResult {
    pub test_case_index: u32,
    pub verdict: Verdict,
    pub actual_output: String,
    pub error_message: String,
    pub execution_time: u32,
    pub memory_used: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResponse {
    pub job_id: String,
    pub final_verdict: Verdict,
    pub test_case_results: Vec<TestCaseResult>,
    pub compilation_log: String,
    pub total_execution_time: u32,
    pub timestamp: i64,
    pub worker_info: String,
}

/// Response from the JVM Daemon
#[derive(Debug, Deserialize)]
struct DaemonResponse {
    success: bool,
    outputs: Option<Vec<String>>,
    times: Option<Vec<u64>>,
    errors: Option<Vec<String>>,
    compile_log: Option<String>,
    compile_error: Option<bool>,
    error: Option<String>,
}

pub struct Executor {
    pool: Option<Arc<ContainerPool>>,
    native_executor: Option<Arc<Mutex<NativeExecutor>>>,
    config: Config,
    validator: Validator,
    use_native: bool,
}

impl Executor {
    pub fn new(pool: Option<Arc<ContainerPool>>, config: Config) -> Self {
        let validator = Validator::new(config.clone());
        let use_native = config.use_native_execution;
        
        let native_executor = if use_native {
            match NativeExecutor::new() {
                Ok(executor) => {
                    info!("Native executor initialized (much faster than Docker!)");
                    Some(Arc::new(Mutex::new(executor)))
                }
                Err(e) => {
                    tracing::warn!("Failed to initialize native executor: {}. Falling back to Docker", e);
                    None
                }
            }
        } else {
            None
        };

        let is_native_available = native_executor.is_some();

        Self {
            pool,
            native_executor,
            config,
            validator,
            use_native: use_native && is_native_available,
        }
    }

    pub async fn execute_job(&self, job_data: &[u8]) -> Result<Vec<u8>> {
        // Parse request
        let request: ExecutionRequest = serde_json::from_slice(job_data)?;
        
        info!("Executing job: {} with {} test cases (mode: {})", 
              request.job_id, request.test_cases.len(),
              if self.use_native { "NATIVE" } else { "DOCKER" });

        // Validate request
        self.validator.validate_source_code(&request.source_code)?;
        self.validator.validate_test_cases(request.test_cases.len())?;

        let class_name = request.class_name.clone().unwrap_or_else(|| "Main".to_string());
        self.validator.validate_class_name(&class_name)?;

        let time_limit = self.validator.validate_time_limit(
            request.global_time_limit.unwrap_or(self.config.default_time_limit_ms)
        )?;

        // Validate all test case inputs
        for tc in &request.test_cases {
            self.validator.validate_test_case_input(&tc.input)?;
        }

        // Route to native or Docker executor
        if self.use_native {
            self.execute_native(request, class_name, time_limit).await
        } else {
            self.execute_docker(request, class_name, time_limit).await
        }
    }

    /// Fast native execution using local Java processes
    async fn execute_native(
        &self,
        request: ExecutionRequest,
        class_name: String,
        time_limit: u32,
    ) -> Result<Vec<u8>> {
        let start_time = std::time::Instant::now();

        let inputs: Vec<String> = request.test_cases.iter()
            .map(|tc| tc.input.clone())
            .collect();

        let native_executor = self.native_executor.as_ref()
            .ok_or_else(|| anyhow::anyhow!("Native executor not available"))?;
        
        let executor = native_executor.lock().await;
        
        let result = executor.execute_batch(
            &class_name,
            &request.source_code,
            inputs.clone(),
            time_limit,
        ).await?;

        let total_time_ms = start_time.elapsed().as_millis() as u32;

        // Handle compilation error
        if result.compile_error || !result.success {
            let response = ExecutionResponse {
                job_id: request.job_id,
                final_verdict: Verdict::CompilationError,
                test_case_results: vec![TestCaseResult {
                    test_case_index: 0,
                    verdict: Verdict::CompilationError,
                    actual_output: String::new(),
                    error_message: result.compile_log.clone(),
                    execution_time: 0,
                    memory_used: 0,
                }],
                compilation_log: result.compile_log,
                total_execution_time: total_time_ms,
                timestamp: chrono::Utc::now().timestamp(),
                worker_info: format!("{} (native)", self.config.worker_id),
            };
            return Ok(serde_json::to_vec(&response)?);
        }

        // Process results
        let mut test_case_results = Vec::new();
        let mut final_verdict = Verdict::Accepted;

        for (i, test_case) in request.test_cases.iter().enumerate() {
            let actual_output = result.outputs.get(i).cloned().unwrap_or_default();
            let exec_time = result.times.get(i).copied().unwrap_or(0) as u32;
            let error = result.errors.get(i).cloned().unwrap_or_default();

            let verdict = self.determine_verdict(&actual_output, &error, &test_case.expected_output);

            if verdict != Verdict::Accepted && final_verdict == Verdict::Accepted {
                final_verdict = verdict.clone();
            }

            test_case_results.push(TestCaseResult {
                test_case_index: i as u32,
                verdict,
                actual_output,
                error_message: error,
                execution_time: exec_time,
                memory_used: 0,
            });
        }

        let response = ExecutionResponse {
            job_id: request.job_id,
            final_verdict,
            test_case_results,
            compilation_log: String::new(),
            total_execution_time: total_time_ms,
            timestamp: chrono::Utc::now().timestamp(),
            worker_info: format!("{} (native)", self.config.worker_id),
        };

        info!("Job completed in {}ms (native execution - FAST!)", total_time_ms);

        Ok(serde_json::to_vec(&response)?)
    }

    /// Legacy Docker execution (slower)
    async fn execute_docker(
        &self,
        request: ExecutionRequest,
        class_name: String,
        time_limit: u32,
    ) -> Result<Vec<u8>> {
        let pool = self.pool.as_ref()
            .ok_or_else(|| anyhow::anyhow!("Docker pool not available"))?;

        // Prepare job for daemon
        let inputs: Vec<String> = request.test_cases.iter()
            .map(|tc| tc.input.clone())
            .collect();

        let daemon_job = serde_json::json!({
            "class_name": class_name,
            "source_code": request.source_code,
            "inputs": inputs,
            "timeout": time_limit,
            "memory": request.memory_limit.unwrap_or(256)
        });

        let start_time = std::time::Instant::now();

        // Execute on pooled container
        let total_timeout = (time_limit as u64) * (inputs.len() as u64) + 5000;
        let daemon_response_str = pool.execute(&daemon_job.to_string(), total_timeout).await?;
        
        let total_time_ms = start_time.elapsed().as_millis() as u32;

        // Parse daemon response
        let daemon_response: DaemonResponse = serde_json::from_str(&daemon_response_str)
            .map_err(|e| anyhow::anyhow!("Failed to parse daemon response: {} - raw: {}", e, daemon_response_str))?;

        // Handle compilation error
        if daemon_response.compile_error.unwrap_or(false) || !daemon_response.success {
            let error_msg = daemon_response.compile_log
                .or(daemon_response.error)
                .unwrap_or_else(|| "Unknown error".to_string());

            let response = ExecutionResponse {
                job_id: request.job_id,
                final_verdict: Verdict::CompilationError,
                test_case_results: vec![TestCaseResult {
                    test_case_index: 0,
                    verdict: Verdict::CompilationError,
                    actual_output: String::new(),
                    error_message: error_msg.clone(),
                    execution_time: 0,
                    memory_used: 0,
                }],
                compilation_log: error_msg,
                total_execution_time: total_time_ms,
                timestamp: chrono::Utc::now().timestamp(),
                worker_info: format!("{} (docker)", self.config.worker_id),
            };
            return Ok(serde_json::to_vec(&response)?);
        }

        // Process results
        let outputs = daemon_response.outputs.unwrap_or_default();
        let times = daemon_response.times.unwrap_or_default();
        let errors = daemon_response.errors.unwrap_or_default();

        let mut test_case_results = Vec::new();
        let mut final_verdict = Verdict::Accepted;

        for (i, test_case) in request.test_cases.iter().enumerate() {
            let actual_output = outputs.get(i).cloned().unwrap_or_default();
            let exec_time = times.get(i).copied().unwrap_or(0) as u32;
            let error = errors.get(i).cloned().unwrap_or_default();

            let verdict = self.determine_verdict(&actual_output, &error, &test_case.expected_output);

            if verdict != Verdict::Accepted && final_verdict == Verdict::Accepted {
                final_verdict = verdict.clone();
            }

            test_case_results.push(TestCaseResult {
                test_case_index: i as u32,
                verdict,
                actual_output,
                error_message: error,
                execution_time: exec_time,
                memory_used: 0,
            });
        }

        let response = ExecutionResponse {
            job_id: request.job_id,
            final_verdict,
            test_case_results,
            compilation_log: String::new(),
            total_execution_time: total_time_ms,
            timestamp: chrono::Utc::now().timestamp(),
            worker_info: format!("{} (docker)", self.config.worker_id),
        };

        info!("Job completed in {}ms (docker pool execution)", total_time_ms);

        Ok(serde_json::to_vec(&response)?)
    }

    fn determine_verdict(&self, actual: &str, error: &str, expected: &str) -> Verdict {
        if error.contains("TIME_LIMIT_EXCEEDED") {
            return Verdict::TimeLimitExceeded;
        }
        if error.contains("RUNTIME_ERROR") || error.contains("Exception") {
            return Verdict::RuntimeError;
        }
        if error.contains("OutOfMemoryError") {
            return Verdict::MemoryLimitExceeded;
        }

        let actual = actual.trim();
        let expected = expected.trim();

        if actual == expected {
            Verdict::Accepted
        } else {
            Verdict::WrongAnswer
        }
    }
}

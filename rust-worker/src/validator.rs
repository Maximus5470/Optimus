use crate::config::Config;
use crate::error::ExecutorError;
use anyhow::Result;

pub struct Validator {
    config: Config,
}

impl Validator {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn validate_source_code(&self, source_code: &str) -> Result<(), ExecutorError> {
        let size_kb = source_code.len() / 1024;
        
        if source_code.is_empty() {
            return Err(ExecutorError::Validation(
                "Source code cannot be empty".to_string(),
            ));
        }

        if size_kb > self.config.max_source_code_size_kb {
            return Err(ExecutorError::Validation(format!(
                "Source code too large: {}KB (max: {}KB)",
                size_kb, self.config.max_source_code_size_kb
            )));
        }

        // Check for potentially dangerous patterns
        if source_code.contains("Runtime.getRuntime()") {
            return Err(ExecutorError::Validation(
                "Runtime.getRuntime() is not allowed".to_string(),
            ));
        }

        if source_code.contains("ProcessBuilder") {
            return Err(ExecutorError::Validation(
                "ProcessBuilder is not allowed".to_string(),
            ));
        }

        if source_code.contains("java.io.File") && source_code.contains("delete") {
            return Err(ExecutorError::Validation(
                "File deletion is not allowed".to_string(),
            ));
        }

        Ok(())
    }

    pub fn validate_test_cases(&self, test_case_count: usize) -> Result<(), ExecutorError> {
        if test_case_count == 0 {
            return Err(ExecutorError::Validation(
                "At least one test case is required".to_string(),
            ));
        }

        if test_case_count > self.config.max_test_cases {
            return Err(ExecutorError::Validation(format!(
                "Too many test cases: {} (max: {})",
                test_case_count, self.config.max_test_cases
            )));
        }

        Ok(())
    }

    pub fn validate_test_case_input(&self, input: &str) -> Result<(), ExecutorError> {
        let size_mb = input.len() / (1024 * 1024);
        
        if size_mb > self.config.max_test_case_input_size_mb {
            return Err(ExecutorError::Validation(format!(
                "Test case input too large: {}MB (max: {}MB)",
                size_mb, self.config.max_test_case_input_size_mb
            )));
        }

        Ok(())
    }

    pub fn validate_time_limit(&self, time_limit_ms: u32) -> Result<u32, ExecutorError> {
        if time_limit_ms == 0 {
            return Ok(self.config.default_time_limit_ms);
        }

        if time_limit_ms > self.config.max_time_limit_ms {
            return Err(ExecutorError::Validation(format!(
                "Time limit too high: {}ms (max: {}ms)",
                time_limit_ms, self.config.max_time_limit_ms
            )));
        }

        Ok(time_limit_ms)
    }

    pub fn validate_memory_limit(&self, memory_limit_mb: u32) -> Result<u32, ExecutorError> {
        if memory_limit_mb == 0 {
            return Ok(self.config.default_memory_limit_mb);
        }

        if memory_limit_mb > self.config.max_memory_limit_mb {
            return Err(ExecutorError::Validation(format!(
                "Memory limit too high: {}MB (max: {}MB)",
                memory_limit_mb, self.config.max_memory_limit_mb
            )));
        }

        Ok(memory_limit_mb)
    }

    pub fn validate_cpu_limit(&self, cpu_limit_percent: u32) -> Result<u32, ExecutorError> {
        if cpu_limit_percent == 0 {
            return Ok(self.config.default_cpu_limit_percent);
        }

        if cpu_limit_percent > self.config.max_cpu_limit_percent {
            return Err(ExecutorError::Validation(format!(
                "CPU limit too high: {}% (max: {}%)",
                cpu_limit_percent, self.config.max_cpu_limit_percent
            )));
        }

        Ok(cpu_limit_percent)
    }

    pub fn validate_class_name(&self, class_name: &str) -> Result<(), ExecutorError> {
        if class_name.is_empty() {
            return Err(ExecutorError::Validation(
                "Class name cannot be empty".to_string(),
            ));
        }

        // Check for valid Java identifier
        if !class_name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        {
            return Err(ExecutorError::Validation(
                "Invalid class name: must be a valid Java identifier".to_string(),
            ));
        }

        // Check first character is not a digit
        if class_name.chars().next().unwrap().is_numeric() {
            return Err(ExecutorError::Validation(
                "Invalid class name: cannot start with a digit".to_string(),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config {
            redis_url: "".to_string(),
            redis_request_queue: "".to_string(),
            redis_response_queue: "".to_string(),
            worker_id: "".to_string(),
            worker_concurrency: 1,
            poll_interval_ms: 100,
            auto_scale_workers: false,
            min_workers: 4,
            max_workers: 8,
            docker_image: "".to_string(),
            docker_network_mode: "".to_string(),
            use_native_execution: false,
            default_time_limit_ms: 5000,
            default_memory_limit_mb: 256,
            default_cpu_limit_percent: 50,
            max_time_limit_ms: 30000,
            max_memory_limit_mb: 1024,
            max_cpu_limit_percent: 100,
            max_source_code_size_kb: 100,
            max_test_cases: 100,
            max_test_case_input_size_mb: 10,
            max_test_case_output_size_mb: 10,
            pool_size: 3,
        }
    }

    #[test]
    fn test_validate_source_code() {
        let validator = Validator::new(test_config());
        
        assert!(validator.validate_source_code("public class Main {}").is_ok());
        assert!(validator.validate_source_code("").is_err());
        assert!(validator.validate_source_code("Runtime.getRuntime()").is_err());
    }

    #[test]
    fn test_validate_class_name() {
        let validator = Validator::new(test_config());
        
        assert!(validator.validate_class_name("Main").is_ok());
        assert!(validator.validate_class_name("MyClass123").is_ok());
        assert!(validator.validate_class_name("").is_err());
        assert!(validator.validate_class_name("123Class").is_err());
        assert!(validator.validate_class_name("My-Class").is_err());
    }
}

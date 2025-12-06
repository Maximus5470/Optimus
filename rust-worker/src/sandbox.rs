use crate::error::ExecutorError;
use anyhow::{Context, Result};
use bollard::container::{Config, RemoveContainerOptions, WaitContainerOptions};
use bollard::image::ListImagesOptions;
use bollard::Docker;
use futures::StreamExt;
use std::collections::HashMap;
use tempfile::TempDir;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tracing::{debug, info, warn};

pub struct Sandbox {
    docker: Docker,
    image: String,
    temp_dir: TempDir,
    container_id: Option<String>,
}

pub struct SandboxConfig {
    pub class_name: String,
    pub source_code: String,
    pub inputs: Vec<String>,  // Multiple inputs for batch execution
    pub time_limit_ms: u32,
    pub memory_limit_mb: u32,
    pub cpu_limit_percent: u32,
}

#[derive(Debug, Clone)]
pub struct SandboxResult {
    pub exit_code: i64,
    pub stdout: String,
    pub stderr: String,
    pub execution_time_ms: u64,
}

#[derive(Debug)]
pub struct BatchResult {
    pub compilation_success: bool,
    pub compilation_log: String,
    pub test_results: Vec<SandboxResult>,
    pub total_time_ms: u64,
}

impl Sandbox {
    pub async fn new(docker: Docker, image: String) -> Result<Self> {
        let temp_dir = TempDir::new().context("Failed to create temp directory")?;
        
        Ok(Self {
            docker,
            image,
            temp_dir,
            container_id: None,
        })
    }

    pub async fn execute_batch(&mut self, config: SandboxConfig) -> Result<BatchResult> {
        // Create directory structure
        let code_dir = self.temp_dir.path().join("code");
        let input_dir = self.temp_dir.path().join("input");
        let output_dir = self.temp_dir.path().join("output");
        let logs_dir = self.temp_dir.path().join("logs");

        fs::create_dir_all(&code_dir).await?;
        fs::create_dir_all(&input_dir).await?;
        fs::create_dir_all(&output_dir).await?;
        fs::create_dir_all(&logs_dir).await?;

        // Write source code
        let source_file = code_dir.join(format!("{}.java", config.class_name));
        let mut file = fs::File::create(&source_file).await?;
        file.write_all(config.source_code.as_bytes()).await?;
        file.sync_all().await?;
        drop(file);

        // Write all inputs as input_0.txt, input_1.txt, etc.
        for (i, input) in config.inputs.iter().enumerate() {
            let input_file = input_dir.join(format!("input_{}.txt", i));
            let mut file = fs::File::create(&input_file).await?;
            file.write_all(input.as_bytes()).await?;
            file.sync_all().await?;
            drop(file);
        }

        debug!("Created sandbox files in {:?} for {} test cases", 
               self.temp_dir.path(), config.inputs.len());

        // Create and run container
        let container_id = self.create_container(&config).await?;
        self.container_id = Some(container_id.clone());

        let start_time = std::time::Instant::now();
        
        self.docker
            .start_container::<String>(&container_id, None)
            .await
            .context("Failed to start container")?;

        debug!("Container started: {}", container_id);

        // Wait for container with timeout (total time for all test cases)
        let total_timeout = config.time_limit_ms as u64 * config.inputs.len() as u64 + 5000;
        let timeout = tokio::time::Duration::from_millis(total_timeout);
        let wait_result = tokio::time::timeout(
            timeout,
            self.wait_for_container(&container_id),
        )
        .await;

        let total_time_ms = start_time.elapsed().as_millis() as u64;

        let container_exit_code = match wait_result {
            Ok(Ok(code)) => code,
            Ok(Err(e)) => {
                warn!("Container wait error: {}", e);
                -1
            }
            Err(_) => {
                warn!("Container timeout, killing");
                let _ = self.docker.kill_container::<String>(&container_id, None).await;
                return Err(ExecutorError::TimeLimit.into());
            }
        };

        // Check compilation status
        let status_file = output_dir.join("status.txt");
        let status = fs::read_to_string(&status_file).await.unwrap_or_default();
        let compilation_success = status.trim() == "COMPILATION_OK";

        let compile_log = logs_dir.join("compile.log");
        let compilation_log = fs::read_to_string(&compile_log).await.unwrap_or_default();

        // If compilation failed, return early with compilation error
        if !compilation_success || container_exit_code == 2 {
            let error_file = output_dir.join("error_0.txt");
            let error_msg = fs::read_to_string(&error_file).await.unwrap_or(compilation_log.clone());
            
            return Ok(BatchResult {
                compilation_success: false,
                compilation_log: error_msg,
                test_results: vec![],
                total_time_ms,
            });
        }

        // Read all outputs
        let mut test_results = Vec::new();
        for i in 0..config.inputs.len() {
            let output_file = output_dir.join(format!("output_{}.txt", i));
            let error_file = output_dir.join(format!("error_{}.txt", i));
            let time_file = output_dir.join(format!("time_{}.txt", i));

            let stdout = fs::read_to_string(&output_file).await.unwrap_or_default();
            let stderr = fs::read_to_string(&error_file).await.unwrap_or_default();
            
            // Parse time file: first line is execution time, second line is exit code
            let time_content = fs::read_to_string(&time_file).await.unwrap_or_default();
            let lines: Vec<&str> = time_content.lines().collect();
            let execution_time_ms = lines.get(0)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let exit_code = lines.get(1)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);

            test_results.push(SandboxResult {
                exit_code,
                stdout,
                stderr,
                execution_time_ms,
            });
        }

        debug!("Container finished: total_time={}ms, {} test cases processed", 
               total_time_ms, test_results.len());

        Ok(BatchResult {
            compilation_success: true,
            compilation_log,
            test_results,
            total_time_ms,
        })
    }

    async fn create_container(&self, config: &SandboxConfig) -> Result<String> {
        let code_mount = format!("{}:/sandbox/code:rw", self.temp_dir.path().join("code").display());
        let input_mount = format!("{}:/sandbox/input:ro", self.temp_dir.path().join("input").display());
        let output_mount = format!("{}:/sandbox/output:rw", self.temp_dir.path().join("output").display());
        let logs_mount = format!("{}:/sandbox/logs:rw", self.temp_dir.path().join("logs").display());

        let env = vec![
            format!("CLASS_NAME={}", config.class_name),
            format!("TIMEOUT={}", config.time_limit_ms / 1000),
            format!("MEMORY_LIMIT={}", config.memory_limit_mb),
        ];

        let memory_bytes = (config.memory_limit_mb as i64) * 1024 * 1024;
        let nano_cpus = (config.cpu_limit_percent as i64) * 10_000_000;

        let host_config = bollard::models::HostConfig {
            binds: Some(vec![code_mount, input_mount, output_mount, logs_mount]),
            network_mode: Some("none".to_string()),
            memory: Some(memory_bytes),
            memory_swap: Some(memory_bytes),
            nano_cpus: Some(nano_cpus),
            pids_limit: Some(50),
            readonly_rootfs: Some(true),
            tmpfs: Some({
                let mut map = HashMap::new();
                map.insert("/tmp".to_string(), "rw,size=10m".to_string());
                map
            }),
            ..Default::default()
        };

        let container_config = Config {
            image: Some(self.image.clone()),
            env: Some(env),
            host_config: Some(host_config),
            network_disabled: Some(true),
            ..Default::default()
        };

        let response = self.docker.create_container::<String, String>(None, container_config).await?;
        Ok(response.id)
    }

    async fn wait_for_container(&self, container_id: &str) -> Result<i64> {
        let mut stream = self.docker.wait_container(container_id, None::<WaitContainerOptions<String>>);

        while let Some(result) = stream.next().await {
            let response = result?;
            return Ok(response.status_code);
        }
        Ok(-1)
    }

    pub async fn cleanup(&mut self) -> Result<()> {
        if let Some(container_id) = &self.container_id {
            let _ = self.docker.remove_container(container_id, Some(RemoveContainerOptions {
                force: true,
                ..Default::default()
            })).await;
        }
        Ok(())
    }
}

pub async fn verify_image_exists(docker: &Docker, image: &str) -> Result<()> {
    let mut filters = HashMap::new();
    filters.insert("reference".to_string(), vec![image.to_string()]);

    let images = docker.list_images(Some(ListImagesOptions {
        filters,
        ..Default::default()
    })).await?;

    if images.is_empty() {
        anyhow::bail!("Sandbox image '{}' not found. Build it first!", image);
    }

    info!("Sandbox image '{}' found", image);
    Ok(())
}

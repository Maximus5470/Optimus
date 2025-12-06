use anyhow::{Context, Result};
use bollard::container::{Config, CreateContainerOptions, RemoveContainerOptions, StartContainerOptions};
use bollard::Docker;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, Semaphore};
use tracing::{debug, error, info, warn};

const BASE_PORT: u16 = 9000;

/// Container info with its assigned port
struct ContainerInfo {
    id: String,
    port: u16,
}

/// High-performance container pool with TCP communication
pub struct ContainerPool {
    docker: Docker,
    image: String,
    containers: Arc<Mutex<Vec<ContainerInfo>>>,
    available: Arc<Semaphore>,
    pool_size: usize,
    memory_limit_mb: u32,
    cpu_limit_percent: u32,
}

impl ContainerPool {
    pub fn new(
        docker: Docker,
        image: String,
        pool_size: usize,
        memory_limit_mb: u32,
        cpu_limit_percent: u32,
    ) -> Self {
        Self {
            docker,
            image,
            containers: Arc::new(Mutex::new(Vec::new())),
            available: Arc::new(Semaphore::new(0)),
            pool_size,
            memory_limit_mb,
            cpu_limit_percent,
        }
    }

    /// Initialize the container pool with TCP-enabled daemons
    pub async fn initialize(&self) -> Result<()> {
        info!("Initializing TCP container pool with {} containers...", self.pool_size);

        for i in 0..self.pool_size {
            let port = BASE_PORT + i as u16;
            match self.create_tcp_container(i, port).await {
                Ok(container_id) => {
                    // Wait for daemon to be ready
                    tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                    
                    // Verify TCP connection works
                    if self.verify_daemon(port).await {
                        let mut containers = self.containers.lock().await;
                        containers.push(ContainerInfo { id: container_id.clone(), port });
                        self.available.add_permits(1);
                        info!("Container {} ready on port {} ({})", i, port, &container_id[..12]);
                    } else {
                        warn!("Container {} daemon not responding on port {}", i, port);
                    }
                }
                Err(e) => {
                    error!("Failed to create container {}: {}", i, e);
                }
            }
        }

        let count = self.containers.lock().await.len();
        info!("TCP container pool initialized with {} containers", count);
        Ok(())
    }

    /// Verify daemon is accepting connections
    async fn verify_daemon(&self, port: u16) -> bool {
        for _ in 0..5 {
            match TcpStream::connect(format!("127.0.0.1:{}", port)).await {
                Ok(_) => return true,
                Err(_) => {
                    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
                }
            }
        }
        false
    }

    /// Create a container with TCP port mapping
    async fn create_tcp_container(&self, index: usize, port: u16) -> Result<String> {
        let container_name = format!("java-sandbox-tcp-{}", index);

        // Remove existing container if any
        let _ = self.docker.remove_container(
            &container_name,
            Some(RemoveContainerOptions { force: true, ..Default::default() }),
        ).await;

        let memory_bytes = (self.memory_limit_mb as i64) * 1024 * 1024;
        let nano_cpus = (self.cpu_limit_percent as i64) * 10_000_000;

        // Port mapping: host:container
        let mut port_bindings = HashMap::new();
        port_bindings.insert(
            "9000/tcp".to_string(),
            Some(vec![bollard::models::PortBinding {
                host_ip: Some("127.0.0.1".to_string()),
                host_port: Some(port.to_string()),
            }]),
        );

        let host_config = bollard::models::HostConfig {
            port_bindings: Some(port_bindings),
            memory: Some(memory_bytes),
            memory_swap: Some(memory_bytes),
            nano_cpus: Some(nano_cpus),
            pids_limit: Some(100),
            ..Default::default()
        };

        // Exposed ports
        let mut exposed_ports = HashMap::new();
        exposed_ports.insert("9000/tcp".to_string(), HashMap::new());

        let container_config = Config {
            image: Some(self.image.clone()),
            host_config: Some(host_config),
            exposed_ports: Some(exposed_ports),
            tty: Some(false),
            ..Default::default()
        };

        let create_options = CreateContainerOptions {
            name: container_name.clone(),
            ..Default::default()
        };

        let response = self.docker
            .create_container(Some(create_options), container_config)
            .await
            .context("Failed to create container")?;

        self.docker
            .start_container(&response.id, None::<StartContainerOptions<String>>)
            .await
            .context("Failed to start container")?;

        // Wait for JVM to start
        tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

        Ok(response.id)
    }

    /// Execute a job via TCP - FAST!
    pub async fn execute(&self, job_json: &str, timeout_ms: u64) -> Result<String> {
        // Wait for an available container
        let _permit = self.available.acquire().await.map_err(|_| anyhow::anyhow!("Pool closed"))?;
        
        // Get a container's port
        let port = {
            let containers = self.containers.lock().await;
            containers.first().map(|c| c.port).ok_or_else(|| anyhow::anyhow!("No containers available"))?
        };

        debug!("Connecting to daemon on port {}", port);

        // Connect via TCP
        let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
            .await
            .context("Failed to connect to daemon")?;

        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);

        // Send job
        let job_line = format!("{}\n", job_json);
        writer.write_all(job_line.as_bytes()).await?;
        writer.flush().await?;

        // Read response with timeout
        let timeout = tokio::time::Duration::from_millis(timeout_ms + 1000);
        let result = tokio::time::timeout(timeout, async {
            let mut response = String::new();
            reader.read_line(&mut response).await?;
            Ok::<String, anyhow::Error>(response)
        }).await;

        // Release container back to pool
        self.available.add_permits(1);

        match result {
            Ok(Ok(response)) => {
                let trimmed = response.trim().to_string();
                if trimmed.is_empty() {
                    return Err(anyhow::anyhow!("Empty response from daemon"));
                }
                debug!("Received response ({} chars)", trimmed.len());
                Ok(trimmed)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err(anyhow::anyhow!("Timeout waiting for daemon response")),
        }
    }

    /// Shutdown the pool
    pub async fn shutdown(&self) -> Result<()> {
        info!("Shutting down TCP container pool...");
        
        let containers = self.containers.lock().await;
        for info in containers.iter() {
            let _ = self.docker.remove_container(
                &info.id,
                Some(RemoveContainerOptions { force: true, ..Default::default() }),
            ).await;
        }

        info!("TCP container pool shut down");
        Ok(())
    }
}

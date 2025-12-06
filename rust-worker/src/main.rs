mod config;
mod executor;
mod pool;
mod queue;
mod validator;
mod error;
mod native_executor;

use anyhow::Result;
use std::sync::Arc;
use tracing::{info, error};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables
    dotenv::dotenv().ok();

    // Initialize logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer().json())
        .init();

    info!("Starting Java Executor Agent (with Container Pool)");

    // Load configuration
    let config = config::Config::from_env()?;
    
    // Apply auto-scaling
    let actual_concurrency = if config.auto_scale_workers {
        let cpu_count = num_cpus::get();
        let scaled = cpu_count.max(config.min_workers).min(config.max_workers);
        info!("Auto-scaling: {} CPU cores detected, using {} workers (min: {}, max: {})",
              cpu_count, scaled, config.min_workers, config.max_workers);
        scaled
    } else {
        config.worker_concurrency
    };
    
    info!("Configuration loaded: worker_id={}, concurrency={}, mode={}", 
          config.worker_id, actual_concurrency,
          if config.use_native_execution { "NATIVE" } else { "DOCKER" });

    // Initialize Redis connection
    let redis_client = redis::Client::open(config.redis_url.as_str())?;
    let redis_conn = redis_client.get_connection_manager().await?;
    info!("Connected to Redis");

    // Initialize execution backend
    let pool = if config.use_native_execution {
        info!("Using NATIVE execution (no Docker overhead - much faster!)");
        None
    } else {
        info!("Using DOCKER execution (legacy mode)");
        let docker = bollard::Docker::connect_with_local_defaults()?;
        info!("Connected to Docker daemon");
        
        let pool = Arc::new(pool::ContainerPool::new(
            docker.clone(),
            config.docker_image.clone(),
            config.pool_size,
            config.default_memory_limit_mb,
            config.default_cpu_limit_percent,
        ));
        
        pool.initialize().await?;
        info!("Container pool ready with {} warm containers", config.pool_size);
        Some(pool)
    };

    // Create worker components
    let queue_manager = queue::QueueManager::new(
        redis_conn.clone(),
        config.redis_request_queue.clone(),
        config.redis_response_queue.clone(),
    );

    let executor = Arc::new(executor::Executor::new(pool.clone(), config.clone()));

    // Setup graceful shutdown
    let pool_shutdown = pool.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.ok();
        info!("Received shutdown signal, cleaning up...");
        if let Some(p) = pool_shutdown {
            let _ = p.shutdown().await;
        }
        std::process::exit(0);
    });

    // Start multiple worker tasks for parallel processing
    info!("Starting {} worker tasks for parallel job processing...", actual_concurrency);
    
    let mut handles = Vec::new();
    
    for worker_num in 0..actual_concurrency {
        let queue_mgr = queue_manager.clone();
        let exec = executor.clone();
        let worker_id = format!("{}-{}", config.worker_id, worker_num);
        let poll_interval = config.poll_interval_ms;
        
        let handle = tokio::spawn(async move {
            let mut stats = WorkerStats::default();
            info!("[{}] Worker task started", worker_id);

            loop {
                match queue_mgr.fetch_job().await {
                    Ok(Some(job_data)) => {
                        info!("[{}] Received job", worker_id);
                        stats.total_jobs += 1;

                        match exec.execute_job(&job_data).await {
                            Ok(response_data) => {
                                if let Err(e) = queue_mgr.publish_response(&response_data).await {
                                    error!("[{}] Failed to publish response: {}", worker_id, e);
                                    stats.failed_jobs += 1;
                                } else {
                                    stats.successful_jobs += 1;
                                    info!("[{}] Job completed successfully", worker_id);
                                }
                            }
                            Err(e) => {
                                error!("[{}] Job execution failed: {}", worker_id, e);
                                stats.failed_jobs += 1;
                                
                                if let Err(e) = queue_mgr.publish_error_response(&job_data, &e.to_string()).await {
                                    error!("[{}] Failed to publish error response: {}", worker_id, e);
                                }
                            }
                        }

                        // Log stats periodically
                        if stats.total_jobs % 10 == 0 {
                            info!(
                                "[{}] Stats: total={}, successful={}, failed={}",
                                worker_id, stats.total_jobs, stats.successful_jobs, stats.failed_jobs
                            );
                        }
                    }
                    Ok(None) => {
                        // No jobs available, sleep briefly
                        tokio::time::sleep(tokio::time::Duration::from_millis(poll_interval)).await;
                    }
                    Err(e) => {
                        error!("[{}] Failed to fetch job: {}", worker_id, e);
                        tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
                    }
                }
            }
        });
        
        handles.push(handle);
    }

    info!("All {} worker tasks running", actual_concurrency);

    // Wait for all workers (they run forever until shutdown)
    for handle in handles {
        handle.await?;
    }

    Ok(())
}

#[derive(Default)]
struct WorkerStats {
    total_jobs: u64,
    successful_jobs: u64,
    failed_jobs: u64,
}

use anyhow::Result;
use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use tracing::{debug, error};

#[derive(Clone)]
pub struct QueueManager {
    conn: ConnectionManager,
    request_queue: String,
    response_queue: String,
}

impl QueueManager {
    pub fn new(
        conn: ConnectionManager,
        request_queue: String,
        response_queue: String,
    ) -> Self {
        Self {
            conn,
            request_queue,
            response_queue,
        }
    }

    /// Fetch a job from the request queue (blocking pop with timeout)
    pub async fn fetch_job(&self) -> Result<Option<Vec<u8>>> {
        let mut conn = self.conn.clone();
        
        // BRPOP with 1 second timeout
        let result: Option<(String, Vec<u8>)> = conn
            .brpop(&self.request_queue, 1.0)
            .await?;

        match result {
            Some((_, data)) => {
                debug!("Fetched job from queue: {} bytes", data.len());
                Ok(Some(data))
            }
            None => Ok(None),
        }
    }

    /// Publish a response to the response queue
    pub async fn publish_response(&self, response_data: &[u8]) -> Result<()> {
        let mut conn = self.conn.clone();
        
        let _: i32 = conn.lpush(&self.response_queue, response_data).await?;
        debug!("Published response to queue: {} bytes", response_data.len());
        
        Ok(())
    }

    /// Publish an error response (when job execution fails catastrophically)
    pub async fn publish_error_response(&self, _job_data: &[u8], error_msg: &str) -> Result<()> {
        // Try to extract job_id from the request
        // For now, we'll create a minimal error response
        // In production, you'd parse the Cap'n Proto message to get the job_id
        
        error!("Publishing error response: {}", error_msg);
        
        // Create a simple error response
        // This is a placeholder - you'd use Cap'n Proto to create a proper response
        let error_response = format!("ERROR: {}", error_msg);
        
        self.publish_response(error_response.as_bytes()).await
    }

    /// Get queue length (for monitoring)
    pub async fn get_queue_length(&self) -> Result<usize> {
        let mut conn = self.conn.clone();
        let len: usize = conn.llen(&self.request_queue).await?;
        Ok(len)
    }

    /// Health check
    pub async fn ping(&self) -> Result<()> {
        let mut conn = self.conn.clone();
        let _: String = redis::cmd("PING").query_async(&mut conn).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests require a running Redis instance
    // Run with: cargo test --test integration_tests

    #[tokio::test]
    #[ignore] // Ignore by default, run with --ignored flag
    async fn test_queue_operations() {
        let client = redis::Client::open("redis://localhost:6379").unwrap();
        let conn = client.get_connection_manager().await.unwrap();
        
        let queue = QueueManager::new(
            conn,
            "test:requests".to_string(),
            "test:responses".to_string(),
        );

        // Test ping
        assert!(queue.ping().await.is_ok());

        // Test queue length
        let len = queue.get_queue_length().await.unwrap();
        assert!(len >= 0);
    }
}

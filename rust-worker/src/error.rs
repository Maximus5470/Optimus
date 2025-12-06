use thiserror::Error;

#[derive(Error, Debug)]
pub enum ExecutorError {
    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Docker error: {0}")]
    Docker(String),

    #[error("Compilation error: {0}")]
    Compilation(String),

    #[error("Runtime error: {0}")]
    Runtime(String),

    #[error("Time limit exceeded")]
    TimeLimit,

    #[error("Memory limit exceeded")]
    MemoryLimit,

    #[error("System error: {0}")]
    System(String),

    #[error("Redis error: {0}")]
    Redis(#[from] redis::RedisError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(String),
}

impl ExecutorError {
    pub fn is_user_error(&self) -> bool {
        matches!(
            self,
            ExecutorError::Validation(_)
                | ExecutorError::Compilation(_)
                | ExecutorError::Runtime(_)
                | ExecutorError::TimeLimit
                | ExecutorError::MemoryLimit
        )
    }

    pub fn is_system_error(&self) -> bool {
        !self.is_user_error()
    }
}

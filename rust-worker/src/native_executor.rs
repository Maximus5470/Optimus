use anyhow::{Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;
use tokio::fs;
use tracing::debug;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

/// Native process-based execution (no Docker overhead)
pub struct NativeExecutor {
    java_home: PathBuf,
    work_dir: TempDir,
}

#[derive(Debug)]
pub struct ExecutionResult {
    pub success: bool,
    pub outputs: Vec<String>,
    pub times: Vec<u64>,
    pub errors: Vec<String>,
    pub compile_log: String,
    pub compile_error: bool,
}

impl NativeExecutor {
    pub fn new() -> Result<Self> {
        let java_home = Self::find_java_home()?;
        let work_dir = TempDir::new().context("Failed to create temp work directory")?;
        
        debug!("Native executor initialized with Java: {}", java_home.display());
        
        Ok(Self { java_home, work_dir })
    }

    /// Find Java installation on the system
    fn find_java_home() -> Result<PathBuf> {
        // Try JAVA_HOME environment variable
        if let Ok(java_home) = std::env::var("JAVA_HOME") {
            let path = PathBuf::from(java_home);
            if path.exists() {
                return Ok(path);
            }
        }

        // Try to find java in PATH
        #[cfg(target_os = "windows")]
        {
            if let Ok(output) = Command::new("where").arg("java").output() {
                if output.status.success() {
                    let java_path = String::from_utf8_lossy(&output.stdout);
                    if let Some(line) = java_path.lines().next() {
                        let path = PathBuf::from(line.trim());
                        if let Some(parent) = path.parent() {
                            if let Some(java_home) = parent.parent() {
                                return Ok(java_home.to_path_buf());
                            }
                        }
                    }
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            if let Ok(output) = Command::new("which").arg("java").output() {
                if output.status.success() {
                    let java_path = String::from_utf8_lossy(&output.stdout);
                    let path = PathBuf::from(java_path.trim());
                    if let Some(parent) = path.parent() {
                        if let Some(java_home) = parent.parent() {
                            return Ok(java_home.to_path_buf());
                        }
                    }
                }
            }
        }

        anyhow::bail!("Java not found. Please set JAVA_HOME or install Java")
    }

    /// Execute Java code with multiple test cases (batch mode)
    pub async fn execute_batch(
        &self,
        class_name: &str,
        source_code: &str,
        inputs: Vec<String>,
        timeout_ms: u32,
    ) -> Result<ExecutionResult> {
        let start_time = Instant::now();

        // Write source file
        let source_file = self.work_dir.path().join(format!("{}.java", class_name));
        fs::write(&source_file, source_code).await
            .context("Failed to write source file")?;

        // Compile
        let compile_result = self.compile(class_name, &source_file).await?;
        if !compile_result.success {
            return Ok(ExecutionResult {
                success: false,
                outputs: vec![],
                times: vec![],
                errors: vec![],
                compile_log: compile_result.log,
                compile_error: true,
            });
        }

        // Execute each test case
        let mut outputs = Vec::new();
        let mut times = Vec::new();
        let mut errors = Vec::new();

        for input in inputs {
            match self.run_single(class_name, &input, timeout_ms).await {
                Ok((output, exec_time)) => {
                    outputs.push(output);
                    times.push(exec_time);
                    errors.push(String::new());
                }
                Err(e) => {
                    outputs.push(String::new());
                    times.push(0);
                    errors.push(e.to_string());
                }
            }
        }

        debug!("Batch execution completed in {:?}", start_time.elapsed());

        Ok(ExecutionResult {
            success: true,
            outputs,
            times,
            errors,
            compile_log: compile_result.log,
            compile_error: false,
        })
    }

    /// Compile Java source code
    async fn compile(&self, _class_name: &str, source_file: &Path) -> Result<CompileResult> {
        let javac = self.java_home.join("bin").join(if cfg!(windows) { "javac.exe" } else { "javac" });

        let mut cmd = Command::new(&javac);
        cmd.arg("-d")
            .arg(self.work_dir.path())
            .arg(source_file)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // On Windows, hide the console window
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        debug!("Compiling: {:?}", cmd);

        let output = tokio::task::spawn_blocking(move || cmd.output())
            .await?
            .context("Failed to execute javac")?;

        let log = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        Ok(CompileResult {
            success: output.status.success(),
            log,
        })
    }

    /// Run a single test case
    async fn run_single(&self, class_name: &str, input: &str, timeout_ms: u32) -> Result<(String, u64)> {
        let java = self.java_home.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });

        let mut cmd = Command::new(&java);
        cmd.current_dir(self.work_dir.path())
            .arg("-Xmx256m") // Memory limit
            .arg("-XX:+UseSerialGC") // Faster GC for short-lived processes
            .arg("-XX:TieredStopAtLevel=1") // Faster startup
            .arg(class_name)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // On Windows, hide the console window
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let start_time = Instant::now();

        let mut child = cmd.spawn().context("Failed to spawn java process")?;

        // Write input
        if let Some(mut stdin) = child.stdin.take() {
            tokio::task::spawn_blocking({
                let input = input.to_string();
                move || stdin.write_all(input.as_bytes())
            }).await??;
        }

        // Wait with timeout
        let timeout = Duration::from_millis(timeout_ms as u64);
        let output = tokio::time::timeout(timeout, async {
            tokio::task::spawn_blocking(move || child.wait_with_output()).await?
        })
        .await
        .context("Execution timeout")??;

        let exec_time = start_time.elapsed().as_millis() as u64;

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            anyhow::bail!("Runtime error: {}", stderr);
        }

        Ok((stdout, exec_time))
    }

    /// Cleanup work directory (called automatically on drop)
    pub async fn cleanup(&self) -> Result<()> {
        // TempDir automatically cleans up on drop
        Ok(())
    }
}

struct CompileResult {
    success: bool,
    log: String,
}

impl Drop for NativeExecutor {
    fn drop(&mut self) {
        debug!("Cleaning up native executor work directory");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_hello_world() {
        let executor = NativeExecutor::new().unwrap();
        let source = r#"
            public class Main {
                public static void main(String[] args) {
                    System.out.println("Hello, World!");
                }
            }
        "#;

        let result = executor.execute_batch("Main", source, vec!["".to_string()], 5000).await.unwrap();
        
        assert!(result.success);
        assert!(!result.compile_error);
        assert_eq!(result.outputs.len(), 1);
        assert_eq!(result.outputs[0].trim(), "Hello, World!");
    }

    #[tokio::test]
    async fn test_add_numbers() {
        let executor = NativeExecutor::new().unwrap();
        let source = r#"
            import java.util.Scanner;
            public class Main {
                public static void main(String[] args) {
                    Scanner sc = new Scanner(System.in);
                    int a = sc.nextInt();
                    int b = sc.nextInt();
                    System.out.println(a + b);
                }
            }
        "#;

        let result = executor.execute_batch(
            "Main",
            source,
            vec!["5 3".to_string(), "10 20".to_string()],
            5000
        ).await.unwrap();
        
        assert!(result.success);
        assert_eq!(result.outputs.len(), 2);
        assert_eq!(result.outputs[0].trim(), "8");
        assert_eq!(result.outputs[1].trim(), "30");
    }
}

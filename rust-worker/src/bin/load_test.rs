// Load test utility for the Java executor
use anyhow::Result;
use redis::AsyncCommands;
use serde_json::json;
use std::time::Instant;

#[tokio::main]
async fn main() -> Result<()> {
    println!("🚀 Java Executor Load Test\n");

    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    let num_jobs = std::env::var("NUM_JOBS")
        .unwrap_or_else(|_| "100".to_string())
        .parse::<usize>()?;

    println!("Configuration:");
    println!("  Redis: {}", redis_url);
    println!("  Jobs: {}\n", num_jobs);

    let client = redis::Client::open(redis_url.as_str())?;
    let mut conn = client.get_connection_manager().await?;

    // Test programs
    let test_programs = vec![
        // Simple Hello World
        (
            "Hello World",
            r#"public class Main {
    public static void main(String[] args) {
        System.out.println("Hello, World!");
    }
}"#,
            vec![("", "Hello, World!")],
        ),
        // Input/Output
        (
            "Add Two Numbers",
            r#"import java.util.Scanner;
public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        int a = sc.nextInt();
        int b = sc.nextInt();
        System.out.println(a + b);
    }
}"#,
            vec![("5 3", "8"), ("10 20", "30")],
        ),
        // Factorial
        (
            "Factorial",
            r#"import java.util.Scanner;
public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        int n = sc.nextInt();
        long result = 1;
        for (int i = 1; i <= n; i++) {
            result *= i;
        }
        System.out.println(result);
    }
}"#,
            vec![("5", "120"), ("10", "3628800")],
        ),
    ];

    println!("Submitting {} jobs...", num_jobs);
    let start = Instant::now();

    for i in 0..num_jobs {
        let (_name, code, test_cases) = &test_programs[i % test_programs.len()];
        
        let job = json!({
            "job_id": format!("load-test-{}", i),
            "source_code": code,
            "test_cases": test_cases.iter().map(|(input, output)| {
                json!({
                    "input": input,
                    "expected_output": output,
                    "time_limit": null
                })
            }).collect::<Vec<_>>(),
            "global_time_limit": 5000,
            "memory_limit": 256,
            "cpu_limit": 50,
            "class_name": "Main"
        });

        let job_data = serde_json::to_vec(&job)?;
        conn.lpush::<_, _, ()>("execution:requests", job_data).await?;
    }

    let submit_time = start.elapsed();
    println!("✅ Submitted {} jobs in {:?}\n", num_jobs, submit_time);

    println!("Waiting for results...");
    let mut results_received = 0;
    let mut verdicts = std::collections::HashMap::new();

    while results_received < num_jobs {
        let result: Option<(String, Vec<u8>)> = conn
            .brpop("execution:responses", 5.0)
            .await?;

        if let Some((_, data)) = result {
            results_received += 1;
            
            if let Ok(response) = serde_json::from_slice::<serde_json::Value>(&data) {
                if let Some(verdict) = response.get("final_verdict").and_then(|v| v.as_str()) {
                    *verdicts.entry(verdict.to_string()).or_insert(0) += 1;
                }
            }

            if results_received % 10 == 0 {
                println!("  Received {}/{} results", results_received, num_jobs);
            }
        }
    }

    let total_time = start.elapsed();

    println!("\n📊 Results:");
    println!("  Total time: {:?}", total_time);
    println!("  Jobs/second: {:.2}", num_jobs as f64 / total_time.as_secs_f64());
    println!("\n  Verdicts:");
    for (verdict, count) in verdicts.iter() {
        println!("    {}: {}", verdict, count);
    }

    Ok(())
}

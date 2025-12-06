#!/usr/bin/env python3
"""
Test script for the native execution mode.
Submits a simple Java job to test the system.
"""

import redis
import json
import time
import sys

def main():
    print("🧪 Testing Native Execution Mode\n")
    
    # Connect to Redis
    print("Connecting to Redis...")
    r = redis.Redis(host='localhost', port=6379, decode_responses=False)
    
    try:
        r.ping()
        print("✅ Connected to Redis\n")
    except Exception as e:
        print(f"❌ Failed to connect to Redis: {e}")
        print("Make sure Redis is running: docker-compose up redis")
        sys.exit(1)
    
    # Create a simple test job
    job = {
        "job_id": f"test-{int(time.time())}",
        "source_code": """
import java.util.Scanner;
public class Main {
    public static void main(String[] args) {
        Scanner sc = new Scanner(System.in);
        int a = sc.nextInt();
        int b = sc.nextInt();
        System.out.println(a + b);
    }
}
        """.strip(),
        "test_cases": [
            {"input": "5 3", "expected_output": "8"},
            {"input": "10 20", "expected_output": "30"},
            {"input": "100 200", "expected_output": "300"},
        ],
        "global_time_limit": 5000,
        "class_name": "Main"
    }
    
    print(f"📤 Submitting job: {job['job_id']}")
    print(f"   Source: Add two numbers")
    print(f"   Test cases: {len(job['test_cases'])}\n")
    
    # Submit job
    job_json = json.dumps(job).encode('utf-8')
    r.lpush('execution:requests', job_json)
    print("✅ Job submitted to queue\n")
    
    # Wait for response
    print("⏳ Waiting for response (timeout: 30s)...")
    start_time = time.time()
    
    while time.time() - start_time < 30:
        result = r.brpop('execution:responses', timeout=1)
        if result:
            _, response_json = result
            response = json.loads(response_json)
            
            elapsed = time.time() - start_time
            print(f"\n✅ Got response in {elapsed:.2f}s\n")
            
            print("=" * 60)
            print(f"Job ID: {response['job_id']}")
            print(f"Final Verdict: {response['final_verdict']}")
            print(f"Total Execution Time: {response['total_execution_time']}ms")
            print(f"Worker: {response['worker_info']}")
            print("=" * 60)
            
            print("\nTest Case Results:")
            for tc in response['test_case_results']:
                status = "✅" if tc['verdict'] == "Accepted" else "❌"
                print(f"  {status} Test #{tc['test_case_index']}: {tc['verdict']}")
                print(f"     Output: {tc['actual_output'].strip()}")
                print(f"     Time: {tc['execution_time']}ms")
                if tc['error_message']:
                    print(f"     Error: {tc['error_message']}")
            
            if response['final_verdict'] == 'Accepted':
                print("\n🎉 All tests passed!")
                return 0
            else:
                print(f"\n❌ Tests failed: {response['final_verdict']}")
                return 1
        
        sys.stdout.write('.')
        sys.stdout.flush()
    
    print("\n❌ Timeout waiting for response")
    print("Check if worker is running: docker-compose logs worker")
    return 1

if __name__ == "__main__":
    sys.exit(main())

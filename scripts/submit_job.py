#!/usr/bin/env python3
"""
Simple script to submit a job to the Redis queue and wait for response.
Requires: pip install redis
"""

import redis
import json
import sys
import time

def submit_job(job_file):
    # Connect to Redis
    r = redis.Redis(host='localhost', port=6379, db=0)
    
    # Load job from file
    with open(job_file, 'r') as f:
        job = json.load(f)
    
    job_id = job['job_id']
    print(f"📤 Submitting job: {job_id}")
    
    # Push to request queue
    job_data = json.dumps(job).encode('utf-8')
    r.lpush('execution:requests', job_data)
    
    print(f"⏳ Waiting for response...")
    
    # Wait for response (with timeout)
    start_time = time.time()
    timeout = 30  # seconds
    
    while time.time() - start_time < timeout:
        result = r.brpop('execution:responses', timeout=1)
        
        if result:
            _, response_data = result
            response = json.loads(response_data.decode('utf-8'))
            
            if response['job_id'] == job_id:
                print(f"\n✅ Response received!\n")
                print(json.dumps(response, indent=2))
                
                # Summary
                print(f"\n📊 Summary:")
                print(f"  Final Verdict: {response['final_verdict']}")
                print(f"  Total Time: {response['total_execution_time']}ms")
                print(f"  Test Cases: {len(response['test_case_results'])}")
                
                for i, tc in enumerate(response['test_case_results']):
                    print(f"    Test {i+1}: {tc['verdict']} ({tc['execution_time']}ms)")
                
                return response
            else:
                # Not our job, put it back
                r.lpush('execution:responses', response_data)
    
    print(f"❌ Timeout waiting for response")
    return None

if __name__ == '__main__':
    if len(sys.argv) != 2:
        print("Usage: python submit_job.py <job_file.json>")
        print("\nExample:")
        print("  python submit_job.py examples/job-hello-world.json")
        sys.exit(1)
    
    submit_job(sys.argv[1])

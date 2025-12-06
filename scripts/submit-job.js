#!/usr/bin/env node

/**
 * Node.js client for submitting jobs to Optimus
 * Usage: node submit-job.js <job-file.json>
 */

const Redis = require('ioredis');
const fs = require('fs');

async function submitJob(jobFile) {
    const redis = new Redis({
        host: process.env.REDIS_HOST || 'localhost',
        port: process.env.REDIS_PORT || 6379,
    });

    try {
        // Load job
        const jobData = JSON.parse(fs.readFileSync(jobFile, 'utf8'));
        const jobId = jobData.job_id;

        console.log(`📤 Submitting job: ${jobId}`);

        // Push to queue
        await redis.lpush('execution:requests', JSON.stringify(jobData));

        console.log(`⏳ Waiting for response...`);

        // Wait for response (30 second timeout)
        const startTime = Date.now();
        const timeout = 30000;

        while (Date.now() - startTime < timeout) {
            const result = await redis.brpop('execution:responses', 1);

            if (result) {
                const [, responseData] = result;
                const response = JSON.parse(responseData);

                if (response.job_id === jobId) {
                    console.log(`\n✅ Response received!\n`);
                    console.log(JSON.stringify(response, null, 2));

                    // Summary
                    console.log(`\n📊 Summary:`);
                    console.log(`  Final Verdict: ${response.final_verdict}`);
                    console.log(`  Total Time: ${response.total_execution_time}ms`);
                    console.log(`  Test Cases: ${response.test_case_results.length}`);

                    response.test_case_results.forEach((tc, i) => {
                        console.log(`    Test ${i + 1}: ${tc.verdict} (${tc.execution_time}ms)`);
                    });

                    await redis.quit();
                    return response;
                } else {
                    // Not our job, put it back
                    await redis.lpush('execution:responses', responseData);
                }
            }
        }

        console.log(`❌ Timeout waiting for response`);
        await redis.quit();
        process.exit(1);

    } catch (error) {
        console.error(`❌ Error: ${error.message}`);
        await redis.quit();
        process.exit(1);
    }
}

// Main
if (process.argv.length !== 3) {
    console.log('Usage: node submit-job.js <job-file.json>');
    console.log('\nExample:');
    console.log('  node submit-job.js examples/job-hello-world.json');
    process.exit(1);
}

submitJob(process.argv[2]);

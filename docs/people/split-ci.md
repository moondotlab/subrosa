# Split a CI run across jobs

A shard is one job's share of a plan. Verify the records together to catch missing or failed work.

1. From the Git workspace root, save one plan outside the checkout. Ignore `/target/` in `.gitignore`.

   ```sh
   sr --format json ci --locked --plan --shards 2 > ../plan.jsonl
   ```

2. Read `shards` in the `ci-plan` record. Two is the maximum. If the plan has two shards, run one line per job.
   Give each job the same plan, source, toolchain, policy and Subrosa release.

   ```sh
   sr ci --locked --partition 1/2 --plan-file ../plan.jsonl --record ../job1.jsonl
   sr ci --locked --partition 2/2 --plan-file ../plan.jsonl --record ../job2.jsonl
   ```

   For one shard, run only the first line with `1/1`. An extra job can succeed with `no work`.

3. Collect the original plan and each [job record](https://docs.github.com/en/actions/concepts/workflows-and-actions/workflow-artifacts).
   Omit `../job2.jsonl` for one shard.

   ```sh
   sr ci verify ../plan.jsonl ../job1.jsonl ../job2.jsonl
   ```

Require every job to pass and every assignment to verify. On `SR5041`, check for missing, duplicate or failed records.
Replace affected records and verify again.
On `SR5036`, restore the planned inputs or start a new plan.

## Did the split save minutes?

Compare elapsed time and total runner minutes separately. Include setup and transfers. GitHub [rounds each job up](https://docs.github.com/en/billing/reference/actions-runner-pricing).
For example, one 9m 10s job uses 10 minutes. Three 2m 05s jobs use nine.
Add one minute each for planning and verification jobs under a minute. The split uses 11 minutes.
Check [included usage](https://docs.github.com/en/billing/concepts/product-billing/github-actions) and runner rates before estimating savings.

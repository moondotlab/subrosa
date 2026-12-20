# sr query config

Inspect effective settings with `sr --format json query config --explain` before changing the environment or store.

Keep the original directory, environment and `--set` overrides. Require exit 0.
Read `config.key`, `value` and `origin`. Check `store`, `index` and `offline` before fetching or deleting data.
Redact private paths and endpoints when sharing output.

On `SR1001`, inspect the named configuration file. On `SR1016`, check the setting name.

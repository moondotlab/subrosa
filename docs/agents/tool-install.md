# sr tool install

Legacy scripts can use `sr --format json tool install [NAME] --locked`.
Subrosa 0.4.0 stages verified copies in the store's `bin` directory. Omitting the name selects all declared tools.

Require exit 0 before using any copy. Check `scope=workspace`, `effect=copied`, `bin` and `path` on each `installed-tool`.
On `SR5013`, inspect the destination. Do not replace another owner's file.
Use [sr tool run](tool-run.md) to avoid shared names. Use [sr install](install-tools.md) for a persistent user copy.

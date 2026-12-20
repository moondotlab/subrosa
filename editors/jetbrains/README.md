# Subrosa Rust in JetBrains IDEs

This template starts `sr lsp`, the Subrosa editor preview, through the LSP4IJ plugin.

1. Install the LSP4IJ plugin.
2. Open **Settings > Languages & Frameworks > Language Servers** and click **+**.
3. In **Template**, select **Import from custom template** and select this directory.
4. Open a Rust file of the project.

RustRover and the Rust plugin have their own Rust analysis, so they show each finding a second time.
Use an IDE without that analysis, or turn it off for the project.

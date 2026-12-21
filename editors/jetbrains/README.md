# Subrosa Rust in JetBrains IDEs

This template starts `sr lsp`, the Subrosa editor preview, through the LSP4IJ plugin.

1. Install the LSP4IJ plugin.
2. Open **Settings > Languages & Frameworks > Language Servers** and click **+**.
3. In **Template**, select **Import from custom template** and select this directory.
4. Open a Rust file of the project.

Use the template in an IDE without Rust analysis, such as IntelliJ IDEA without the Rust plugin.
Subrosa does not support RustRover or the Rust plugin. Their own analysis shows each finding and completion a second time.

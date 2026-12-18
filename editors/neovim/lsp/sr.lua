-- The native Rust server of Subrosa. `plugin/subrosa.lua` enables it. With no root, one server serves each Rust buffer,
-- and `sr` finds the project of each file.
return {
  cmd = { 'sr', 'editor', 'lsp' },
  filetypes = { 'rust' },
  -- The plugin sends each save of a project file, so each host gets the same events.
  capabilities = { workspace = { didChangeWatchedFiles = { dynamicRegistration = false } } },
}

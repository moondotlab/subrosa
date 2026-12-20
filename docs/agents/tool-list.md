# sr tool list

Run `sr --format json tool list` from any directory to inspect personal executables.

Require exit 0. An empty installation emits `tool-list` with `scope=user` and `tools=[]`.
Otherwise expect one `installed-tool` with `effect=installed` per active package.

Match `scope=user`, `package`, `requirement`, `version`, `bin`, `path` and `digest` to the intended installation.
Use the reported path when another program owns the same name on `PATH`.
On `SR5013`, preserve modified or foreign files. Check write access and close any running copy on Windows.

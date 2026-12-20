# Concurrent worktrees

Use one checkout for compatible requests against stable files. Isolate competing edits in separate Git worktrees.

1. Record the starting commit and absolute path for each agent. Keep independent outputs and a shared machine store.
2. Run each [request](build-inputs.md) in its assigned directory. Match compiler, target, features and flags where possible.
   Matching actions can share work. Resource limits can still delay a command.
3. Retain each command's own records. Check artifact paths and [test identities](test.md) before comparing results.
   A different working directory can invalidate a saved test pass.
4. A `waiting` record with `code="SR5029"` is progress. Keep reading the original request.
   If `SR0013` reports no free machine memory credits, let other work finish before retrying.
   Report a blocked request separately from a failed test.
5. On `SR5032`, another write changed an input. Discard the result. Stabilize the named file before repeating the command.
6. Compare each diff with the common base. Check the selected change again after integration.

# Work in parallel

Run several commands in one checkout when everyone can use the same files.
Give each writer a separate Git worktree when they need different versions of a file.

## One checkout, three terminals

Start each command in its own terminal at the same workspace root.
Replace `greet`, `welcome` and `handles_name` with your packages and test.

| Terminal | Task | Command |
| --- | --- | --- |
| 1 | Check the library | `sr check --locked -p greet` |
| 2 | Reproduce a failure | `sr test --locked -p greet handles_name` |
| 3 | Build the program | `sr build --locked -p welcome` |

Subrosa can compile a shared dependency once. Another command can wait for that result.
Independent work can run while CPU and memory are available.

| What you see | What to do |
| --- | --- |
| Waiting for CPU or memory | Leave the command running. It continues when capacity returns. |
| `SR0013` about memory credits | Let other work finish before you try again. |
| `SR5032` names a file | Stop editing that file and repeat the command. |

## Three approaches to one fix

1. Commit the starting point. From the same checkout, create three worktrees at that commit.

   ```sh
   git worktree add -b idea-a ../idea-a HEAD
   git worktree add -b idea-b ../idea-b HEAD
   git worktree add -b idea-c ../idea-c HEAD
   ```

2. Give each agent one absolute worktree path and the same failing test.
   Keep the default shared store and each worktree's own outputs.
3. Ask each agent for its diff, command, exit status and named test results.
   Compare the fixes with the same test. Run the full checks on the change you keep.

## What carries over?

Suppose each agent edits `welcome` and leaves `greet` unchanged.
Each build can reuse `greet` and compile its own version of `welcome`.

Separate projects can also share compatible outputs.
A different compiler, target, feature, flag or input can force a new compile.
A test that observes its working directory can run again in another worktree.

[Find out what ran](explain-a-build.md) · [Check on save in Zed](zed.md)

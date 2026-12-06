# The seat jail

An opt-in fence around the shell of each seat. Without it, a seat runs `bash` as the user and can append to the tape, edit files other seats own, and run `tern send` in the user's panel. With it, the shell of a seat runs under `bwrap` (bubblewrap) with a few paths and sockets taken away.

It is a fence against mistakes and against a model that wanders. It is not a sandbox for hostile code (see "What it does not stop").

## Turn it on

Start omp with `SWARM_JAIL=1` in its environment. Any other value, or none, leaves it off. It needs `bwrap` on `PATH` and a kernel that lets a user create namespaces.

The extension runs `bwrap` once per session, when the first seat is spawned. If that fails, it tells you once and runs every seat without the jail.

## What it stops

For each `bash` call made by a seat's worker, and by the helpers that worker starts, the extension replaces `command` with a call to the launcher of that seat. The other fields of the call are left alone.

The launcher is a small file the extension writes in a private directory (`$XDG_RUNTIME_DIR/swarm-broker`, else `$TMPDIR/swarm-broker-UID`, mode 0700), named `<tape key>-<seat>.jail`, mode 0700, written by rename so that a call never sees half a file. It holds a `#!/bin/sh` line and one `exec bwrap … -- bash -c "$1"`, with every path of the jail already in it. The command of the call becomes

```
'<root>/<key>-<seat>.jail' '<the command as the model wrote it>'
```

so the call the user and the model see is one short line, not the 1 KB of `bwrap` arguments (967 bytes against 48 for a seat with one owned path and five Tern sockets). The extension rewrites the file whenever what it should say changes (another seat ended, a new Tern window), and leaves it alone otherwise.

- **A command the model copied from an earlier call is not wrapped twice.** If `command` is already a call to this seat's launcher, the extension takes the inner command out and wraps that, however many times it was nested. The parser reads single quotes, double quotes without expansions, bare words and backslashes; anything else is taken as an ordinary command.
- **The launcher of another seat is refused.** A command that names another seat's launcher path is blocked with the reason. Running it would put the shell in that seat's jail, with that seat's write access.
- **The guards judge the inner command.** The tape guard, the confirm guard and the key guard see the command as the model wrote it, never the launcher call. If a guard blocks the call, it is still blocked.
- **The launchers and the records are removed.** The launcher of a seat goes with its broker, when the seat's job ends. A call of that seat made after that (a late helper) is still jailed, without a broker, and writes the launcher again. All launchers and records go when the extension detaches from a tape (a new swarm, a failed write) and when the session ends. A launcher is of no use outside the jail it describes.

Inside the jail:

- **The tape and the swarm home are read-only.** Nothing in the shell can append to the tape or change a pointer. The swarm home is `SWARM_HOME`, else `$XDG_STATE_HOME/swarm`, else `~/.local/state/swarm`. The tape is also bound read-only if it lies outside the home.
- **Paths another seat owns are read-only.** Every path owned by a seat that has not ended, that exists when the command starts. If an owned path of the seat lies inside one of those, it stays writable.
- **The seat can write the tape through its own broker, and only as itself.** `SWARM_BROKER` names a unix socket. `swarm` sends its line there instead of opening the tape. The broker appends a line only if the request names the open swarm's tape, the line has `t`, `by` and `e`, and `by` is exactly the seat. `swarm post SEAT coordinator hi` is recorded. `swarm post coordinator SEAT hi` and `swarm confirm` are refused with the reason.
- **No other broker is reachable.** The directory of broker sockets (`$XDG_RUNTIME_DIR/swarm-broker`, mode 0700) is replaced by an empty one that holds only this seat's socket.
- **Tern's control sockets are not reachable.** The ones the environment names (`TERN_PANE_SOCKET`, `TERN_DAEMON_SOCKET`, `TERN_WINDOW_SOCKET`), the instance sockets in the runtime directory, and the window sockets in the temporary directory are covered with `/dev/null`. `tern send`, `tern ctl` and `tern run` fail to connect.
- **No keys can be pushed into the terminal.** The shell has no controlling terminal.
- **The shell cannot see or signal processes outside the jail.** It has its own process namespace. When the call ends or omp stops it, everything it started ends too, background jobs included.
- The working directory, the environment and the rest of the filesystem are as they were. `SWARM_BROKER` and `SWARM_SEAT` are set. The launcher files themselves are not visible inside, because the directory of brokers is replaced.

## A subagent that is not a seat

While the jail is on and a swarm with seats is open, a subagent whose seat cannot be found is never left unjailed. It is run as a subagent that owns nothing: its shell is jailed with the tape and the swarm home read-only and every seat's paths read-only, with no broker (so `swarm post` and `swarm done` fail). Its `write`, `edit` and `ast_edit` calls are refused with "This agent owns no paths". It uses its own launcher, `<root>/<key>.stranger`.

A worker is found as a seat in this order:

1. By the id omp gave it, in the table of running seats.
2. By the part of the id before the first `.`, which is the worker of a helper (`lexer-2.helper` is a helper of `lexer-2`). omp appends `-2`, `-3` when a name was already used in the session, so the id is not always the seat name.
3. By a record. At each accepted spawn the extension writes `<root>/<tape key>-<worker key>.worker`, mode 0600, holding the seat name, whether or not the jail is on. The table is in memory and is empty in a worker thread or after the extension reloads; the record is not. The records are read once and cached, and removed with the launchers.

If the record cannot be written, the spawn is blocked and the seat is failed on the tape: a worker the extension cannot find later would be a worker the guards cannot hold.

## Paths

The path guards compare where a path really is, not how it is spelled. A leading `~/` is the home folder, the path is resolved against the working directory of the agent, and then every symlink in it is followed. For a file that does not exist yet, the nearest existing ancestor is resolved and the rest is kept. So `/home/me/proj/src/b/x` is inside `/var/home/me/proj` on a machine where `/home` links to `var/home`, `~/proj/src/b/x` is too, the tape named through `~` or through a link is refused, and a symlink inside a folder a seat owns that points outside it does not widen what the seat may edit. `~/notes.md`, outside the project, is not refused.

The same rule is used for the paths of the `write`, `edit` and `ast_edit` tools. `ast_edit` reads its `path` and `paths` arguments like the others.

## What it does not stop

- **The `eval` tool is not jailed.** Code run there has the user's full access.
- **The in-process `write`, `edit` and `ast_edit` tools are not jailed.** They are covered by the path guards only: a seat is held to the paths it owns, and nobody writes the tape. The guards do not hold a path outside the project, so these tools can rewrite a launcher file; the next shell call of that seat writes it again, but a call that runs at the same moment as the rewrite would use the rewritten file.
- **LSP renames and code actions are not judged.** The `lsp` tool can apply an edit to any file the language server touches, in other seats' paths included.
- **The coordinator's shell is not jailed.** It has to write the tape, and it is the user's own session.
- **Network and everything reachable by name.** TCP ports on localhost (a Tern window started with `--control PORT`), the session bus, the docker and podman sockets, `ssh-agent`. A command that reaches a service that runs outside the jail can do what that service does.
- **A seat can forge a result its own socket accepts.** The broker checks who writes, not what. A seat that talks to the socket by hand can send a `done` that carries a `check` it did not run. `swarm done` runs the check; a hand-made line does not.
- **A Tern window opened in the last five seconds** is not covered yet. The scan for Tern's sockets is kept for five seconds.
- **A second mount of the same directory.** The jail covers the swarm home and the owned paths where they are. If the same directory is also mounted somewhere else, the shell can write through that path.
- **Paths that do not exist yet.** A path another seat owns can only be bound once it exists. Until then the path guards are the only protection.
- **A worker that outlives its tape.** When the extension detaches from a tape (a new swarm, or a failed write), the brokers, the launchers and the records are removed. A worker still running then gets unjailed shell calls, because no swarm is open for it to be held to.
- **A runtime directory mounted `noexec`.** The launcher is run as a file. On a system where `$XDG_RUNTIME_DIR` is `noexec`, every jailed call fails with `Permission denied`; set `XDG_RUNTIME_DIR` to a directory that allows execution.

## What a seat loses inside it

- **omp's built-in shell commands.** `rg`, `fd`, `sed`, `awk`, `jq`, `ls`, `cat` and the others omp runs in-process, and the tools omp mounts as shell commands, do not exist inside `bwrap`. The shell is `bash`, and each name resolves to a program on `PATH`. One that is not installed is `command not found`.
- **Internal URLs.** `skill://`, `local://`, `agent://`, `proc://` and the rest do not resolve in a shell. The `read` and `write` tools still use them.
- **State between calls.** Each call starts a new shell. `cd`, `export`, functions and aliases do not carry over, and a job started with `&` ends with the call. A leading `cd dir && …` still works inside one call.
- **A terminal.** A call with `pty: true` runs without a controlling terminal.
- **Long commands.** The command is passed as one argument to the launcher and on to `bash -c`, and Linux caps one argument at 128 KiB. A longer one is refused with that reason. Write the text to a file with the `write` tool and run the file.
- **Other processes.** `ps`, `kill` and `pkill` see only the jail.

## What it costs

Each call starts `sh` for the launcher, which runs `bwrap`, which builds a mount namespace and a process namespace and starts `bash`. Measured on this machine (32 cores, load average 17 to 27 while it ran), 60 runs each, interleaved, twice: `bash -c true` takes a median of 2.2 ms, the old form (the whole `bwrap` command inline in `sh -c`) 13.1 and 13.3 ms, and the launcher 15.5 and 15.0 ms. The launcher costs about 2 ms more than the inline form, one more `sh` to start, and keeps the call at 48 bytes. The cost depends on the load of the machine: at a load average near 12 the same measurement gave 1.6 ms for `bash` and 9.0 ms for the inline form, at 50 a median of 42 ms against 7 ms. A 50 KB command costs about 4 ms more again.

The extension spends 0.05 ms per call on the launcher: it builds the text and compares it with the file, and writes only when it changed. When the scan for Tern's sockets has to run again (at most every five seconds) it lists the temporary directory and takes about as long as the listing, 27 ms with 19,000 entries in it. The path guards resolve symlinks with a few `realpath` calls per file tool call.

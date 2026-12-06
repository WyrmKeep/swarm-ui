# The seat jail

An opt-in fence around the shell of each seat. Without it, a seat runs `bash` as the user and can append to the tape, edit files other seats own, and run `tern send` in the user's panel. With it, the shell of a seat runs under `bwrap` (bubblewrap) with a few paths and sockets taken away.

It is a fence against mistakes and against a model that wanders. It is not a sandbox for hostile code (see "What it does not stop").

## Turn it on

Start omp with `SWARM_JAIL=1` in its environment. Any other value, or none, leaves it off. It needs `bwrap` on `PATH` and a kernel that lets a user create namespaces.

The extension runs `bwrap` once per session, when the first seat is spawned. If that fails, it tells you once and runs every seat without the jail.

## What it stops

For each `bash` call made by a seat's worker, and by the helpers that worker starts, the extension replaces `command` with the same command run under `bwrap`. The other fields of the call are left alone. If a guard blocks the call, it is still blocked: the guards see the original command.

Inside the jail:

- **The tape and the swarm home are read-only.** Nothing in the shell can append to the tape or change a pointer. The swarm home is `SWARM_HOME`, else `$XDG_STATE_HOME/swarm`, else `~/.local/state/swarm`. The tape is also bound read-only if it lies outside the home.
- **Paths another seat owns are read-only.** Every path owned by a seat that has not ended, that exists when the command starts. If an owned path of the seat lies inside one of those, it stays writable.
- **The seat can write the tape through its own broker, and only as itself.** `SWARM_BROKER` names a unix socket. `swarm` sends its line there instead of opening the tape. The broker appends a line only if the request names the open swarm's tape, the line has `t`, `by` and `e`, and `by` is exactly the seat. `swarm post SEAT coordinator hi` is recorded. `swarm post coordinator SEAT hi` and `swarm confirm` are refused with the reason.
- **No other broker is reachable.** The directory of broker sockets (`$XDG_RUNTIME_DIR/swarm-broker`, mode 0700) is replaced by an empty one that holds only this seat's socket.
- **Tern's control sockets are not reachable.** The ones the environment names (`TERN_PANE_SOCKET`, `TERN_DAEMON_SOCKET`, `TERN_WINDOW_SOCKET`), the instance sockets in the runtime directory, and the window sockets in the temporary directory are covered with `/dev/null`. `tern send`, `tern ctl` and `tern run` fail to connect.
- **No keys can be pushed into the terminal.** The shell has no controlling terminal.
- **The shell cannot see or signal processes outside the jail.** It has its own process namespace. When the call ends or omp stops it, everything it started ends too, background jobs included.
- The working directory, the environment and the rest of the filesystem are as they were. `SWARM_BROKER` and `SWARM_SEAT` are set.

## What it does not stop

- **The `eval` tool is not jailed.** Code run there has the user's full access.
- **The in-process `write` and `edit` tools are not jailed.** They are covered by the path guards only: a seat is held to the paths it owns, and nobody writes the tape.
- **The coordinator's shell is not jailed.** It has to write the tape, and it is the user's own session.
- **Network and everything reachable by name.** TCP ports on localhost (a Tern window started with `--control PORT`), the session bus, the docker and podman sockets, `ssh-agent`. A command that reaches a service that runs outside the jail can do what that service does.
- **A seat can forge a result its own socket accepts.** The broker checks who writes, not what. A seat that talks to the socket by hand can send a `done` that carries a `check` it did not run. `swarm done` runs the check; a hand-made line does not.
- **A Tern window opened in the last five seconds** is not covered yet. The scan for Tern's sockets is kept for five seconds.
- **A second mount of the same directory.** The jail covers the swarm home and the owned paths where they are. If the same directory is also mounted somewhere else, the shell can write through that path.
- **Paths that do not exist yet.** A path another seat owns can only be bound once it exists. Until then the path guards are the only protection.
- **A worker that outlives its tape.** When the extension detaches from a tape (a new swarm, or a failed write), the brokers are closed. A worker still running then gets unjailed shell calls.

## What a seat loses inside it

- **omp's built-in shell commands.** `rg`, `fd`, `sed`, `awk`, `jq`, `ls`, `cat` and the others omp runs in-process, and the tools omp mounts as shell commands, do not exist inside `bwrap`. The shell is `bash`, and each name resolves to a program on `PATH`. One that is not installed is `command not found`.
- **Internal URLs.** `skill://`, `local://`, `agent://`, `proc://` and the rest do not resolve in a shell. The `read` and `write` tools still use them.
- **State between calls.** Each call starts a new shell. `cd`, `export`, functions and aliases do not carry over, and a job started with `&` ends with the call. A leading `cd dir && …` still works inside one call.
- **A terminal.** A call with `pty: true` runs without a controlling terminal.
- **Long commands.** The command is passed as one argument, and Linux caps one argument at 128 KiB. A longer one is refused with that reason. Write the text to a file with the `write` tool and run the file.
- **Other processes.** `ps`, `kill` and `pkill` see only the jail.

## What it costs

Each call starts `bwrap`, which builds a mount namespace and a process namespace, then starts `bash`. Measured on this machine (32 cores, load average about 12), 50 runs each, interleaved: `bash -c true` takes a median of 1.6 ms and the same command through the jail 9.0 ms, about 7.4 ms more per call (p95 10.2 ms). A 50 KB command costs about 4 ms more again. The extension spends 0.05 ms building the command, except when the scan for Tern's sockets has to run again (at most every five seconds): that scan lists the temporary directory and takes about as long as the listing, 27 ms with 19,000 entries in it. At a load average near 50 the same jail call took a median of 42 ms against 7 ms for plain `bash`. The cost depends on the load of the machine, not on the command.

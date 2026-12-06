# Add `list --json`, `list --open` and `rm` to the todo CLI

The repository is a small todo list command line tool for Node 20 or later with no dependencies. Run it as `node bin/todo.js COMMAND [ARGS]`. It already has `add`, `list` and `done`. Items are kept in the JSON file named by the `TODO_FILE` environment variable (default `todo.json` in the current directory). Add the three features below. Change nothing about how the existing commands behave without the new flags.

## `list --open`

Lists only the items that are not done. Same line format as `list`. If no item is left, print `nothing to do`.

## `list --json`

Prints the items as one line of JSON followed by a newline: `JSON.stringify` of the array of item objects (`id`, `text`, `done`, in that key order and in list order), and nothing else. An empty list prints `[]`. It combines with `--open`: then only the open items are in the array. The flags may come in either order.

## `rm ID [ID...]`

Removes the items with the given ids. For each id removed, print `removed ID` on standard output. For each id that does not exist, print `no such item: ID` on standard error. Ids that exist are still removed when another id on the same line does not. The exit code is 1 if any id did not exist, otherwise 0. With no id, print `usage: todo rm ID [ID...]` on standard error and exit 1. The ids are the numbers shown by `list`; an argument that is not a whole number counts as an id that does not exist, printed as given.

Ids are not reused while the list still holds a higher id: `add` gives the next item the highest id in the file plus one, as it does today.

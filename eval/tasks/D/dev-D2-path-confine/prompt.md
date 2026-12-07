# Confine file requests to a directory

A file service must only ever touch files inside its data directory. Given the directory and a list of requested paths, decide for each request which file inside the directory it names, or that it must be refused. The program only computes paths; it does not touch any file.

Input: `{"root": "/srv/data", "requests": ["a/b.txt", "../etc/passwd"]}`

`root` is an absolute path made of non-empty segments separated by `/`, with no `.` or `..` segments and no trailing `/` (the root directory itself is written `/`).

For each request:

1. Refuse it if it is empty, or contains a backslash, or contains a character with code below 32.
2. If it begins with `/` it is absolute and is walked from the filesystem root; otherwise it is walked starting inside `root`.
3. Walk the segments separated by `/`. Empty segments and `.` are skipped. `..` moves to the parent. Any other segment descends.
4. Refuse the request if at any point during the walk the current location is not `root` or inside `root`. For an absolute request this check starts once the walk has consumed as many non-skipped segments as `root` has, or when the walk ends, whichever comes first; a `..` before that point refuses the request. A request that leaves `root` and comes back is refused.

The answer for an accepted request is the final location as an absolute path with single `/` separators and no trailing `/`. The answer for a refused request is `null`.

Example output: `{"resolved": ["/srv/data/a/b.txt", null]}`

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

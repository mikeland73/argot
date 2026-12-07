# Bounded cache with expiry

Simulate a cache that holds at most `capacity` entries and forgets entries that are too old. Time is supplied with every operation; the program never looks at a real clock.

Input:

```json
{"capacity": 2, "ttl": 10, "ops": [{"t": 0, "op": "put", "key": "a", "value": 1}, {"t": 3, "op": "get", "key": "a"}]}
```

`t` never decreases. `capacity >= 1`, `ttl >= 1`.

Rules, applied to each operation in order:

1. First drop every entry whose age is `ttl` or more. Age is `t` minus the time of the entry's most recent `put`.
2. `put`: if the key is present, replace its value and restart its age. Otherwise, if the cache is full, remove the entry that was used least recently, then insert. A `put` counts as a use.
3. `get`: the result is the value, or `null` if the key is absent. A successful `get` counts as a use but does not restart the entry's age.

Output: `results` holds one item per `get`, in order. `final_keys` lists the keys remaining after the last operation (after applying rule 1 at the time of the last operation), from least recently used to most recently used.

```json
{"results": [1], "final_keys": ["a"]}
```

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

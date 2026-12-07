# Deterministic aggregation over shards

Aggregate measurements that arrive split into shards. The shards are independent and must be processed concurrently, using at most `workers` simultaneous units of work; the combined answer must be exactly the same for every value of `workers` and on every run.

Input:

```json
{"workers": 4, "shards": [[{"key": "a", "value": 5}, {"key": "b", "value": -2}], [], [{"key": "a", "value": 1}]]}
```

`workers >= 1`. Values are integers that fit in 53 bits; so do all sums.

Output:

- `totals`: for every key that appears, the sum of its values across all shards (a key whose sum is 0 is still listed);
- `top`: the three keys with the largest totals, largest first, ties broken by key in ascending order of the bytes of its UTF-8 encoding (fewer if there are fewer keys);
- `per_shard_max`: for each shard in input order, its largest value, or `null` for an empty shard;
- `count`: the total number of measurements.

Example output: `{"totals": {"a": 6, "b": -2}, "top": ["a", "b"], "per_shard_max": [5, null, 1], "count": 3}`

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

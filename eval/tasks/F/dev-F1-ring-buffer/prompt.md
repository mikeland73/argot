# Fixed-capacity queue

Implement a first-in first-out queue of integers with a fixed capacity, stored in a fixed block of `capacity` slots that is reused cyclically (no slot is ever allocated after start-up, and elements are never shifted).

Input: `{"capacity": 2, "ops": [["push", 5], ["push", 6], ["push", 7], ["pop"], ["peek"], ["len"]]}`

`capacity >= 1`.

- `push v`: append v if there is room. Result `true`, or `false` if the queue is full (the queue is unchanged).
- `pop`: remove and return the oldest element, or `null` if empty.
- `peek`: return the oldest element without removing it, or `null` if empty.
- `len`: the number of stored elements.

Output: one result per operation.

Example output: `{"results": [true, true, false, 5, 6, 1]}`

The following must hold for every possible sequence of operations, not only the tested ones, and the implementation should make that evident: the number of stored elements never exceeds `capacity`; every slot access is within the block; elements come out in the order they went in.

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

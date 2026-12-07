# Carry a new field through an existing service

The workspace contains a small order-pricing service organised in four layers: request parsing, the data model, pricing, and response rendering, plus an entry point. It already satisfies the protocol below except for discounts. Extend it; keep the layering (each layer keeps its own responsibility) and keep every existing behaviour.

## Change request

Order lines may now carry an optional `discount_pct`, a whole number from 0 to 100, meaning that percentage is taken off the line.

- A line's `line_cents` becomes `qty * unit_cents * (100 - discount_pct)` divided by 100, rounded down. A missing `discount_pct` means 0.
- Every rendered line now includes `discount_pct` (0 when it was absent).
- If any line of an order has a `discount_pct` that is not a whole number from 0 to 100 (for example 101, -1, 2.5, "10", true or null), the whole order is rendered as `{"id": ..., "error": "bad_discount"}` and contributes nothing to `grand_total_cents`. Other orders are unaffected. No input contains a number written with a zero fractional part or an exponent (such as `10.0` or `1e1`), so a `discount_pct` is either written as a whole number or is not one.

Input example:

```json
{"orders": [{"id": "o1", "lines": [{"sku": "A", "qty": 3, "unit_cents": 333, "discount_pct": 10}, {"sku": "B", "qty": 1, "unit_cents": 50}]}]}
```

Output example:

```json
{"orders": [{"id": "o1", "total_cents": 949, "lines": [{"sku": "A", "qty": 3, "line_cents": 899, "discount_pct": 10}, {"sku": "B", "qty": 1, "line_cents": 50, "discount_pct": 0}]}], "grand_total_cents": 949}
```

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

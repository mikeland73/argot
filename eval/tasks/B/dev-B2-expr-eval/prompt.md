# Integer expression evaluator

Evaluate arithmetic expressions over 64-bit signed integers.

Input: `{"exprs": ["1 + 2 * (3 - 4)", "7 / 0"]}`

Grammar: decimal integer literals, binary `+ - * /`, unary minus (may be repeated, as in `--3`), parentheses, and spaces anywhere between tokens. `*` and `/` bind tighter than `+` and `-`; operators of equal precedence associate to the left; unary minus binds tighter than any binary operator. `/` truncates toward zero.

Output: one result per expression, in order:

- `{"ok": N}` on success;
- `{"error": "syntax"}` if the text is not a complete expression in this grammar (including an empty string);
- `{"error": "div_by_zero"}` for division by zero;
- `{"error": "overflow"}` if a literal or any intermediate result lies outside the range -9223372036854775808 to 9223372036854775807. The literal 9223372036854775808 is out of range even directly after a unary minus.

A syntax error anywhere takes precedence over the other errors. Otherwise evaluation proceeds in the usual order (left operand before right operand) and the first error encountered is reported.

Example output: `{"results": [{"ok": -1}, {"error": "div_by_zero"}]}`

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

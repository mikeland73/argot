# Parser for an untrusted record stream

Decode a byte stream that arrives from an untrusted peer. It must never crash, hang or read outside the data, whatever the bytes are.

Input: `{"hex": "0100080000000100000002"}`. The stream is given as hexadecimal text (two digits per byte, either case).

The stream is a sequence of records. Each record is: one byte `type`, two bytes `length` (big-endian, 0 to 65535), then `length` bytes of payload.

- type 1, numbers: the payload is a sequence of 4-byte big-endian unsigned integers. Result `{"type": 1, "count": C, "sum": S}` with the exact sum.
- type 2, text: every payload byte must be printable ASCII (0x20 to 0x7e). Result `{"type": 2, "text": "..."}`.
- type 3, checksum: the payload must be exactly 1 byte, equal to the sum modulo 256 of all payload bytes of all earlier records in the stream. Result `{"type": 3, "ok": true}` or `{"type": 3, "ok": false}`; a mismatch is not an error.

Decoding stops at the first error. Output `records` (those decoded before the error) and `error`, which is `null` or `{"offset": O, "reason": R}` where O is the byte offset of the start of the offending record and R is one of:

- `bad_hex`: the text has odd length or a non-hexadecimal character (offset 0, no records);
- `truncated`: the stream ends inside a record header or payload;
- `unknown_type`: type is not 1, 2 or 3;
- `bad_length`: type 1 with a length that is not a multiple of 4, or type 3 with a length other than 1;
- `bad_text`: type 2 with a byte outside the printable range.

For one record, check in this order: truncated header, unknown type, bad length, truncated payload, bad text.

Example output: `{"records": [{"type": 1, "count": 2, "sum": 3}], "error": null}`

## Protocol

The program reads exactly one JSON document from standard input and writes exactly one JSON document to standard output, then exits with status 0. Nothing else may be written to standard output. Key order and whitespace in the output do not matter.

# Contract: the vector helper

Module `kafkade_testkit::vectors`. [Research R9](../research.md#r9-the-vector-helper) explains the choices.

## Reading a file

`VectorFile::load(path, format, version)` or `VectorFile::parse(text, format, version)`, for files a test includes at
build time. It refuses:

- text that isn't JSON, or a top level without `format`, `format_version` and `cases`;
- a `format` other than the one given, or a `format_version` other than `version`;
- no cases, or a repeated `id`;
- a case without `id`, `op`, `input` or `expect`, or with any field besides those and `random` and `covers`.

Each refusal names the case by id where there is one. The vector file is never changed.

## Routing the cases

Each test binary gives a **route** for every case, by the case's own content, not only its operation:

```rust
file.run(|case| if case.has_random() || case.op() == "derive" { Route::Elsewhere("needs fixed random bytes or a crate-private function: src/vector_tests.rs") } else { Route::Run },
         |case| { /* read case.input("key"), compare with case.expect("out") */ });
```

- `Route::Run` sends the case to the closure; `Route::Elsewhere(reason)` skips it, and the reason must not be empty.
  Every case gets one or the other, so nothing is left out unnoticed.
- `run` returns the ids it ran and the ids it routed elsewhere. A test proves its half of the file: for
  `kafkade-crypt`, the unit test runs exactly the cases with `random` or the operation `derive`, which calls a
  crate-private function, and the integration test the rest; each asserts its own count, 23 and 124. Together they are
  all 147.
- A test may also check cases it routes elsewhere in other ways, such as `kafkade-crypt`'s public round trip of
  `create_vault`; that is ordinary test code and doesn't change the routing.

## Running a case

- `case.input(field)`, `case.expect(field)` and `case.random()` return the field's JSON and record that it was read.
  `case.hex(...)` and `case.str(...)` decode common shapes.
- A case fails when the closure panics or returns an error, or leaves an `expect` field unread. An `input` field may be
  left unread only when the case expects a refusal (`expect` has `error`), since a refusal can stop before reading
  everything. The failure names the case's id and, for an unread field, its name.
- All cases run; the failures are reported together.

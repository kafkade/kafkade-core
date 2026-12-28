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

## Running the cases

```rust
file.run(Ops { run: &["derive", "app_id"], elsewhere: &[("create_vault", "needs fixed random bytes: src/vector_tests.rs")] },
         |case| { /* read case.input("key"), compare with case.expect("out") */ });
```

- Each case whose `op` is in `run` reaches the closure. A case whose `op` is in neither list fails; `elsewhere` needs a
  reason.
- `case.input(field)`, `case.expect(field)` and `case.random()` return the field's JSON and record that it was read.
  `case.hex(...)` and `case.str(...)` decode common shapes.
- A case fails when the closure panics or returns an error, or leaves any `input` or `expect` field unread. The failure
  names the case's id and, for an unread field, its name.
- All cases run; the failures are reported together.

# block_library

Blocks shared by several applications: a library, `my_blocks`, and an
application, `my_app`, that uses one of its blocks.

It shows:

- **a library of blocks**: a plain `lib` crate closed by
  `micrortu_sdk::export_blocks!`, without `app!`;
- **a feature per block**: the application enables only `limit`, so the
  library's `toggle` stays out of its blob. `export_blocks!` fails without a
  block, so it is behind the features too;
- **the application**: `import_blocks!` registers the library's block, and
  `app!` checks the block list;
- **`use my_blocks as _;`**: makes sure the library is linked. The blocks'
  functions are exported from it; if the blob ever lacks `factory_limit`, the
  library wasn't linked.

```sh
cargo build --release -p my_app
cargo test-host -p my_blocks --all-features
micrortu_tool config --project-file block_library/my_app/project.json5 \
    --blob target/wasm32-unknown-unknown/release/my_app.wasm --output my_app.bin.deflate
```

Build each application with `-p`: cargo unifies the features of the crates
it builds together, so `cargo build --workspace` would put into every blob the
blocks any of the applications enables.

Guide: [libraries](https://docs.rs/micrortu_sdk/latest/micrortu_sdk/guide/libraries/index.html).

# micrortu_sdk: handover

State on 2026-12-02, after the release of 0.5.32.

micrortu_sdk is the Rust SDK for user blocks on MicroRTU devices. Blocks
compile to one wasm blob. `micrortu_tool` packages the blob with the project
file, and the firmware runs it under wasmi beside its native blocks. The
firmware itself uses the same crates, through the `micrortu_sdk_internal`
feature: `fw-micrortu/rust` for the native blocks and `micrortu_tool` for the
loader.

For users, the documentation is the README and the guide, `micrortu_sdk::guide`
on docs.rs. This file is for whoever maintains the SDK.

## The repository

| Path | What |
|---|---|
| `src/` | the `micrortu_sdk` crate (see below) |
| `ie_base/` | `micrortu_ie_base`: the IEC 60870-5-104 information elements (TI1…TI203), their conversions and quality helpers |
| `wasm_global_shared_data/` | `micrortu_wasm_global_shared_data`: the ABI (`Shared`, `FactoryInput`, `BindingDefinition`, `BlockPorts`) |
| `micrortu_build_utils/` | `micrortu_build_utils`: the metadata types the macros emit and the tools read |
| `ie_representation_derive/` | `micrortu_ie_representation_derive`: the proc macros (`ports!`, `params!`, `register_block!`, `app!`, `finalize!`, `export_blocks!`, `import_blocks!`, `Config`) |
| `doc/guide/` | the guide's 12 chapters, included by `src/guide.rs`; every Rust block in them is a doctest |
| `examples/` | its own workspace: 8 applications on the local SDK, each with `project.json5`, README and host tests |
| `template/` | the cargo-generate template that `micrortu_tool new` uses |
| `tests/testing.rs` | integration tests of `testing::BlockTest` |
| `publish_next` | the release script |

`src/`:
- `lib.rs` holds the crate docs (the README) and the re-exports.
- `heap.rs` holds `alloc` / `try_alloc`.
- `testing.rs` holds `BlockTest`, which runs a block on the host and latches its ports like the firmware.
- `control.rs` holds timers, edges, hysteresis and the rate limiter.
- `log.rs` holds the log macros: device imports, or stderr on the host, or the `log` crate with the internal feature.
- `bump_allocator.rs`, `trap_err.rs`, and the hidden `getters_setters.rs` (old API).

**Versions:**
- **Crates:** all five share the workspace version, 0.5.32.
- **Rust:** edition 2024, `rust-version = "1.88"`. 1.88 is because the macros key block registrations by `Span::file/line/column`; it is checked with `cargo +1.88`.
- **Tested with:** firmware 0.20.1 and micrortu_tool 0.5.1.

## Build and test

`.cargo/config.toml` makes wasm32 the default target. Host tests use the
`test-host` alias.

| What | How |
|---|---|
| All tests | `cargo test-host --workspace`: unit and integration tests, and the doctests, including the guide chapters and the `compile_fail` cases in `src/lib.rs` |
| Docs | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace`, plus the same with `--target x86_64-unknown-linux-gnu` |
| Firmware build | `cargo check -p micrortu_sdk --target thumbv7em-none-eabihf`, with and without `--features micrortu_sdk_internal` |
| Examples | in `examples/`: `cargo build --release`, `cargo test-host`, `cargo clippy` |
| MSRV | `cargo +1.88 check --workspace --target x86_64-unknown-linux-gnu` |

**Pitfalls:**
- **Formatting:** never run `cargo fmt --all` here. Several older files are not rustfmt-clean (e.g. `ie_base/src/conversion_impls.rs`, `ie_base/src/rkyv_macros.rs`). Format only the files you change.
- **Clippy:** the workspace lints are pedantic, and about 30 kinds of warnings predate 0.5.32, mostly in `ie_base`. Compare the list before and after a change rather than expecting it empty.
- **Disk:** builds of the firmware or of micrortu_tool fill the /tmp tmpfs, so give them a `CARGO_TARGET_DIR` on disk.
- **Scratch copies:** a copy of another project inside this repo (e.g. under `target/`) inherits this workspace and its `.cargo/config.toml`. Give the copy a `[workspace]` table, and pass `--target` for host tools.

## Rules the code relies on

- **Stay on 0.5.x.** A blob records the SDK version: `CARGO_PKG_VERSION` of the macros crate, in `finalize.rs`. The firmware loader accepts only the same 0.x minor: `is_semver_compatible` in `fw-micrortu/rust/urtu_app_loader/loader.rs`, with a minimum of 0.5.8 in `min_sdk.rs`. `micrortu_tool config` embeds that loader. A 0.6.0 blob would be refused by every released firmware; `min_sdk.rs` reserves 0.6 for a future page-size firmware. Changes that look breaking go out as patch releases, as 0.5.30 did.
- **Generated code takes the macro crate's edition.** The macros must emit `#[unsafe(no_mangle)]` and `#[unsafe(link_section = ...)]`. The old forms would break every application now that the macros crate is on 2024. Those forms compile on any edition since Rust 1.82.
- **Block names are at most 24 characters.** The firmware looks up `factory_<name>` in a 32-byte name.
- **The firmware's own uses.**
  - It calls `register_block!` with `_not_wasm` placeholder names, so the macros skip their host type-check under `micrortu_sdk_internal`.
  - Re-exports used by macro expansions must stay. These are `IN`/`OUT`/`IN_OUT`, `zerocopy`, `ufmt` and `BlockPorts` at the crate root.
- **The README links to docs.rs**, for GitHub and crates.io. `src/lib.rs` defines the same link labels first, pointing at the local guide; the first definition of a label wins, so `cargo doc` links locally. When a guide chapter is added, add both definitions.
- **Docs in other crates link into micrortu_sdk's docs relatively.** The macro docs link to `../micrortu_sdk/guide/...`, and `FactoryInput::config` to `../micrortu_sdk/trait.Config.html`. These work in the micrortu_sdk docs where the items are re-exported, but 404 on the other crates' own docs.rs pages.

## Releasing

`./publish_next patch`:
1. bumps every `version = "X"` line in `Cargo.toml`: the workspace version and the 4 internal pins;
2. commits `Bump version to X`, tags `X`, and runs `git push origin main --tags`;
3. publishes `ie_base`, `wasm_global_shared_data`, `micrortu_build_utils`, `ie_representation_derive`, then the root crate. That is dependency order; keep the `members` list in it.

If it stops partway, don't rerun it, as it would bump again. Run `cargo publish`
for the remaining crates, in order, from their directories.

**Before running it:**
- **Tree clean:** `cargo publish` refuses untracked files it would package. A local `claude/` folder holds the plans; it is listed in `.git/info/exclude` (local only, not committed).
- **Template version:** `template/Cargo.toml` must already ask for the version being released. micrortu_tool fetches the template from the tag (see below).
- **Dry run:** bump the versions in a scratch worktree with the script's sed, then run `cargo package --workspace --allow-dirty`. It builds all five packages from their packaged sources against a local overlay.
- **README:** update the Compatibility line.

**After it:**
- **docs.rs:** check the build at `https://docs.rs/crate/micrortu_sdk/X/status.json` and look at the guide.
- **fw-micrortu**, commit `chore(deps): micrortu SDK X` (see 8183207f and 4429c477):
  - in `micrortu_tool/Cargo.toml` and `rust/Cargo.toml`, bump the three pins;
  - in the locks of `micrortu_tool/`, `rust/` and `tools/iec-104-console/`, change only the five SDK entries. In `rust/`, `cargo update -p` also re-resolves `half` (through `fixed`), so copy the five entries from the micrortu_tool lock instead;
  - leave the developer's uncommitted changes there alone (e.g. the `std_micrortu` comment-out in `rust/Cargo.toml`).
- **micrortu_tool new:** its `build.rs` embeds the template from the git tag of the SDK version in micrortu_tool's `Cargo.lock`, or from `MICRORTU_SDK_PATH/template`. Projects get a new template only from a micrortu_tool built after the fw bump. Check that `cargo test --test scaffold` passes, and that a project made by `micrortu_tool new` builds against crates.io.

## Where things stand

**Done in 0.5.32:**
- **Released:** all five crates are on crates.io and docs.rs, and tag `0.5.32` is pushed.
- **fw-micrortu:** master has the bump (`4429c477`), pushed. A micrortu_tool release that carries it is not out yet. Until then, the released micrortu_tool 0.5.1 creates 0.5.31 projects, and the README quick start's `cargo test-host` fails in them. `cargo generate --git ... template` works already.
- **Ported to 0.5.32, no change to blobs' block interface:**
  - legel: `987691a`, 32 host tests;
  - urtu-packages: `344b462`, 9 host tests.

**Open:**
1. **`alloc` repeats its heap setup in every block type.**
   - **The problem:** `imp::try_alloc<T>` in `src/heap.rs` is generic, so its one-time setup and out-of-memory log are inlined into each `factory_*`, about 120 B per block type. urtu-packages' blob grew by 254 B of code with 4 blocks. legel, with 3 blocks, still shrank.
   - **The fix:** move the setup and the bump into a non-generic `#[inline(never)]` function taking size and align, and keep only the move of `T` generic. Release it as 0.5.33.
2. **The template's library variant** was checked against the local SDK but not against crates.io: `micrortu_tool new` cannot create it.
3. **`HANDOVER.md` will be packaged** by the next `cargo publish`. Add it to `[package] exclude` if that is unwanted.
4. **A stray tag:** the remote has a tag `0.5.3` that the local clone does not. It's harmless, since `publish_next` pushes only local tags.

**Found in downstream projects, not fixed there (the ports kept their behaviour):**
- **urtu-packages:**
  - `pump_kickoff_ctrl` never increments `step_counter`, so it writes its countdowns every step;
  - the `*_memory` points are not `persist`;
  - in `twv_ctrl`, `dt_low` takes the undelayed value but `dt_high` the delayed one;
  - the `t_dt_eval` doc says seconds, but the code treats it as minutes.

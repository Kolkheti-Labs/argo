# M1 compute: cycles and transaction sizes

Measured on LEZ v0.2.4, for `create_market` and the six operations, on hetzner2 (8 vCPU), 2026-12-09. These are
measurements of the v0.2.4 build, not a prediction for LEZ 0.4. The guest embeds source paths in its panic
messages (`docs/m0/riscv32-build.md`), so image ids and exact counts move slightly with the checkout directory.

## How

`m1_core::compute_table` replays every transaction of the six-operation flow (`six_operations_end_to_end`) the way
the v0.2.4 state machine runs it (`lee/state_machine/src/validated_state_diff/mod.rs:76-127, 278-279`): first the
Argo guest with the signers authorised, then the chained calls depth-first, each with its own pre-states and its
caller's program id. Each program runs through RISC0's executor, as in `Program::execute`.

- Cycles are user cycles: `SessionInfo::cycles()` in risc0-zkvm 3.0.5, with no paging or po2 padding. v0.2.4's
  32M per-execution limit counts the same figure, and LEZ 0.4 charges it as execution gas.
- Transaction size is the Borsh encoding of the signed `PublicTransaction`.
- The test asserts only v0.2.4's per-execution limit (32M cycles), because exact counts vary with the build path.

```
RISC0_DEV_MODE=1 cargo test --locked --release -p argo_integration_tests --test m1_core compute_table -- --nocapture
```

## Results

Guest built with `overflow-checks` (D18), `source_id` in the oracle descriptor (D2), the caller check (D19) and the
zero-asset borrow check (D20). On 2026-12-08, against the 2026-12-01 measurement without `source_id`, the
descriptor's extra 32 bytes, stored in Market, added 1.7% to 2.5% to Argo's own execution in the six operations and
3.2% in `create_market`, and 48 bytes to the `create_market` transaction. Against the 2026-12-08 table, before D19
and D20, every count below moved down by less than 0.35%, the unchanged token program's legs included, so the two
checks cost less than the variation between builds. Transaction sizes are unchanged.

| Operation | Argo | Token legs | Transaction total | Largest execution, % of 32M | Transaction bytes |
|---|---:|---|---:|---:|---:|
| `create_market` | 995,622 | 106,464 + 106,279 + 132,867 | 1,341,232 | 2.96% | 896 |
| `supply` | 568,846 | 132,867 | 701,713 | 1.69% | 404 |
| `supply_collateral` | 512,744 | 132,896 | 645,640 | 1.52% | 356 |
| `borrow` | 739,948 | 133,002 | 872,950 | 2.20% | 468 |
| `repay` | 565,919 | 133,002 | 698,921 | 1.68% | 404 |
| `withdraw_collateral` | 737,676 | 132,877 | 870,553 | 2.19% | 452 |
| `withdraw` | 638,972 | 133,092 | 772,064 | 1.90% | 436 |

- The token legs run the lez-programs v2.0.1 token. `create_market` makes two `InitializeAccount` calls and one
  `Transfer`; each operation makes one `Transfer`.
- `supply` and `supply_collateral` are measured with the payer as `on_behalf`. Supplying for another account adds
  that account to the transaction (D17).

## Cost of `overflow-checks`

Argo's own execution, on the same checkout, measured 2026-12-01, before `source_id` was added (D2), so compare the two
columns with each other rather than with the table above. "Without" is the same code built before the profile change
(comment edits aside). To reproduce it, set `overflow-checks = false` in
`programs/argo_lending/methods/guest/Cargo.toml` and run the command above.

| Operation | Without | With | Change |
|---|---:|---:|---:|
| `create_market` | 915,521 | 968,149 | +5.7% |
| `supply` | 552,542 | 557,880 | +1.0% |
| `supply_collateral` | 504,478 | 501,747 | −0.5% |
| `borrow` | 724,140 | 728,755 | +0.6% |
| `repay` | 550,310 | 554,824 | +0.8% |
| `withdraw_collateral` | 722,279 | 726,836 | +0.6% |
| `withdraw` | 619,992 | 628,041 | +1.3% |

## No proofs for public transactions on v0.2.4, so `RISC0_DEV_MODE` changes nothing for M1

- LEZ v0.2.4 executes public transactions without proving them. `Program::execute` runs only RISC0's executor
  (`lee/state_machine/src/program/mod.rs:73-77`, "Execute the program (without proving)"), and each execution is
  capped at 32M cycles (`MAX_NUM_CYCLES_PUBLIC_EXECUTION`).
- Only privacy-preserving transactions are proven, client-side (`lee/state_machine/src/privacy_preserving_transaction/circuit`).
- So `RISC0_DEV_MODE` changes neither these numbers nor anything M1 does. The sequencer run passes at
  `RISC0_DEV_MODE=0` in the same time as at 1: 82 to 85 s at either setting across runs on hetzner2 with a warm build,
  and 82 s each at `0cb754b`, before this review pass. Timings vary by machine; reproduce with
  `RISC0_DEV_MODE=0 ./harness/localnet.sh e2e`.
- Proving starts to matter in M5, with the private flow.

## On LEZ 0.4

- LEZ 0.4 meters each transaction twice (v0.4.1 `lez/programs/fee/core/src/market.rs`): execution gas, counted in
  the same user cycles and capped at `MAX_GAS_EXEC` = 10M, and storage gas, the transaction's size in bytes, capped
  at `MAX_GAS_STOR` = 1M.
- The sequencer refuses a declared limit above the cap before executing anything
  (`lez/programs/fee/core/src/validity.rs:56-60`, `FeeError::GasLimitAboveCap`); the wallet clamps its own limit to
  the cap (`integration_tests/tests/config.rs:40-68`).
- A block's execution budget is the same 10M, counted in charged gas: the builder admits a transaction while the gas
  already charged in the block plus its declared limit fits, then counts only what it was charged
  (`lez/sequencer/core/src/lib.rs`). A transaction that declares the full 10M must be the first in its block, and
  takes the whole block only if it fails and is charged its full limit.
- The 0.4 port rewrites the program shell, so the table above shows scale only. Today's heaviest transaction,
  `create_market`, is 1.31M cycles (13% of 10M) and 848 bytes.

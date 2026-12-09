# M1: core market primitives

Acceptance is tracked on [logos-co/rfp issue 171](https://github.com/logos-co/rfp/issues/171). When M1 is
submitted there, the submission names the exact commit to review.

M1 is Argo's lending program on LEZ v0.2.4: one program that holds every market, permissionless market
creation, and the six core operations (`supply`, `withdraw`, `supply_collateral`, `withdraw_collateral`,
`borrow`, `repay`). Tokens move by chained calls to the lez-programs v2.0.1 token program, a health check caps
borrowing and collateral withdrawals, and supply and debt are tracked in virtual shares. Nothing is deployed. It
runs in tests and on a local standalone sequencer.

## The eight deliverables

Deliverable wording is from issue 171.

| # | Deliverable | Where |
|---|---|---|
| 1 | Immutable singleton | One program, `argo_lending`, holds every market. It has no upgrade, pause or market-edit instruction: once `create_market` has run, nothing writes that market's parameters. Apart from `initialize`, the only admin actions enable an LLTV or an IRM in Config, and they take the admin's authority only from its own transaction or from the program that owns its account ([D19](decisions.md)). Tests: `m1_core::two_markets_are_isolated`, `admin_operations_are_admin_only`, `relayed_enable_lltv_is_refused`. |
| 2 | Permissionless market creation (5-param id) | `create_market` in `programs/argo_lending/src/market.rs`, open to any signer. The market id is SHA-256 over the five parameters (loan token, collateral token, oracle, IRM, LLTV). The oracle parameter is a digest of the oracle program (the program that writes the price), the price account, the price's source and the maximum price age; Argo itself and the token program are refused as the oracle program ([D2](decisions.md)). Tests: `market_id_changes_with_every_param`, `oracle_digest_binds_source_id_and_version`, `m1_core::create_market_guards`, `create_market_refuses_a_feed_from_another_source`, `create_market_refuses_argo_or_the_token_program_as_oracle`. |
| 3 | Market / Position / vault PDAs | Config, Market, Position, LoanVault and CollateralVault are PDAs of Argo (seeds in `programs/argo_lending/core/src/lib.rs`). The two vaults are holdings of the pinned token program under Argo's seeds, so only Argo can debit them. Tests: `m1_core::vault_cannot_be_debited_directly`, `own_holding_as_vault_is_rejected`. |
| 4 | Virtual-share accounting + inflation test | Morpho's virtual shares (`argo_core/src/shares.rs`) plus a dead deposit at market creation ([D11](decisions.md)). On the borrow side a borrow that pays zero assets is refused, and the inflation that remains on an empty borrow side is recorded ([D20](decisions.md)). Inflation tests: `m1_core::donation_does_not_inflate_shares`, `near_empty_market_attacker_cannot_dilute_victim`, `supply_withdraw_rounding_loop_never_profits`, `borrow_paying_zero_assets_is_refused`; at the math level `shares::tests::empty_market_first_deposit_is_not_100_percent`, `borrow_share_inflation_left_after_refusing_zero_asset_borrows` and two proptests. |
| 5 | `supply` / `withdraw` / `borrow` / `repay` / `supplyCollateral` / `withdrawCollateral` via chained calls | Handlers in `programs/argo_lending/src/ops.rs`. Every token transfer is a chained call to the token program, built in `programs/argo_lending/src/token.rs`. If a token leg fails, the whole transaction fails and Argo's accounting does not change. `withdraw`, `borrow` and `withdraw_collateral` take the owner's authority only from its own transaction or from the program that owns its account, so a program a user signs for cannot act on the user's position ([D19](decisions.md)). Tests: `m1_core::six_operations_end_to_end`, `failed_token_leg_reverts_accounting`, `relayed_withdraw_is_refused`, `relayed_borrow_is_refused`, `relayed_withdraw_collateral_is_refused`, `a_program_acts_for_a_pda_it_owns`, `a_program_cannot_act_for_its_token_holding`, and the sequencer run below. |
| 6 | Health check | `argo_core/src/health.rs`. `borrow`, and `withdraw_collateral` while the position has debt, check the position against the market's LLTV, rounding against the borrower. Tests: `m1_core::borrow_past_lltv_is_rejected`, `withdraw_collateral_that_breaks_health_is_rejected`, `health::tests::*`. On the sequencer, an over-LLTV borrow and an unhealthy collateral withdrawal are both rejected. |
| 7 | Accrual scaffolding | Every core operation except `supply_collateral` (as in Morpho) first moves the market's `last_update_ms` forward to the LEZ clock (`CLOCK_01`), never back. The rate is 0 until the interest rate model lands in M2. Tests: `m1_core::accrual_moves_last_update_forward_only`, `clock_must_be_clock_01_and_started`. |
| 8 | ≥1 test per requirement covered by this milestone | [`traceability.md`](traceability.md): one row per RFP-008 requirement M1 covers, with the tests for each. |

## What was run

CI runs all of this on every push to `m1` (`.github/workflows/argo-ci.yml`):

- Lint: `cargo fmt --check`, and clippy with `-D warnings`.
- Dependencies: `cargo deny check` (security advisories, licences, banned crates and allowed sources) on the root
  workspace and on both guest workspaces, configured in [`deny.toml`](../../deny.toml). The advisory database is
  fetched when the job runs, so a later advisory can fail a rerun of the same commit.
- Host unit tests for `argo_core`, `irm_core`, `argo_lending_core` and `argo_lending_program`.
- The Argo guest built for riscv32 from the committed lockfiles, with the test-only relay program the in-process
  tests deploy, and the IDL in `idl/` regenerated and compared.
- 53 in-process tests (`programs/argo_lending/integration_tests/tests/m1_core.rs`) that run the Argo guest and
  the pinned v2.0.1 token in LEZ v0.2.4's state machine. One of them, `compute_table`, measures the cycles and
  transaction size of `create_market` and each operation ([`compute.md`](compute.md)).
- The sequencer run, `./harness/localnet.sh e2e`. It boots a standalone LEZ v0.2.4 sequencer, deploys the token,
  `twap_oracle` and Argo, creates two tokens and a price feed, and runs all six operations, checking token balances
  and Market and Position accounting. An over-LLTV borrow and an unhealthy collateral withdrawal must not
  land, and the market must be unchanged after each rejection. It ends by printing `ARGO M1 E2E GREEN`.
- The five M0 spikes, which still pass.

The sequencer run (`./harness/localnet.sh e2e`) also passes with `RISC0_DEV_MODE=0`, in the same time. LEZ v0.2.4 executes public transactions
without proving them, so the mode does not change what M1 does ([`compute.md`](compute.md)).

The commands to run any of these locally are in the [repo README](../../README.md#running).

## Where M1 differs from the M0 spec

Each point, with its reason and source, is in [`decisions.md`](decisions.md). In short:

- Token: the lez-programs v2.0.1 token, which testnet-legacy uses, instead of the v0.2.4 builtin (D1).
- Oracle: a market commits to one exact price account, the program and source that write it, and a maximum price
  age; the program cannot be Argo itself or the token program. Prices use the Q64.64 encoding Logos specified, and
  the core rejects stale, zero, wrong-pair, wrong-source and future-dated prices (D2 to D7).
- Time is in milliseconds, read from `CLOCK_01` (D8).
- The IRM and fee fields are in the layout now, so M2 does not change it (D9, D10).
- `create_market` makes a dead deposit (D11) and rejects a market whose two tokens are the same (D12).
- Every handler refuses inputs the runtime cannot check, so callers and the admin must be program-owned
  accounts (D15).
- Morpho's callbacks are not implemented (D16).
- `supply` and `supply_collateral` refuse a plain key as `on_behalf`: on 0.2.4 it could never act on its
  position (D17).
- The guest is built with `overflow-checks` (D18).
- `withdraw`, `borrow`, `withdraw_collateral` and the admin handlers refuse a signer's authority passed on by a
  program that does not own the signer's account (D19).
- `borrow` refuses a borrow that pays zero assets; the rest of the borrow-share inflation issue is recorded (D20).

## Known limits

- The build pins a public test admin key (`ADMIN_GENESIS`, D14). It must not be deployed to a shared network as
  built.
- Built and tested on LEZ v0.2.4 only, following Logos's direction that delivery teams stay on 0.2.4 until 0.4
  ([logos-co/ecosystem issue 251](https://github.com/logos-co/ecosystem/issues/251)).
- LEZ v0.2.4 pins risc0-zkvm 3.0.5. risc0 yanked it on 2026-11-19 after advisory
  [GHSA-g6qg-9j8p-7j87](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87) (fixed in 3.1.0,
  which LEZ v0.4.1 uses). Builds work from the committed lockfiles (`--locked`); resolving without them fails
  because `=3.0.5` is yanked. Argo moves to 3.1.0 with the 0.4 port. M1's public transactions are executed
  without proofs on v0.2.4 ([`compute.md`](compute.md)).
- Interest is 0 until M2. Liquidation and flash loans are M3. Real oracle feeds and per-feed maximum ages are M4.
- Until M3 adds managers (F17), only a position's owner can withdraw, borrow or withdraw collateral, by its own
  transaction or through the program that owns it, and that owner must be a program-owned account (D15, D17, D19).
  A position owned by a token holding at a program's PDA is therefore locked; a program holds positions through an
  account it owns (D19).
- On a borrow side with almost no debt, borrow-and-repay round trips can still inflate borrow shares until borrowing
  in that market overflows. No funds are at risk, anyone can undo it by repaying the inflating position (about one
  unit), and Morpho Blue documents the same limit (D20).
- One account holds one token and a transaction cannot list an account twice, so on 0.2.4 a lender uses two
  holdings and a borrower three ([`decisions.md`](decisions.md#still-open)). We expect fewer on 0.4, depending on the
  0.4 token program.
- RFP-008 F11 asks for LLTV removal; M1 can only enable an LLTV. Admin scope is M2.

## Notes for M4

None of these blocks M1.

1. [`decisions.md`](decisions.md#d5-and-f11-why-the-core-checks-staleness-and-how-to-choose-max_age_ms) gives our
   rule for choosing the maximum price age, `max_age_ms`, against the F11 stranded-collateral risk. We set per-feed
   defaults in M4, once we know how often each testnet price feed updates.
2. A TWAP feed gets a fresh timestamp on every publish, so the maximum-age check cannot see that the source behind
   the TWAP has stopped. It could if the price account carried the source's observation time.
3. Very cheap collateral: Q64.64 rounds a tiny price coarsely. We propose a price floor at market creation; the
   value is open ([`decisions.md`](decisions.md#for-m4), item 3).

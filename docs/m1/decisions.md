# M1 decisions

Where M1 differs from the M0 spec (`docs/spec/state-layout.md` at tag `m0-r1`, reviewed in M0), and why. Anything
not listed here follows the spec; the spec items M1 did not implement are under "Not implemented from the M0 spec".
Where a source says Logos, it is the RFP-008 Discord thread unless a link is given.

Pins: LEZ `v0.2.4` (47eba256), SPEL rev `1ef0500f` (upgrade to v0.7.0 deferred to M2, where the RFP-001 admin
library needs it).

## For M4

None of these blocks M1.

1. Per-feed `max_age_ms` defaults. The rule for choosing the value is
   [below](#d5-and-f11-why-the-core-checks-staleness-and-how-to-choose-max_age_ms) (D5). The values depend on how
   often each testnet price feed updates.
2. TWAP feeds. The maximum-age check would also work for them if a price account carried its source's observation
   time (see "What the bound measures" below).
3. Price precision (proposed). Q64.64 quantises a very small raw price coarsely (D3): the health check's relative
   error is about 1 / (raw price in 2⁻⁶⁴ units). For an 18-decimal collateral against a 6-decimal stablecoin that is
   0.0005% at $0.01 per token, 0.05% at $0.0001, 0.54% at $0.00001 and 5.4% at $0.000001. With the two producers we
   know of the error lowers the price (`twap_oracle` floors its encoding; Kanon's current design divides down), and
   Argo rounds collateral value down, so it costs the borrower borrowing power (and, from M3, extra collateral
   seized) rather than letting a borrow pass LLTV. Proposed: `create_market` requires a fresh price above a floor,
   since a market cannot be changed later, plus a client and monitor warning when a live price drifts under it. A
   proposed default floor of 10,000 units keeps the error under 0.01% but refuses tokens below about $0.00054 in that
   example; the value is open to Logos's view, and set in M4 when real feeds are wired.

## Summary

| # | Topic | M0 spec | M1 | Source |
| --- | --- | --- | --- | --- |
| [D1](#d1-token-program) | Token program | v0.2.4 builtin token | lez-programs v2.0.1 token, pinned in one adapter module | lez-programs `DEPLOYMENTS.md` |
| [D2](#d2-oracle-parameter) | Oracle parameter | a program id | a digest of the oracle program, price account, price source (`source_id`) and `max_age_ms`; the oracle program may not be Argo or the token program | Logos (sasha) |
| [D3](#d3-price-encoding) | Price encoding | `U256`, scale 1e36 | `u128` Q64.64, raw loan units per raw collateral unit | Logos (sasha); stablecoin README §4.5 |
| [D4](#d4-pair-binding) | Pair binding | not specified | the price account's pair must be the market's two tokens | stablecoin README §4.5 |
| [D5](#d5-staleness) | Staleness | none in core | core rejects a zero price, and a price older than `max_age_ms` (1 minute to 1 day) | Logos (sasha) |
| [D5a](#d5a-future-dated-prices) | Future-dated prices | a bounded skew, no value set | reject a price more than 180 s ahead of the clock | our call; Logos (sasha) agreed |
| [D6](#d6-price-account-decode) | Price-account decode | check a layout tag | there is no tag; id, owner, decode and pair checks instead; trailing bytes ignored | Logos (sasha); RFP-019 |
| [D7](#d7-feed-existence) | Feed existence | not specified | `create_market` requires the price account to exist | our call |
| [D8](#d8-time) | Time | seconds | milliseconds from `CLOCK_01` | Logos (sasha) |
| [D9](#d9-irm) | IRM | compiled in | `MarketParams.irm` is a program id; M1 ships accrual scaffolding only | RFP-008 F8, proposal §5, issue 172 |
| [D10](#d10-fee-fields) | Fee fields | fee in Config | `fee` and `pending_fee_shares` in Market, both zero in M1 | M2 fee design |
| [D11](#d11-dead-deposit) | Dead deposit | not specified | `create_market` locks 1_000 raw loan units that nobody can withdraw | proposal §3 |
| [D12](#d12-same-token) | Same token | open question (§7 item 10) | rejected | M1 design check |
| [D13](#d13-clock-source) | Clock source | `CLOCK_01` | unchanged; checked by id, a zero timestamp is rejected | M0 spec §5 |
| [D14](#d14-initial-admin) | Initial admin | first signer of `initialize` | a fixed admin id in the build; M1 uses a public test key | M1 design check; M1 review |
| [D15](#d15-inputs-the-runtime-cannot-check) | Inputs the runtime cannot check | not specified | refused; callers and the admin must be program-owned | M1 review |
| [D16](#d16-morpho-callbacks) | Morpho callbacks | open question (§7 item 9) | not implemented | spec §7 item 9 |
| [D17](#d17-who-a-position-can-be-opened-for) | Who a position can be opened for | any `onBehalf` | the payer, or a program-owned account passed with the transaction | asked by Logos (sasha); design ours, M1 review |
| [D18](#d18-overflow-checks-in-the-guest) | Overflow checks in the guest | `overflow-checks = true` (§7 item 12) | adopted | Logos (sasha), M1 review |
| [D19](#d19-authority-passed-on-by-another-program) | Authority passed on by another program | not specified | withdraw, borrow, withdraw_collateral and the admin handlers take a signer's authority only from its own transaction or from the program that owns its account | Logos (sasha), M1 review |
| [D20](#d20-borrow-share-inflation) | Borrow-share inflation | not specified | a borrow that pays zero assets is refused; what remains is recorded | Logos (sasha), M1 review |

## Details

### D1. Token program

M0 spec: the v0.2.4 builtin token (`programs::token()`, `token_core`).

M1 uses the lez-programs `v2.0.1` token, image id `14b3bc6cc129d0359f9595ba0f60a13e4a8df08ffe8eb1a83251c47abecc67a8`,
pinned as a constant in one adapter module. Its Borsh types are copied there (its `TokenDefinition::Fungible` has an
extra `authority` field, so the builtin decoder rejects its definitions). The M0 spikes keep the builtin.

Source: lez-programs `DEPLOYMENTS.md` on `main` (testnet-legacy, "built from tag v2.0.1"); testnet-legacy faucet
tokens are owned by `14b3bc6c`, not the builtin.

Why one pinned id (spec §2): Argo authorises token calls for its vaults, so a token program id taken from an input
would let a hostile token program act on a market's vaults with Argo's authority. A different token program
therefore needs a new Argo build. Existing markets keep working with their token, and markets do not migrate (F2).
Taking the id from market parameters would be safe only as an admin-enabled set (like IRMs), and only for programs
with the same account layout, because Argo decodes the holdings; we found no LEZ token interface standard. On LEZ 0.4
a program is addressed by its deployment header, and a mutable deployment can be upgraded under the same id. Whether
the 0.4 port can take an admin-enabled set of token programs depends on two open questions for Logos: will the 0.4
token program be deployed immutable, and is a stable token interface planned?

### D2. Oracle parameter

M0 spec: `MarketParams.oracle` is a `ProgramId`.

M1: a 32-byte digest `SHA-256("argo/oracle/v1" ‖ borsh(OracleDescriptor))`, where
`OracleDescriptor = { version: u8, oracle_program: ProgramId, price_account: AccountId, source_id: AccountId,
max_age_ms: u64 }`. The descriptor is stored in Market. The market-id preimage stays 158 bytes. `oracle_program` may
not be the default (unowned) program id.

Who writes the price. The descriptor names it in two ways:

- `oracle_program` is the program that must own the price account. On LEZ v0.2.4 only an account's owner can change
  its data once it is initialised (rule 6 of `validate_execution`, `lee/state_machine/core/src/program/mod.rs`), so
  this is the program that writes the price.
- `source_id` is the source the price account says populated it (RFP-019's `OraclePriceAccount.source_id`).
  `create_market` and every price read refuse a price account whose `source_id` is not the descriptor's.

Both producers we know of set `source_id` once and never change it:

- `twap_oracle` v2.0.1 writes the price source's account id in `CreateOraclePriceAccount`; `PublishPrice` changes only
  the price and the timestamp.
- Kanon writes the constant `RedStone` and refuses to overwrite it (Kanon ADR 22).

A producer that did change it would make the market refuse its prices. That is the same per-market halt as a stale
feed ([D5 and F11](#d5-and-f11-why-the-core-checks-staleness-and-how-to-choose-max_age_ms)).

`create_market` also refuses Argo's own id and the pinned token program as `oracle_program`. Neither writes prices,
and users choose what their accounts hold (Argo's markets and positions; token definitions and holdings), so a market
bound to one of them would not be reading a price feed.

Source: Logos (sasha) accepted `hash(program id, price account id, maxAge)` with the GUI showing the inputs. In the M1
review (December 2026) sasha pointed out that the descriptor did not name who writes the price. We added
`source_id` then. Nothing was deployed, so descriptor version 1 has these five fields. Sasha's follow-up asked
`create_market` to refuse Argo's own id and the token program as `oracle_program`.

### D3. Price encoding

M0 spec: `U256`, scale 1e36.

M1: `u128` Q64.64, meaning raw loan-token units per one raw collateral-token unit
(`twap_oracle_core::PRICE_FRACTIONAL_BITS = 64`). `ORACLE_PRICE_SCALE` (1e36) is removed. Collateral value =
`collateral × price / 2^64` with a wide intermediate, rounded down. The encoding fixes the range: a raw/raw price
must be below 2^64, a price below 2^-64 becomes 0 and is refused as zero, and very small prices are coarsely
quantised (spec §5 raised the u128 range question). Kanon, the RFP-020 RedStone adaptor, currently writes
`(median << 64) / 10^decimals`, a price per whole base asset (Kanon ADR 17), so whether a given Kanon feed is raw/raw
for a market's two tokens is checked when M4 wires real feeds.

Source: Logos (sasha): every `OraclePriceAccount` producer, RedStone included, must write this encoding;
lez-programs stablecoin README §4.5 on `main` ("Every producer must use this encoding").

### D4. Pair binding

M0 spec: not specified.

M1: the price account must decode as `OraclePriceAccount` with `base_asset = collateral_token` and
`quote_asset = loan_token`. The pair is checked against the market's tokens, not stored twice.

Source: stablecoin README §4.5 (the same check, with its own orientation).

### D5. Staleness

M0 spec: no staleness check in core (RFP-008 Reliability preamble).

M1: core rejects a price when `now_ms − price.timestamp > max_age_ms` and when `price == 0`. `max_age_ms` must be in
`[60_000, 86_400_000]` (one minute to one day). This is a recorded deviation from the preamble, justified against F11
[below](#d5-and-f11-why-the-core-checks-staleness-and-how-to-choose-max_age_ms).

Source: Logos (sasha) accepted it: "justify the maxAge values against the strand-collateral risk in F11". The
one-day ceiling is from stablecoin README §8.

### D5a. Future-dated prices

M0 spec: §7 item 2 tolerates a price later than the clock "up to a bounded skew", with no value set.

M1: core also rejects a price stamped more than `MAX_FUTURE_SKEW_MS` = 180 s after `now_ms`. Without it, a price
dated in the future does not age until the clock reaches its timestamp, so it stays fresh well past `max_age_ms`
(forever if dated far enough ahead), which defeats D5. 180 s is Kanon's forward tolerance: it accepts a RedStone
package dated at most 180 s ahead of `CLOCK_01` (Kanon ADR 18), and the price account's timestamp is that round time
(Kanon ADR 22). So a price Kanon accepted is not rejected by this check, unless `CLOCK_01` moved backwards between
Kanon's write and Argo's read (v0.2.4 does not enforce increasing block timestamps, spec §5).

Source: our call, found in M1 review. Logos (sasha) agreed to keep it.

### D6. Price-account decode

M0 spec: §7 item 2 checks the price account's id, owner and "a layout tag".

M1: `OraclePriceAccount` has no layout tag; the id, owner, decode, pair (D4) and source (D2) checks stand in for it.
Decode with `BorshDeserialize::deserialize(&mut slice)`, ignoring trailing bytes, so a field appended later under
RFP-019's append-friendly standard does not break markets that exist. A deployed core's code cannot change and it
accepts only descriptor `version` 1, so reading a new field needs a new build of Argo, deployed under a new program
id; markets on the deployed core never start reading it.

Source: Logos (sasha): existing markets keep what they committed to; RFP-019 append-friendly evolution.

### D7. Feed existence

M0 spec: not specified.

M1: `create_market` requires the price account to exist, be owned by `oracle_program`, decode with the right pair
and carry the descriptor's `source_id`.
An immutable market bound to a missing feed cannot be repaired.

Source: our call. The stablecoin allows a feed that does not exist yet because its admin can rotate it; Argo has no
rotation.

### D8. Time

M0 spec: `now = timestamp / 1000`, `last_update` in seconds.

M1: milliseconds throughout: `last_update_ms`, and `now_ms` from `CLOCK_01`. Rates will stay per second (Morpho
constants); M2's accrual will use `rate × elapsed_ms / 1000` through `mul_div`, so sub-second elapsed time is not
truncated before the multiply (the single division at the end rounds down). All time reads go through one function,
so a caller-passed `now` with a validity window can replace it later.

Source: Logos (sasha): timestamps in ms from `CLOCK_01`.

### D9. IRM

M0 spec: IRMs compiled into Argo (proposed in §3 and §7 item 13).

M1: `MarketParams.irm` is a `ProgramId`; Config holds the enabled set. M1 ships the accrual scaffolding only
(`last_update_ms` moves forward, never back; the rate is 0). In M2 a market whose IRM is the pinned `argo_irm` id runs
`irm_core` in-frame; the rate model, the standalone `argo_irm` program and the module-vs-accrual parity test are M2.

Source: RFP-008 F8, proposal §5, issue 172; Logos (sasha) on F8 reads.

### D10. Fee fields

M0 spec: a fee fraction in Config (§7 item 5).

M1: Market holds `fee` and a reserved `pending_fee_shares`, both zero in M1, so the layout does not change in M2.

Source: the M2 fee design (fee shares accrue in Market, with a permissionless claim).

### D11. Dead deposit

M0 spec: not specified.

M1: `create_market` takes `DEAD_DEPOSIT` (1_000) raw loan units from the creator's holding into LoanVault, credited as
supply shares to `Position(market, dead_owner(market))`, where `dead_owner = SHA-256("argo/dead-owner" ‖ market_id)`:
an id no key and no program can authorise, so nobody can withdraw it. The creator pays.

Why a dead deposit as well as virtual shares: virtual shares already protect an empty market
(`argo_core` test `empty_market_first_deposit_is_not_100_percent`). Morpho recommends a dead deposit on top of them
against inflation attacks, and its shares can never be withdrawn, so a market never returns to empty. In M1, where
accounting is not balance-based and interest is 0, it is defence in depth.

Why 1_000 raw units whatever the decimals: on an empty market they mint 1_000 × `VIRTUAL_SHARES` (1e6) = 1e9 shares
(`argo_core/src/shares.rs`), the amount Morpho's market dead-deposit tutorial prescribes, "exactly 1e9 shares
regardless of the asset's decimals", because shares scale by a fixed `VIRTUAL_SHARES`, not by decimals
([Morpho docs](https://docs.morpho.org/curate/tutorials-market-v1/dead-deposit/)). In Morpho it is a separate step
after creation; Argo makes it inside `create_market`, so it is always the first deposit. The v2.0.1 token definition
has no decimals field, so it could not be scaled anyway. It costs the creator 1_000 of the token's smallest units:
negligible at 6 to 18 decimals, 10 whole units at 2 decimals and 1_000 at 0.

Source: proposal §3 ("a small dead deposit at market creation"); Morpho's dead-deposit tutorial.

### D12. Same token

M0 spec: open question (§7 item 10: forbid it, or support it).

M1: `create_market` rejects `loan_token == collateral_token`. This is a recorded deviation from Morpho, which allows
it. In practice the runtime already rejects it, because the two definition inputs would be the same account.

Source: M1 design check.

### D13. Clock source

M0 spec: `CLOCK_01`.

M1: unchanged. `CLOCK_01` is asserted by id (a fixed genesis id no key or program can derive), and `timestamp == 0`
is rejected. D15 makes a forged clock impossible.

Source: M0 spec §5.

### D14. Initial admin

M0 spec: the first signer of `initialize`.

M1: `initialize` accepts only `ADMIN_GENESIS`, a constant in the image (deployment has no signer, so otherwise anyone
could initialise first). M1 uses the public test key `[1; 32]`; a real key replaces it before any public
deployment. A fresh admin account is claimed by Argo (as M0 did) so it stays checkable; a
program-owned admin account is left alone; an unowned account that has already signed anything is refused (it can
never be claimed or checked). So the real admin key must either sign nothing before `initialize` or already be
program-owned.

M2's RFP-001 nominate/accept moves the admin after `initialize`, but on 0.2.4 it cannot replace the constant: a
deployment has no signer, so the image itself must say who may initialise. A public deployment on 0.2.4 therefore
needs a build whose source differs from the tested one in this constant.

On LEZ 0.4 we expect to drop it. A deployment's header is an account its deployer must authorise ("CreateHeader target
must be an authorized account", v0.4.1 `lee/program_loader/src/lib.rs:260-263`), so initialisation can require the
header's authorisation and take the admin as an argument. lez-programs' stablecoin does this on LEZ v0.2.5-rc2,
which already has headers (PR #470, on `main`); its 0.4 port is still pending (PR #494), so we will confirm this in
our port. On 0.4 the program id is the header address, not the image, so no source change would separate the tested
and audited commit from the deployed build.

Source: M1 design check; M1 review.

### D15. Inputs the runtime cannot check

M0 spec: not specified.

M1: every handler refuses an input that is owned by the default program id and is not the default account. SPEL's
generated `main` (rev 1ef0500) drops such inputs from the output, and LEZ v0.2.4 checks state and authorisation only on
the pre-states a program outputs (`lee/state_machine/src/validated_state_diff/mod.rs:143-173`), so a calling program
could forge them with any content and any `is_authorized`. Consequences: a position owner acting in person (`caller`)
must be a program-owned account, such as a token holding; the admin must be program-owned after `initialize`; payer
and receiver holdings must be holdings of the market's token owned by the pinned token program; and a plain key
cannot be given a position (D17).

Status: a workaround for LEZ v0.2.4 with SPEL rev 1ef0500, not the model we want.

- SPEL v0.7.0, Argo's M2 bump, still omits these inputs from the output (`spel-framework-macros/src/lib.rs:399-425`
  at tag `v0.7.0`), so D15 still applies to Argo after that bump.
- On 0.4 the executor loads each actor's state itself and rejects a transition whose input differs (v0.4.1
  `lee/state_machine/core/src/execution_state.rs:1417-1452`), and accounts have no owner, so we expect D15 to go in
  the 0.4 port.
- Re-check rule: on every SPEL or LEZ bump, D15 is re-derived from the new source, not carried over on trust. The
  `forged_input_tests` call the handlers directly, so they would still pass if SPEL's `main` changed (adp's review).

Source: M1 review (forged-caller theft path through a wrapper program).

### D16. Morpho callbacks

M0 spec: open question (§7 item 9: drop the callbacks in M1 and record the deviation, or add them).

M1: not implemented. There is no `onMorphoSupply` / `onMorphoRepay` / `onMorphoSupplyCollateral` / liquidation
callback. A liquidator or repayer holds the loan tokens up front.

Source: spec §7 item 9.

### D17. Who a position can be opened for

M0 spec: `supply` and `supply_collateral` take any `onBehalf` (Morpho).

M1: `supply` and `supply_collateral` refuse a plain key (an account no program owns) as `on_behalf`, the owner that
on 0.2.4 can never act on its position. `on_behalf` must be the payer (a holding of the pinned token program), or its
own account must be passed as the last input and be program-owned, the rule every `caller` already follows (D15). A
plain key is refused even while it is fresh: once it signs a transaction that leaves it unowned, it can never be
claimed (LEZ v0.2.4 rule 7, `lee/state_machine/core/src/program/mod.rs:730-738`), and a position it owned would be
locked until F17 (M3). To supply for such a key, make it a token holding first. Holdings, and PDAs their program has
already claimed (a bundler's or a vault's state account), still qualify; an unclaimed PDA is refused until its
program claims it. A token holding at a program's PDA cannot act either: no key signs for it, and the program does
not own it (D19), so a position it owns is locked until F17. An id nobody can act for that is program-owned (one of
Argo's own accounts, say) is not detected, as in Morpho.

Source: Logos (sasha), M1 review question on deposits locked under an owner that can never act. On 0.4 we expect any
key to be able to act (D15) and plan to return to Morpho's semantics there.

### D18. Overflow checks in the guest

M0 spec: §7 item 12 proposed `overflow-checks = true` in the guest release profile. M1 first relied on clippy's
`arithmetic_side_effects = "deny"` alone.

M1: the guest's release profile sets `overflow-checks = true`, so an arithmetic overflow anywhere in the guest, the
dispatcher crate and dependencies included, panics instead of wrapping. The guest is its own workspace, so its
`[profile.release]` applies: risc0-build 3.0.5 runs `cargo build --release` on it after clearing every inherited
`CARGO*` variable, and the `CARGO_ENCODED_RUSTFLAGS` it sets carry no overflow setting, so nothing overrides the
profile (the image id changed when the line was added). The clippy lint stays for Argo's workspace crates, where
`argo_core::math` wraps only explicitly (`wrapping_*`), so none of them relies on silent wrapping; with the checks on,
the 41 in-process tests and the sequencer run (at `RISC0_DEV_MODE` 1 and 0) still pass. Cost per operation:
[`compute.md`](compute.md).

Source: Logos (sasha), M1 review.

### D19. Authority passed on by another program

M0 spec: not specified.

M1: `withdraw`, `borrow`, `withdraw_collateral`, `initialize`, `enable_lltv` and `enable_irm` take the signer's
authority (the `caller`, or the admin) in two ways only: from a transaction that calls Argo directly, or from a
chained call made by the program that owns the signer's account. Otherwise they refuse with "authority relayed by a
program that does not own it".

Why: LEZ v0.2.4 keeps a signer's account authorised for the whole call chain
(`lee/state_machine/src/validated_state_diff/mod.rs:264-285`). Without the check, any program an owner signed a
transaction for could call Argo with the owner's account and withdraw the owner's supply or collateral, or borrow
against it, to anyone; a program the admin signed for could enable an LLTV or an IRM. Sasha reproduced the first on
`37fcf26` with a relay program. SPEL gives each handler the calling program's id (`ProgramContext.caller_program_id`,
the default id for a direct call).

What it means for program-controlled holdings:

- A program holds positions through an account it owns, typically a PDA it has claimed, as a vault would. It acts on
  them by calling Argo itself and authorising the PDA with its seed; Argo then sees the PDA's owner as the caller.
  This is Morpho's `msg.sender == onBehalf`: a MetaMorpho vault supplies and withdraws with
  `onBehalf = address(this)`, and on LEZ a program's PDA stands in for its address.
- A program cannot act for an account it does not own, even in a transaction that account signed. A token holding is
  owned by the pinned token program, which makes no chained calls, so only a transaction its holder sends to Argo
  acts on that holding's positions. Letting a program act on someone else's position waits for manager
  authorisation (F17, M3), Morpho's `setAuthorization`.
- A token holding at a program's PDA is owned by the token program, not by that program, so the program cannot act
  for a position the holding owns. Such a position can still be opened (the program paying from the holding for the
  holding, or anyone supplying for it, D17), and it then stays locked until F17. A vault therefore holds its
  positions through an account it owns, such as its state account, and pays in from its holding; Argo does not
  detect the locked case.
- For the same reason a program cannot hand its PDA's authority to another program: if a vault's PDA reaches Argo
  through a second program, Argo refuses it.
- `supply`, `supply_collateral`, `repay` and `create_market` are not guarded. They take tokens only from the payer's
  holding, which the signature authorises for the whole transaction anyway, and a guard there would stop a vault
  paying in from the token holding at its PDA.

Tests: `relayed_withdraw_is_refused`, `relayed_borrow_is_refused`, `relayed_withdraw_collateral_is_refused`,
`relayed_enable_lltv_is_refused`, `relayed_enable_irm_is_refused` and `relayed_initialize_is_refused` send the call
through a deployed relay program, check that nothing moved, then make the same call directly;
`a_program_acts_for_a_pda_it_owns` withdraws, borrows and withdraws collateral for the relay's own PDA, and
`a_program_cannot_act_for_its_token_holding` shows the locked case. The relay
(`programs/argo_lending/methods/guest/src/bin/test_relay.rs`) is test-only and never deployed.

On 0.4 a signature authorises only the transaction's root call ([On LEZ 0.4](#on-lez-04)), so we expect the runtime
to cover this there; like D15, D19 is re-derived in the port.

Source: Logos (sasha), M1 review follow-up (December 2026).

### D20. Borrow-share inflation

M0 spec: not specified.

M1: `borrow` refuses a borrow by shares whose assets round down to zero ("borrow pays zero assets"). Such a borrow is
debt for nothing: on an empty borrow side each one could double `total_borrow_shares`, until a normal borrow's shares
no longer fit in 128 bits.

What remains, recorded rather than fixed:

- Round trips still inflate an empty borrow side. With no other debt, a borrower borrows by shares for exactly one
  unit (assets round down), then repays one share, which costs one unit (assets round up) and takes
  `total_borrow_assets` back to zero (it floors there, as Morpho's `zeroFloorSub` does). Each round trip about
  triples `total_borrow_shares`. The borrower receives and repays the same unit, so the cost is the transactions and
  collateral for about two units.
- A borrow of 1e18 raw units overflows after 62 transactions, 1e9 after 100 and 1e6 after 112. With zero-asset
  borrows allowed it took 49, 79 and 89, so the refusal closes the free path but slows the rest only a little
  (`argo_core` test `shares::tests::borrow_share_inflation_left_after_refusing_zero_asset_borrows`, on Argo's share
  math).
- Impact: borrowing in that market fails with "shares overflow", and so can a repay by assets. Supply, withdrawals,
  collateral and the health check are unaffected (a position's debt is its shares converted to assets, which shrinks
  as shares inflate), so no funds are at risk. A repay by shares still works, because every borrow's health check
  keeps `total_borrow_shares` small enough to convert, and anyone may repay for anyone: repaying the inflating
  position's shares costs about one unit and undoes the inflation (the same test checks the cost). The borrower can
  then start again.
- It needs a borrow side with almost no debt. With A units borrowed, a round trip lowers the borrow share price by a
  factor of about (A + 3) / (A + 1), so once a market has real debt it barely moves.
- Morpho Blue has the same share math (1e6 virtual shares, one virtual asset, the same rounding and floor) and does
  not refuse zero-asset borrows. It documents the rest as a known limit of `createMarket`: "The borrow share price of
  a market with less than 1e4 assets borrowed can be decreased by manipulations, to the point where
  `totalBorrowShares` is very large and borrowing overflows" (morpho-blue `src/interfaces/IMorpho.sol` at commit
  `7dc3d93`).
- Not fixed in M1, as in Morpho. Whether and how to bound it is for M2, where interest accrual changes the same
  code.

Source: Logos (sasha), M1 review follow-up (December 2026).

## D5 and F11: why the core checks staleness, and how to choose `max_age_ms`

RFP-008 F11 rules out an emergency pause because pausing a market with active borrows would strand collateral
and stop liquidations. A staleness check is a narrow, automatic halt of the same kind, so it has to be weighed
against that failure mode.

What a stale price blocks in Argo: `borrow`, `withdraw_collateral` while the position has debt, and (from M3)
`liquidate`. What it never blocks: `supply`, `withdraw`, `supply_collateral`, `repay`, and `withdraw_collateral`
with no debt. So a stale price never stops a lender leaving (liquidity permitting) or a borrower who repays in full
and then withdraws (both subject to the M1 caller rule under "Still open"). It strands collateral only for a
borrower who cannot repay in full, and only while the feed is stale; from M3 it also pauses liquidations in that
market for the same time.

The trade-off. A LEZ price account is passive data: it cannot refuse to be read, and a market's price account is
fixed for life (a Morpho oracle, by contrast, is a contract: it can revert, and depending on its implementation it can be re-pointed). Without
a bound, a feed that stops publishing strands nothing, but the market keeps acting on a frozen price indefinitely:
borrowers can borrow against a collateral price that is no longer true (lenders' loss), and from M3 healthy
positions could be liquidated, or unhealthy ones left alone, at that price. With the bound, the market stops acting
on that price after `max_age_ms`, at the cost of stranding the collateral of borrowers who cannot repay in full
until the feed resumes. We prefer the bound: it caps how long a market can act on a price whose timestamp has stopped
advancing, and a stale price never stops a borrower who can repay in full.

What the bound measures. Argo computes age as `now_ms − timestamp`, where `timestamp` is whatever the producer
stored, so its meaning depends on the feed:

- `twap_oracle` (lez-programs v2.0.1, the feed the sequencer e2e uses): `PublishPrice` needs no signer and stamps
  `timestamp = now` from `CLOCK_01`; by design a price that has not changed still gets a fresh timestamp
  (`programs/twap_oracle/src/publish_price.rs`). So for a TWAP feed the bound only shows that someone published
  recently. It cannot tell that the source behind the TWAP has stopped reporting: that time
  (`CurrentTickAccount.last_updated`) is not in the `OraclePriceAccount`, and Argo reads only that account. Logos's
  RFP-019 review raised the same concern (M1-019-04, logos-co/rfp issue 215) and accepted extrapolating the
  published timestamp to the live clock as the fix; extrapolation keeps the timestamp fresh but does not show
  whether the source is still reporting. We will ask Logos whether the price account could carry the source's
  observation time, which markets created on a new Argo build (a new program id, D6) could then commit to reading.
- Kanon (the RFP-020 RedStone adaptor, branch `m3-delivery`): the timestamp is the RedStone round's observation
  time, not the write time (Kanon ADR 22), and Kanon accepts a round that is already up to its per-feed `max_age`
  old when it writes it (300 s on its testnet feeds, Kanon `TESTNET.md`). Here the bound does measure the source's
  age, but a price can already be minutes old when it lands.

Choosing the value. `max_age_ms` should be long enough that only a feed that has really stopped trips it, and no
longer:

- `max_age_ms ≥ 2 × the feed's update interval + its longest observation-to-write delay + one block interval`.
  Two intervals tolerate one missed update. The delay is 0 for TWAP and up to the feed's own `max_age` for Kanon.
  The block term covers Argo seeing time only once per block (`CLOCK_01` holds the previous block's time, spec §5).
- Update interval: for TWAP, the publishing cadence the market creator relies on (not the TWAP window); for Kanon,
  the relayer's heartbeat, which Kanon has not fixed yet (its M4).
- Floor 60 s, about one testnet-legacy block (consecutive block timestamps 60.1 to 60.2 s apart, read over RPC on
  2026-11-12). It is only a sanity bound: at the floor, a `CLOCK_01`-stamped price is fresh only in the block it
  was written. Usable values come from the rule above.
- Ceiling one day: past that a price says little about the market (the stablecoin's bound, stablecoin README §8).

The value is fixed per market at creation and is part of the market id (D2), so lenders judge it with the oracle.
Concrete values per feed are set when M4 wires real feeds. In-process tests use a mock-owned price account; the
sequencer e2e uses a `twap_oracle` v2.0.1 price account. Logos (sasha) accepted the check and asked for this
justification (D5). The rule for choosing the value is ours.

A feed that never updates again. RFP-008 Reliability 1: "If a market's oracle feed becomes permanently unavailable,
the program rejects only operations that depend on that feed (borrows, liquidations) for the affected market." That
is what happens. Lenders can always withdraw the idle liquidity, and borrowers can always repay and then take their
collateral back; borrowing, withdrawing collateral while in debt and (from M3) liquidation stop. The lent-out part
comes back only as borrowers repay. Nothing forces them, though M2's rate model raises the rate while utilisation
stays high. Debt that is never repaid is never liquidated either, so it is never written off (Reliability 2
socialises bad debt only after a liquidation exhausts the collateral): the lenders still in the market carry it,
while idle liquidity goes first come, first served, as in Morpho when an oracle reverts for good. D5 changes only
when a feed counts as unavailable: one that stops updating does so after `max_age_ms`, instead of being trusted at a
frozen price. Against F11: D5 is the kind of narrow per-market halt F11 asks to be justified. Without it a dead LEZ
feed halts nothing, because a price account cannot revert, so the market would keep allowing borrows and (from M3)
liquidations at a frozen price indefinitely. With it, a feed that never returns strands the collateral of borrowers
who cannot repay, for good. We accept that cost because it stays inside one market: markets are isolated, lenders
chose the price account, its source and `max_age_ms` when they supplied (all are in the market id, D2), and the F16
risk monitor tracks oracle feed status so lenders can leave while idle liquidity lasts. The two feed types fail
differently. A `twap_oracle` v2.0.1 feed can be kept fresh by anyone (`PublishPrice` and
`RecordTick` take no signer), so it does not die but can look fresh after its source has stopped (above). On Kanon's
current design (branch `m5-preview`, ADR-0032: "Submission is permissionless") anyone can submit a RedStone price,
but the feed stops for good if RedStone stops signing that asset.

## Not implemented from the M0 spec

- §3 "Credited holdings must exist" allowed a receiver to be an authorised default account as well as a holding
  of the market's token. M1 accepts only a holding owned by the pinned token program (D15).
- §3 aliasing: the spec proposed one input serving two roles. Not implemented: a transaction may not list an
  account twice, so the `caller` cannot also be the receiver; the user names a second holding as receiver.
- §7 item 2 (check "any confidence field" on `borrow` and on `withdraw_collateral` with debt): not implemented; `confidence_interval` is decoded but not
  checked. Whether and how to use it is decided per feed in M4.
- §7 item 11 (stop claiming the admin's account): not adopted; see D14.
- §7 item 12: `overflow-checks` itself has been adopted since the M1 review (D18); what is not implemented is
  listed below. Clippy's `arithmetic_side_effects = "deny"` (root
  `Cargo.toml`) still rejects unchecked arithmetic in Argo's workspace crates, apart from documented exemptions: in
  non-test code, `argo_core::math`'s widening multiply and long division and the const seed padding in
  `argo_lending_core` (and the same padding in the M0 spike crate); test modules are exempt too. CI runs clippy with
  `-D warnings`. The item's `min_seized` / `max_repaid` bounds belong to liquidation (M3). Its per-operation
  rounding table was not added to spec §5; the directions are in `ops.rs` and `argo_core::health`, and traceability
  rows F4 to F7 cite the tests.

## On LEZ 0.4

LEZ v0.4.0 was tagged on 2026-11-27 and v0.4.1 on 11-30. M1 stays on 0.2.4, as Logos directed (logos-co/ecosystem
issue 251). From reading v0.4.1 and SPEL v0.8.0 (no 0.4 Argo exists yet, so these are expectations to confirm in the
port):

- D15 and D17 go: the executor checks every input, and accounts have no owner.
- D8 and D13: `CLOCK_01` goes. Time comes from a `ReadTimestamp` message to the clock program, checking that the
  reply came from it (or from a validity window).
- Account authorisation. On 0.2.4 a signature marks an account authorised for the whole call chain, and Argo's PDA
  seeds authorise its vaults. On 0.4 a signature authorises only the transaction's root call, and a program passes
  authority on only by attaching grants it holds (or PDA seeds) to each message (v0.4.1
  `lee/state_machine/core/src/execution_state.rs`, `root_grants` and `attach`), so the relayed authority D19 refuses
  should not reach Argo there. Ownership and claims go too: each program keeps its own state on an account. So Argo's caller checks, vault legs, program shell and dispatcher are
  rewritten, and SPEL v0.8.0 retires the generated `main` and `#[lez_program]`.
- D1: the adapter is re-targeted at the 0.4 token program (lez-programs PR #494, open), its calls become messages and
  its types are copied again (the 0.4 token definition still has no decimals). The pin becomes that program's header
  address, which fixes its code only if that deployment is immutable (D1's question to Logos). If Logos confirms an
  immutable 0.4 token program and a stable token interface, the port adds an admin-enabled set of token programs
  (like IRMs); until then the id stays pinned.
- D14: initialisation is gated on the deployment header, and the compiled-in admin goes.
- F2: deploy with `immutable: true`.
- Budget: two meters per transaction, which are also the per-block budgets: execution gas in user cycles
  (`MAX_GAS_EXEC` = 10M) and storage gas, the transaction's size in bytes (`MAX_GAS_STOR` = 1M)
  ([`compute.md`](compute.md)).

What carries over: `argo_core`, the market id and oracle descriptor, the oracle checks, the decisions not tied to
the runtime, and the test scenarios.

## Still open

- `on_behalf` must equal the signing `caller` for withdraw, borrow and withdraw_collateral, acting by its own
  transaction or through the program that owns it (D19); manager authorisation (F17) is M3. Since D17, a plain key cannot be given a position, so the deposit trap this item used to describe is
  gone; an id nobody acts for is, as in Morpho, the depositor's mistake.
- Accounts per user. One account holds one token, and a transaction cannot list an account twice, so on 0.2.4 a
  lender uses two holdings of the loan token (one pays and owns the position, one receives withdrawals) and a
  borrower three (a collateral holding that owns the position, a second one that receives withdrawn collateral, and
  a loan-token holding that receives the borrow and repays). D15 adds that the owner must be program-owned, such as
  a holding. The CLI and GUI (M5, M6) create and track them, each its own key. Privacy 4's single-use ephemeral
  account can open a position but cannot act on it again, so M5 decides who owns a private user's position (a
  separate program-owned owner account, or F17 signature authorisation) and the privacy doc records it. On 0.4,
  where D15 goes and accounts carry per-program state, we expect fewer accounts; how many depends on the 0.4 token
  program (lez-programs PR #494).
- RFP-008 F11 asks for an LLTV *removal* function on testnet; M1 has `enable_lltv` only (admin scope is M2).
- TWAP feeds and staleness: see "What the bound measures" above; this is for M4.

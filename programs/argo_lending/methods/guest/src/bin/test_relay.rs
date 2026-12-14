//! Test-only relay for the in-process tests (decisions.md D19); never deployed.
//! It stands for any program an owner signs for. It hands its accounts on,
//! unchanged, to `target` with the given instruction data, so a signer's
//! authorisation reaches `target` the way LEZ v0.2.4 passes it down a call
//! chain. Accounts that are this program's PDAs under `pda_seeds` are
//! authorised as well, which is how a program acts for a PDA it owns.
#![cfg_attr(not(test), no_main)]

use nssa_core::account::AccountId;
use nssa_core::program::{
    read_lee_inputs, AccountPostState, ChainedCall, InstructionData, PdaSeed, ProgramId,
    ProgramInput, ProgramOutput,
};

#[cfg(not(test))]
risc0_zkvm::guest::entry!(main);

/// `(target, target's instruction data, seeds of this program's PDAs to authorise)`.
type Instruction = (ProgramId, InstructionData, Vec<PdaSeed>);

fn main() {
    let (
        ProgramInput {
            self_program_id,
            caller_program_id,
            pre_states,
            instruction: (target, instruction_data, pda_seeds),
        },
        instruction_words,
    ) = read_lee_inputs::<Instruction>();
    let pdas: Vec<AccountId> = pda_seeds
        .iter()
        .map(|seed| AccountId::for_public_pda(&self_program_id, seed))
        .collect();
    let forwarded = pre_states
        .iter()
        .cloned()
        .map(|mut account| {
            if pdas.contains(&account.account_id) {
                account.is_authorized = true;
            }
            account
        })
        .collect();
    // The relay changes nothing itself. LEZ rule 7 means every input must be
    // program-owned or the default account, which all the tests' inputs are.
    let post_states = pre_states
        .iter()
        .map(|account| AccountPostState::new(account.account.clone()))
        .collect();
    ProgramOutput::new(
        self_program_id,
        caller_program_id,
        instruction_words,
        pre_states,
        post_states,
    )
    .with_chained_calls(vec![ChainedCall {
        program_id: target,
        pre_states: forwarded,
        instruction_data,
        pda_seeds,
    }])
    .write();
}

use anchor_lang::prelude::*;
use crate::constants::*;
use crate::state::*;

/// Context for get_policy view instruction
#[derive(Accounts)]
pub struct GetPolicy<'info> {
    /// Policy PDA
    #[account(
        seeds = [POLICY_SEED, policy.pool.as_ref()],
        bump = policy.bump
    )]
    pub policy: Account<'info, PolicyPda>,
}

/// Context for get_progress view instruction
#[derive(Accounts)]
pub struct GetProgress<'info> {
    /// Pool reference for PDA derivation
    /// CHECK: Used only for seeds
    pub pool: UncheckedAccount<'info>,
    
    /// Progress PDA for specific day
    #[account(
        seeds = [
            PROGRESS_SEED,
            pool.key().as_ref(),
            &progress.day_index.to_le_bytes()
        ],
        bump = progress.bump
    )]
    pub progress: Account<'info, ProgressPda>,
}

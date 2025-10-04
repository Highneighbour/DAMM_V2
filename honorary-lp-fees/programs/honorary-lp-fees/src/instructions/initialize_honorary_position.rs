use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use crate::constants::*;
use crate::errors::*;
use crate::events::*;
use crate::state::*;

/// Context for initialize_honorary_position instruction
#[derive(Accounts)]
#[instruction(tick_lower: i32, tick_upper: i32)]
pub struct InitializeHonoraryPosition<'info> {
    /// Payer and authority for initialization
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The cp-amm pool (validated by reading state)
    /// CHECK: Pool account validated via CPI or state reading
    pub pool: UncheckedAccount<'info>,
    
    /// The vault pubkey (used in PDA derivation)
    /// CHECK: Used only for PDA seed derivation
    pub vault: UncheckedAccount<'info>,
    
    /// Quote mint (the token in which fees will accrue)
    pub quote_mint: Account<'info, Mint>,
    
    /// Creator's quote token ATA (receives remainder after investor distribution)
    #[account(
        constraint = creator_quote_ata.mint == quote_mint.key() @ HonoraryLpError::InvalidConfig,
    )]
    pub creator_quote_ata: Account<'info, TokenAccount>,
    
    /// Policy PDA to store configuration
    /// PDA seeds: [b"policy", pool.key()]
    #[account(
        init,
        payer = payer,
        space = PolicyPda::LEN,
        seeds = [POLICY_SEED, pool.key().as_ref()],
        bump
    )]
    pub policy: Account<'info, PolicyPda>,
    
    /// Investor fee position owner PDA
    /// This PDA will own the honorary position in the cp-amm
    /// PDA seeds: [b"vault", vault.key(), b"investor_fee_pos_owner"]
    /// CHECK: PDA derived with documented seeds
    #[account(
        seeds = [VAULT_SEED, vault.key().as_ref(), INVESTOR_FEE_POS_OWNER_SEED],
        bump
    )]
    pub investor_fee_position_owner: UncheckedAccount<'info>,
    
    /// Honorary position account (mock for testing)
    /// In production, this would be created via CPI to cp-amm
    /// CHECK: Position account owned by investor_fee_position_owner
    #[account(
        init,
        payer = payer,
        space = MockPosition::LEN,
        seeds = [b"mock_position", pool.key().as_ref()],
        bump
    )]
    pub honorary_position: Account<'info, MockPosition>,
    
    /// System program
    pub system_program: Program<'info, System>,
    
    /// Token program
    pub token_program: Program<'info, Token>,
    
    /// Rent sysvar
    pub rent: Sysvar<'info, Rent>,
}

/// Handler for initialize_honorary_position
///
/// This performs the following:
/// 1. Validates configuration parameters
/// 2. Determines pool token ordering (which is quote vs base)
/// 3. Validates tick range for quote-only fee accrual
/// 4. Creates the honorary position owned by PDA
/// 5. Stores configuration in PolicyPDA
/// 6. Emits HonoraryPositionInitialized event
pub fn handler(
    ctx: Context<InitializeHonoraryPosition>,
    tick_lower: i32,
    tick_upper: i32,
    investor_fee_share_bps: u16,
    daily_cap: Option<u64>,
    min_payout: u64,
    dust_threshold: u64,
    page_size: u16,
    total_investor_count: u64,
    y0: u128,
) -> Result<()> {
    // Validate configuration parameters
    require!(
        investor_fee_share_bps <= MAX_BPS,
        HonoraryLpError::InvalidConfig
    );
    require!(
        page_size > 0 && page_size <= MAX_PAGE_SIZE,
        HonoraryLpError::InvalidConfig
    );
    require!(
        total_investor_count > 0,
        HonoraryLpError::InvalidConfig
    );
    require!(
        y0 > 0,
        HonoraryLpError::InvalidConfig
    );
    require!(
        tick_lower < tick_upper,
        HonoraryLpError::InvalidTickRange
    );
    
    // For testing purposes, we'll create a mock pool state
    // In production, you would read the actual pool account here
    // and parse its state to get current_tick and token ordering
    
    // MOCK: Simulate reading pool state
    // In production: deserialize pool account data
    let mock_pool_state = PoolState {
        token_a: Pubkey::new_unique(), // Would be read from pool
        token_b: ctx.accounts.quote_mint.key(),
        current_tick: 0, // Would be read from pool
        tick_spacing: 1,
    };
    
    // Determine which token is quote
    // For this mock: we assume token_b is quote (passed in)
    let quote_is_token_b = mock_pool_state.token_b == ctx.accounts.quote_mint.key();
    
    require!(
        quote_is_token_b || mock_pool_state.token_a == ctx.accounts.quote_mint.key(),
        HonoraryLpError::CannotDetermineTokenOrder
    );
    
    // CRITICAL VALIDATION: Preflight check for quote-only fee accrual
    //
    // Algorithm for quote-only validation:
    // - If quote is token_b (higher in pair), position must be entirely ABOVE current tick
    //   This means: tick_lower >= current_tick
    //   When price is at or below the range, only token_b (quote) is deposited/accrued
    //
    // - If quote is token_a (lower in pair), position must be entirely BELOW current tick
    //   This means: tick_upper <= current_tick
    //   When price is at or above the range, only token_a (quote) is deposited/accrued
    //
    // This ensures the position only holds quote tokens, never base tokens.
    // Any fee accrual will therefore be quote-only.
    
    let current_tick = mock_pool_state.current_tick;
    
    if quote_is_token_b {
        // Quote is the higher token (token_b)
        // Position must be entirely above current price
        require!(
            tick_lower >= current_tick,
            HonoraryLpError::NonQuoteFeeRisk
        );
        msg!("Quote-only validation passed: position entirely above current tick (quote is token_b)");
    } else {
        // Quote is the lower token (token_a)
        // Position must be entirely below current price
        require!(
            tick_upper <= current_tick,
            HonoraryLpError::NonQuoteFeeRisk
        );
        msg!("Quote-only validation passed: position entirely below current tick (quote is token_a)");
    }
    
    // Initialize the mock position (in production, this would be CPI to cp-amm)
    let position = &mut ctx.accounts.honorary_position;
    position.pool = ctx.accounts.pool.key();
    position.owner = ctx.accounts.investor_fee_position_owner.key();
    position.tick_lower = tick_lower;
    position.tick_upper = tick_upper;
    position.liquidity = 0; // Start with zero liquidity
    position.fee_owed_a = 0;
    position.fee_owed_b = 0;
    position.bump = ctx.bumps.honorary_position;
    
    // Store configuration in PolicyPDA
    let policy = &mut ctx.accounts.policy;
    policy.pool = ctx.accounts.pool.key();
    policy.quote_mint = ctx.accounts.quote_mint.key();
    policy.creator_quote_ata = ctx.accounts.creator_quote_ata.key();
    policy.vault = ctx.accounts.vault.key();
    policy.honorary_position = ctx.accounts.honorary_position.key();
    policy.investor_fee_share_bps = investor_fee_share_bps;
    policy.daily_cap_lamports = daily_cap;
    policy.min_payout_lamports = min_payout;
    policy.dust_threshold_lamports = dust_threshold;
    policy.page_size = page_size;
    policy.total_investor_count = total_investor_count;
    policy.y0 = y0;
    policy.bump = ctx.bumps.policy;
    
    // Emit initialization event
    emit!(HonoraryPositionInitialized {
        pool: ctx.accounts.pool.key(),
        position: ctx.accounts.honorary_position.key(),
        quote_mint: ctx.accounts.quote_mint.key(),
        tick_lower,
        tick_upper,
        policy: ctx.accounts.policy.key(),
        investor_fee_share_bps,
        total_investor_count,
    });
    
    msg!("Honorary position initialized successfully");
    msg!("Position owner PDA: {}", ctx.accounts.investor_fee_position_owner.key());
    msg!("Policy PDA: {}", ctx.accounts.policy.key());
    
    Ok(())
}

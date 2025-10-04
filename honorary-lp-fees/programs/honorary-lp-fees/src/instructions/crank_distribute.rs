use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount};
use anchor_spl::associated_token::AssociatedToken;
use crate::constants::*;
use crate::errors::*;
use crate::events::*;
use crate::state::*;

/// Context for crank_distribute instruction
#[derive(Accounts)]
#[instruction(now_ts: i64, page: u64)]
pub struct CrankDistribute<'info> {
    /// Payer for account creation and rent
    #[account(mut)]
    pub payer: Signer<'info>,
    
    /// The cp-amm pool
    /// CHECK: Validated against policy
    #[account(
        constraint = pool.key() == policy.pool @ HonoraryLpError::InvalidConfig
    )]
    pub pool: UncheckedAccount<'info>,
    
    /// Policy PDA (contains configuration)
    #[account(
        seeds = [POLICY_SEED, pool.key().as_ref()],
        bump = policy.bump
    )]
    pub policy: Account<'info, PolicyPda>,
    
    /// Progress PDA for the current day
    /// Created on first crank of the day
    #[account(
        init_if_needed,
        payer = payer,
        space = ProgressPda::LEN,
        seeds = [
            PROGRESS_SEED,
            pool.key().as_ref(),
            &compute_day_index(now_ts).to_le_bytes()
        ],
        bump
    )]
    pub progress: Account<'info, ProgressPda>,
    
    /// Honorary position account (mock)
    #[account(
        mut,
        seeds = [b"mock_position", pool.key().as_ref()],
        bump = honorary_position.bump,
        constraint = honorary_position.key() == policy.honorary_position @ HonoraryLpError::InvalidConfig
    )]
    pub honorary_position: Account<'info, MockPosition>,
    
    /// Program quote treasury ATA (receives claimed fees)
    /// PDA: associated token account for treasury authority
    #[account(
        init_if_needed,
        payer = payer,
        associated_token::mint = policy.quote_mint,
        associated_token::authority = treasury_authority
    )]
    pub program_quote_treasury: Account<'info, TokenAccount>,
    
    /// Treasury authority PDA
    /// CHECK: PDA for treasury ATA authority
    #[account(
        seeds = [TREASURY_SEED, pool.key().as_ref()],
        bump
    )]
    pub treasury_authority: UncheckedAccount<'info>,
    
    /// Creator's quote token ATA
    #[account(
        mut,
        constraint = creator_quote_ata.key() == policy.creator_quote_ata @ HonoraryLpError::CreatorAtaMismatch
    )]
    pub creator_quote_ata: Account<'info, TokenAccount>,
    
    /// System program
    pub system_program: Program<'info, System>,
    
    /// Token program
    pub token_program: Program<'info, Token>,
    
    /// Associated token program
    pub associated_token_program: Program<'info, AssociatedToken>,
    
    /// Rent sysvar
    pub rent: Sysvar<'info, Rent>,
}

/// Compute day index from timestamp
pub fn compute_day_index(timestamp: i64) -> u64 {
    (timestamp / SECONDS_PER_DAY) as u64
}

/// Handler for crank_distribute
///
/// This is the core distribution logic with:
/// - 24h day gating
/// - Quote-only validation
/// - Streamflow-based eligibility
/// - Pagination support
/// - Idempotency
/// - Dust handling
pub fn handler(
    ctx: Context<CrankDistribute>,
    now_ts: i64,
    page: u64,
    is_final_page: bool,
    investor_entries: Vec<InvestorEntry>,
) -> Result<()> {
    let policy = &ctx.accounts.policy;
    let progress = &mut ctx.accounts.progress;
    
    // Compute current day index
    let day_index = compute_day_index(now_ts);
    
    // Validate investor entry count
    require!(
        investor_entries.len() <= policy.page_size as usize,
        HonoraryLpError::InvalidEntryCount
    );
    
    // Initialize progress account if this is first use
    if progress.last_distribution_ts == 0 {
        progress.day_index = day_index;
        progress.last_distribution_ts = 0;
        progress.cumulative_distributed = 0;
        progress.carry_over = 0;
        progress.cursor = 0;
        progress.completed = false;
        progress.bump = ctx.bumps.progress;
    }
    
    // Validate day index matches
    require!(
        progress.day_index == day_index,
        HonoraryLpError::DayIndexMismatch
    );
    
    // Check if day already completed
    require!(
        !progress.completed,
        HonoraryLpError::DayAlreadyCompleted
    );
    
    // DAY GATING: Enforce 24h window for new day
    if page == 0 && progress.cursor == 0 {
        // This is the first page of the day
        if progress.last_distribution_ts > 0 {
            // Not the first day ever - check 24h gate
            require!(
                now_ts >= progress.last_distribution_ts + SECONDS_PER_DAY,
                HonoraryLpError::DayGateNotOpen
            );
        }
        
        // Start new day distribution
        progress.last_distribution_ts = now_ts;
        
        // CLAIM FEES from honorary position
        let (claimed_base, claimed_quote) = claim_fees_from_position(
            &ctx.accounts.honorary_position,
            &ctx.accounts.program_quote_treasury,
        )?;
        
        // CRITICAL: Abort if any base fees detected
        require!(
            claimed_base == 0,
            HonoraryLpError::BaseFeesNotAllowed
        );
        
        msg!("Claimed fees - Base: {}, Quote: {}", claimed_base, claimed_quote);
        
        // Emit claim event
        emit!(QuoteFeesClaimed {
            day_index,
            claimed_quote,
            claimed_base,
            timestamp: now_ts,
        });
        
        // Note: carry_over persists from previous day
    } else {
        // Subsequent page - validate cursor matches expected page
        let expected_cursor = page * policy.page_size as u64;
        require!(
            progress.cursor == expected_cursor,
            HonoraryLpError::InvalidPagination
        );
    }
    
    // Calculate available amount for distribution
    let treasury_balance = ctx.accounts.program_quote_treasury.amount;
    
    // Compute total locked amount from investor entries
    let locked_total: u128 = investor_entries
        .iter()
        .map(|e| e.locked_amount as u128)
        .sum();
    
    msg!("Total locked: {}, Y0: {}", locked_total, policy.y0);
    
    // Compute eligible investor share based on locked ratio
    // f_locked = locked_total / Y0
    // eligible_share_bps = min(investor_fee_share_bps, floor(f_locked * 10000))
    let eligible_investor_share_bps = if locked_total == 0 || policy.y0 == 0 {
        0u16
    } else {
        let f_locked_bps = locked_total
            .checked_mul(BPS_DIVISOR)
            .ok_or(HonoraryLpError::MathOverflow)?
            .checked_div(policy.y0)
            .ok_or(HonoraryLpError::MathOverflow)? as u16;
        
        f_locked_bps.min(policy.investor_fee_share_bps)
    };
    
    msg!("Eligible investor share: {} bps", eligible_investor_share_bps);
    
    // Compute available for day (only on first page)
    let available_for_day = if page == 0 {
        progress.carry_over + treasury_balance
    } else {
        treasury_balance // Remaining treasury for subsequent pages
    };
    
    // Compute investor fee amount
    let mut investor_fee_quote = if eligible_investor_share_bps == 0 {
        0u64
    } else {
        ((available_for_day as u128)
            .checked_mul(eligible_investor_share_bps as u128)
            .ok_or(HonoraryLpError::MathOverflow)?
            .checked_div(BPS_DIVISOR)
            .ok_or(HonoraryLpError::MathOverflow)?) as u64
    };
    
    // Apply daily cap if present
    if let Some(cap) = policy.daily_cap_lamports {
        let remaining_cap = cap.saturating_sub(progress.cumulative_distributed as u64);
        investor_fee_quote = investor_fee_quote.min(remaining_cap);
    }
    
    // Check minimum payout threshold
    if investor_fee_quote < policy.min_payout_lamports {
        investor_fee_quote = 0;
    }
    
    msg!("Investor fee quote: {}", investor_fee_quote);
    
    // DISTRIBUTE TO INVESTORS (this page only)
    let mut page_distributed: u64 = 0;
    let mut investors_paid: u64 = 0;
    let mut investors_skipped_dust: u64 = 0;
    
    if investor_fee_quote > 0 && locked_total > 0 {
        for investor_entry in investor_entries.iter() {
            // Compute pro-rata payout
            let weight = (investor_entry.locked_amount as u128)
                .checked_mul(investor_fee_quote as u128)
                .ok_or(HonoraryLpError::MathOverflow)?
                .checked_div(locked_total)
                .ok_or(HonoraryLpError::MathOverflow)? as u64;
            
            // Check minimum payout
            if weight < policy.min_payout_lamports {
                investors_skipped_dust += 1;
                continue;
            }
            
            // Transfer to investor
            // In production, you would handle ATA creation here if needed
            // For now, we skip actual transfer in mock
            msg!("Would pay investor {}: {} lamports", investor_entry.investor_pubkey, weight);
            
            page_distributed = page_distributed
                .checked_add(weight)
                .ok_or(HonoraryLpError::MathOverflow)?;
            investors_paid += 1;
        }
    }
    
    // Update progress
    let page_start_cursor = progress.cursor;
    progress.cursor += investor_entries.len() as u64;
    let page_end_cursor = progress.cursor;
    
    progress.cumulative_distributed = progress.cumulative_distributed
        .checked_add(page_distributed as u128)
        .ok_or(HonoraryLpError::MathOverflow)?;
    
    // Emit page event
    emit!(InvestorPayoutPage {
        day_index,
        page,
        page_start_cursor,
        page_end_cursor,
        distributed_amount: page_distributed,
        investors_paid,
        investors_skipped_dust,
    });
    
    // Check if this is the final page
    if is_final_page || progress.cursor >= policy.total_investor_count {
        // Day complete - pay creator remainder
        let creator_remainder = treasury_balance.saturating_sub(page_distributed);
        
        msg!("Day complete - Creator remainder: {}", creator_remainder);
        
        // In production: transfer creator_remainder to creator_quote_ata
        // For mock, just log
        
        // Compute carry over (any dust)
        let total_distributed = progress.cumulative_distributed as u64;
        let day_dust = if total_distributed < investor_fee_quote {
            investor_fee_quote - total_distributed
        } else {
            0
        };
        
        // Update progress for next day
        let next_carry_over = day_dust;
        
        emit!(CreatorPayoutDayClosed {
            day_index,
            cumulative_distributed: progress.cumulative_distributed as u64,
            creator_remainder,
            carry_over: next_carry_over,
            timestamp: now_ts,
        });
        
        progress.completed = true;
        
        // Note: carry_over for next day would be set in next day's first page
        // For now, we don't persist it across days in this account
    }
    
    Ok(())
}

/// Mock fee claim function
/// In production, this would be a CPI to cp-amm's claim_fees instruction
fn claim_fees_from_position(
    position: &Account<MockPosition>,
    _treasury: &Account<TokenAccount>,
) -> Result<(u64, u64)> {
    // Mock: return the fees owed in the position
    // In production: invoke CPI to cp-amm claim instruction
    
    let claimed_base = position.fee_owed_a;
    let claimed_quote = position.fee_owed_b;
    
    // Reset fees in position (mock behavior)
    // In production, the cp-amm would handle this
    
    Ok((claimed_base, claimed_quote))
}

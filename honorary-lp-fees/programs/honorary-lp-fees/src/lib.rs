use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod instructions;
pub mod state;

use errors::*;
use events::*;
use instructions::*;
use state::*;

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

/// Honorary LP Fee Distribution Program
///
/// This program manages an honorary DAMM v2 LP position that:
/// - Accrues fees ONLY in the quote mint (base fees cause failure)
/// - Distributes fees to investors based on their locked Streamflow tokens
/// - Routes remainder to creator
/// - Supports pagination and idempotency for large investor sets
#[program]
pub mod honorary_lp_fees {
    use super::*;

    /// Initialize an honorary fee position with quote-only validation
    ///
    /// This instruction creates:
    /// - InvestorFeePositionOwnerPda: PDA that will own the honorary position
    /// - PolicyPDA: stores configuration for fee distribution
    /// - Honorary position in the cp-amm pool (owned by PDA)
    ///
    /// The tick range MUST be configured such that the position accrues fees
    /// only in the quote token. This is validated via preflight checks.
    ///
    /// # Arguments
    /// * `tick_lower` - Lower tick bound for the position
    /// * `tick_upper` - Upper tick bound for the position
    /// * `investor_fee_share_bps` - Base investor share in basis points (0-10000)
    /// * `daily_cap` - Optional daily cap on investor distributions (lamports)
    /// * `min_payout` - Minimum payout per investor to avoid dust (lamports)
    /// * `dust_threshold` - Threshold for what constitutes dust (lamports)
    /// * `page_size` - Number of investors to process per page
    /// * `total_investor_count` - Total number of investors
    /// * `y0` - Total investor allocation at TGE (for locked ratio calculation)
    pub fn initialize_honorary_position(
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
        instructions::initialize_honorary_position::handler(
            ctx,
            tick_lower,
            tick_upper,
            investor_fee_share_bps,
            daily_cap,
            min_payout,
            dust_threshold,
            page_size,
            total_investor_count,
            y0,
        )
    }

    /// Permissionless crank to distribute quote fees to investors and creator
    ///
    /// This instruction:
    /// 1. Enforces 24h gate (first crank of day must wait)
    /// 2. Claims quote fees from honorary position
    /// 3. Aborts if any base fees are detected
    /// 4. Distributes to investors pro-rata by locked tokens
    /// 5. Handles pagination for large investor sets
    /// 6. Routes remainder to creator on day completion
    /// 7. Ensures idempotency (safe to retry pages)
    ///
    /// # Arguments
    /// * `now_ts` - Current timestamp (signed by caller)
    /// * `page` - Page number (0-indexed)
    /// * `is_final_page` - Whether this is the last page of investors
    /// * `investor_entries` - Array of investor data for this page
    pub fn crank_distribute(
        ctx: Context<CrankDistribute>,
        now_ts: i64,
        page: u64,
        is_final_page: bool,
        investor_entries: Vec<InvestorEntry>,
    ) -> Result<()> {
        instructions::crank_distribute::handler(ctx, now_ts, page, is_final_page, investor_entries)
    }

    /// View instruction: Get policy configuration
    pub fn get_policy(ctx: Context<GetPolicy>) -> Result<PolicyData> {
        Ok(PolicyData {
            pool: ctx.accounts.policy.pool,
            quote_mint: ctx.accounts.policy.quote_mint,
            creator_quote_ata: ctx.accounts.policy.creator_quote_ata,
            investor_fee_share_bps: ctx.accounts.policy.investor_fee_share_bps,
            daily_cap_lamports: ctx.accounts.policy.daily_cap_lamports,
            min_payout_lamports: ctx.accounts.policy.min_payout_lamports,
            dust_threshold_lamports: ctx.accounts.policy.dust_threshold_lamports,
            page_size: ctx.accounts.policy.page_size,
            total_investor_count: ctx.accounts.policy.total_investor_count,
            y0: ctx.accounts.policy.y0,
        })
    }

    /// View instruction: Get progress for a specific day
    pub fn get_progress(ctx: Context<GetProgress>) -> Result<ProgressData> {
        Ok(ProgressData {
            day_index: ctx.accounts.progress.day_index,
            last_distribution_ts: ctx.accounts.progress.last_distribution_ts,
            cumulative_distributed: ctx.accounts.progress.cumulative_distributed,
            carry_over: ctx.accounts.progress.carry_over,
            cursor: ctx.accounts.progress.cursor,
            completed: ctx.accounts.progress.completed,
        })
    }
}

/// Data returned by get_policy instruction
#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct PolicyData {
    pub pool: Pubkey,
    pub quote_mint: Pubkey,
    pub creator_quote_ata: Pubkey,
    pub investor_fee_share_bps: u16,
    pub daily_cap_lamports: Option<u64>,
    pub min_payout_lamports: u64,
    pub dust_threshold_lamports: u64,
    pub page_size: u16,
    pub total_investor_count: u64,
    pub y0: u128,
}

/// Data returned by get_progress instruction
#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct ProgressData {
    pub day_index: u64,
    pub last_distribution_ts: i64,
    pub cumulative_distributed: u128,
    pub carry_over: u64,
    pub cursor: u64,
    pub completed: bool,
}

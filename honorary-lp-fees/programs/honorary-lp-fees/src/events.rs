use anchor_lang::prelude::*;

/// Event emitted when honorary position is successfully initialized
#[event]
pub struct HonoraryPositionInitialized {
    /// The cp-amm pool pubkey
    pub pool: Pubkey,
    /// The honorary position account pubkey
    pub position: Pubkey,
    /// The quote mint pubkey
    pub quote_mint: Pubkey,
    /// Lower tick bound
    pub tick_lower: i32,
    /// Upper tick bound
    pub tick_upper: i32,
    /// Policy PDA pubkey
    pub policy: Pubkey,
    /// Investor fee share in basis points
    pub investor_fee_share_bps: u16,
    /// Total investor count
    pub total_investor_count: u64,
}

/// Event emitted when quote fees are claimed from the honorary position
#[event]
pub struct QuoteFeesClaimed {
    /// Day index for this distribution
    pub day_index: u64,
    /// Amount of quote tokens claimed (lamports)
    pub claimed_quote: u64,
    /// Amount of base tokens claimed (must be 0, else error)
    pub claimed_base: u64,
    /// Timestamp of claim
    pub timestamp: i64,
}

/// Event emitted after processing each page of investor payouts
#[event]
pub struct InvestorPayoutPage {
    /// Day index for this distribution
    pub day_index: u64,
    /// Page number processed
    pub page: u64,
    /// Cursor value before this page
    pub page_start_cursor: u64,
    /// Cursor value after this page
    pub page_end_cursor: u64,
    /// Total amount distributed in this page (lamports)
    pub distributed_amount: u64,
    /// Number of investors paid in this page
    pub investors_paid: u64,
    /// Number of investors skipped due to dust threshold
    pub investors_skipped_dust: u64,
}

/// Event emitted when a day's distribution is completed
#[event]
pub struct CreatorPayoutDayClosed {
    /// Day index for this distribution
    pub day_index: u64,
    /// Total amount distributed to investors for the day (lamports)
    pub cumulative_distributed: u64,
    /// Amount sent to creator as remainder (lamports)
    pub creator_remainder: u64,
    /// Dust carried forward to next day (lamports)
    pub carry_over: u64,
    /// Timestamp of day close
    pub timestamp: i64,
}

/// Event emitted when an investor ATA is created by the program
#[event]
pub struct InvestorAtaCreated {
    /// The investor pubkey
    pub investor: Pubkey,
    /// The created ATA pubkey
    pub ata: Pubkey,
}

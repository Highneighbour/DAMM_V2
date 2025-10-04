use anchor_lang::prelude::*;

/// Policy configuration account (pool-scoped)
///
/// PDA seeds: [b"policy", pool.key().as_ref()]
/// This account stores the immutable configuration for fee distribution
/// for a specific pool's honorary position.
#[account]
pub struct PolicyPda {
    /// The cp-amm pool this policy applies to
    pub pool: Pubkey,
    
    /// The quote mint (fees accrue only in this token)
    pub quote_mint: Pubkey,
    
    /// The creator's quote token ATA (receives remainder)
    pub creator_quote_ata: Pubkey,
    
    /// The vault pubkey (used for position owner PDA derivation)
    pub vault: Pubkey,
    
    /// Honorary position account pubkey
    pub honorary_position: Pubkey,
    
    /// Base investor share in basis points (0-10000)
    /// Actual share is min(this, locked_ratio * 10000)
    pub investor_fee_share_bps: u16,
    
    /// Optional daily cap on investor distributions (quote lamports)
    pub daily_cap_lamports: Option<u64>,
    
    /// Minimum payout per investor to avoid dust (quote lamports)
    pub min_payout_lamports: u64,
    
    /// Dust threshold for carry-over logic (quote lamports)
    pub dust_threshold_lamports: u64,
    
    /// Number of investors to process per page
    pub page_size: u16,
    
    /// Total number of investors
    pub total_investor_count: u64,
    
    /// Total investor allocation at TGE (Y0, for locked ratio calculation)
    pub y0: u128,
    
    /// Bump seed for policy PDA
    pub bump: u8,
}

impl PolicyPda {
    pub const LEN: usize = 8 + // discriminator
        32 + // pool
        32 + // quote_mint
        32 + // creator_quote_ata
        32 + // vault
        32 + // honorary_position
        2 +  // investor_fee_share_bps
        1 + 8 + // daily_cap_lamports (Option<u64>)
        8 +  // min_payout_lamports
        8 +  // dust_threshold_lamports
        2 +  // page_size
        8 +  // total_investor_count
        16 + // y0
        1;   // bump
}

/// Progress tracking account (day-scoped)
///
/// PDA seeds: [b"progress", pool.key().as_ref(), day_index.to_le_bytes()]
/// A new account is created for each day to track distribution state.
#[account]
pub struct ProgressPda {
    /// Day index (computed as floor(timestamp / 86400))
    pub day_index: u64,
    
    /// Timestamp of the first distribution for this day
    pub last_distribution_ts: i64,
    
    /// Cumulative amount distributed to investors this day (quote lamports)
    /// Uses u128 to prevent overflow on large distributions
    pub cumulative_distributed: u128,
    
    /// Dust/remainder carried forward from previous day (quote lamports)
    pub carry_over: u64,
    
    /// Current cursor (number of investors processed so far this day)
    pub cursor: u64,
    
    /// Whether this day's distribution is completed
    pub completed: bool,
    
    /// Bump seed for progress PDA
    pub bump: u8,
}

impl ProgressPda {
    pub const LEN: usize = 8 + // discriminator
        8 +  // day_index
        8 +  // last_distribution_ts
        16 + // cumulative_distributed
        8 +  // carry_over
        8 +  // cursor
        1 +  // completed
        1;   // bump
}

/// Investor entry passed to crank_distribute instruction
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct InvestorEntry {
    /// The investor's wallet pubkey
    pub investor_pubkey: Pubkey,
    
    /// The investor's quote token ATA
    pub investor_quote_ata: Pubkey,
    
    /// The Streamflow stream account for this investor
    pub stream_pubkey: Pubkey,
    
    /// The locked amount for this investor (read from Streamflow)
    /// Caller must provide this value by reading Streamflow state
    pub locked_amount: u64,
}

/// Mock pool state for testing and validation
/// In production, this would be read from the cp-amm program
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct PoolState {
    /// Token A mint
    pub token_a: Pubkey,
    
    /// Token B mint
    pub token_b: Pubkey,
    
    /// Current tick (price indicator)
    pub current_tick: i32,
    
    /// Tick spacing
    pub tick_spacing: u16,
}

/// Mock position state for testing
/// In production, this would be the actual cp-amm position account
#[account]
pub struct MockPosition {
    /// Pool this position belongs to
    pub pool: Pubkey,
    
    /// Position owner
    pub owner: Pubkey,
    
    /// Lower tick
    pub tick_lower: i32,
    
    /// Upper tick
    pub tick_upper: i32,
    
    /// Liquidity amount
    pub liquidity: u128,
    
    /// Accumulated fees in token A (base)
    pub fee_owed_a: u64,
    
    /// Accumulated fees in token B (quote)
    pub fee_owed_b: u64,
    
    /// Bump seed
    pub bump: u8,
}

impl MockPosition {
    pub const LEN: usize = 8 + 32 + 32 + 4 + 4 + 16 + 8 + 8 + 1;
}

/// Mock Streamflow stream account for testing
#[account]
pub struct MockStreamflowStream {
    /// Investor wallet
    pub recipient: Pubkey,
    
    /// Total amount deposited
    pub deposit_amount: u64,
    
    /// Amount withdrawn so far
    pub withdrawn_amount: u64,
    
    /// Stream start time
    pub start_time: i64,
    
    /// Stream end time
    pub end_time: i64,
    
    /// Bump seed
    pub bump: u8,
}

impl MockStreamflowStream {
    pub const LEN: usize = 8 + 32 + 8 + 8 + 8 + 8 + 1;
    
    /// Calculate locked amount at given timestamp
    pub fn locked_amount(&self, now: i64) -> u64 {
        if now <= self.start_time {
            return self.deposit_amount - self.withdrawn_amount;
        }
        if now >= self.end_time {
            return 0;
        }
        
        let elapsed = now - self.start_time;
        let duration = self.end_time - self.start_time;
        let vested = (self.deposit_amount as u128)
            .checked_mul(elapsed as u128)
            .unwrap()
            .checked_div(duration as u128)
            .unwrap() as u64;
        
        let available = vested.saturating_sub(self.withdrawn_amount);
        self.deposit_amount.saturating_sub(available)
    }
}

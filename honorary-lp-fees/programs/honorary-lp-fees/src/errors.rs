use anchor_lang::prelude::*;

/// Error codes for the honorary LP fee distribution program
#[error_code]
pub enum HonoraryLpError {
    /// 0x6000 - Initialization would allow base fees (position config unsafe)
    #[msg("Position configuration would allow base fee accrual - only quote fees permitted")]
    NonQuoteFeeRisk,

    /// 0x6001 - Claim returned base fees (crank abort)
    #[msg("Base fees were claimed - distribution aborted (quote-only required)")]
    BaseFeesNotAllowed,

    /// 0x6002 - First crank in day called too early (24h gate)
    #[msg("Day gate not open - must wait 24h since last distribution")]
    DayGateNotOpen,

    /// 0x6003 - Page cursor invalid or out of bounds
    #[msg("Invalid pagination state - cursor out of bounds or inconsistent")]
    InvalidPagination,

    /// 0x6004 - Streamflow CPI or provided accounts invalid
    #[msg("Missing or invalid Streamflow data - cannot read locked amounts")]
    MissingStreamflowData,

    /// 0x6005 - Treasury lacks required quote amount for transfers
    #[msg("Insufficient treasury balance to complete distribution")]
    InsufficientTreasury,

    /// 0x6006 - Unable to create or access investor ATA
    #[msg("Missing investor ATA and unable to create it")]
    MissingInvestorAta,

    /// 0x6007 - Arithmetic overflow detected
    #[msg("Math overflow in fee calculation")]
    MathOverflow,

    /// 0x6008 - Caller not permitted to perform admin call
    #[msg("Unauthorized - caller lacks permission for this operation")]
    Unauthorized,

    /// 0x6009 - Duplicate initialization attempt
    #[msg("Account already initialized")]
    AlreadyInitialized,

    /// 0x600A - Invalid configuration parameter
    #[msg("Invalid configuration - check parameter bounds")]
    InvalidConfig,

    /// 0x600B - Pool state invalid or current tick unavailable
    #[msg("Pool state invalid - cannot determine current tick")]
    InvalidPoolState,

    /// 0x600C - Token ordering cannot be determined
    #[msg("Cannot determine quote vs base token order from pool")]
    CannotDetermineTokenOrder,

    /// 0x600D - Tick range invalid for quote-only accrual
    #[msg("Tick range invalid - must be entirely above current tick for quote-only")]
    InvalidTickRange,

    /// 0x600E - Day already completed
    #[msg("Day distribution already completed - cannot process more pages")]
    DayAlreadyCompleted,

    /// 0x600F - Page already processed (idempotency check)
    #[msg("Page already processed for this day")]
    PageAlreadyProcessed,

    /// 0x6010 - Invalid investor entry count
    #[msg("Investor entry count exceeds page size or is invalid")]
    InvalidEntryCount,

    /// 0x6011 - Carry over amount exceeds expected bounds
    #[msg("Carry over amount validation failed")]
    InvalidCarryOver,

    /// 0x6012 - Day index mismatch
    #[msg("Day index mismatch - progress account doesn't match computed day")]
    DayIndexMismatch,

    /// 0x6013 - Creator ATA mismatch
    #[msg("Creator quote ATA does not match policy configuration")]
    CreatorAtaMismatch,

    /// 0x6014 - Insufficient locked amount
    #[msg("Locked amount read from Streamflow is invalid or insufficient")]
    InvalidLockedAmount,
}

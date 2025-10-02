/// PDA seed constants - deterministic and documented

/// Seed for the vault-scoped investor fee position owner PDA
pub const VAULT_SEED: &[u8] = b"vault";

/// Seed suffix for investor fee position owner
pub const INVESTOR_FEE_POS_OWNER_SEED: &[u8] = b"investor_fee_pos_owner";

/// Seed for policy PDA (pool-scoped configuration)
pub const POLICY_SEED: &[u8] = b"policy";

/// Seed for progress PDA (day-scoped state)
pub const PROGRESS_SEED: &[u8] = b"progress";

/// Seed for program quote treasury ATA owner PDA
pub const TREASURY_SEED: &[u8] = b"treasury";

/// Number of seconds in 24 hours (day gate period)
pub const SECONDS_PER_DAY: i64 = 86400;

/// Basis points divisor (10000 = 100%)
pub const BPS_DIVISOR: u128 = 10000;

/// Maximum basis points value
pub const MAX_BPS: u16 = 10000;

/// Default page size if not specified
pub const DEFAULT_PAGE_SIZE: u16 = 100;

/// Maximum page size to prevent excessive compute
pub const MAX_PAGE_SIZE: u16 = 500;

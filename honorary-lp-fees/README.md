# Honorary LP Fee Distribution Program

A production-ready Anchor program for managing honorary DAMM v2 LP positions that distribute quote-only fees to investors based on their Streamflow-locked tokens.

## Overview

This program implements a permissionless fee distribution system with the following key features:

- **Quote-Only Fee Accrual**: Honorary LP position validates and enforces that fees accrue ONLY in the quote token. Any base token fees cause immediate failure.
- **PDA-Owned Position**: The honorary position is owned by a program-derived address (PDA), ensuring program control.
- **Streamflow Integration**: Investor eligibility is determined by still-locked tokens in Streamflow streams.
- **24-Hour Crank Gate**: Distribution can only occur once per 24-hour period, with idempotent pagination support.
- **Pro-Rata Distribution**: Investors receive fees proportional to their locked token amounts.
- **Creator Remainder**: After investor distribution, remaining fees go to the creator.
- **Dust & Cap Management**: Handles rounding dust, minimum payouts, and daily caps.
- **Full Pagination**: Supports large investor sets via multi-page processing.

## Architecture

### PDAs (Program Derived Addresses)

All PDAs use deterministic seeds for reproducibility:

#### 1. InvestorFeePositionOwnerPda
- **Purpose**: Owns the honorary LP position in the cp-amm
- **Seeds**: `[b"vault", vault_pubkey, b"investor_fee_pos_owner"]`
- **Bump**: Stored in initialization

#### 2. PolicyPDA
- **Purpose**: Stores pool-scoped configuration
- **Seeds**: `[b"policy", pool_pubkey]`
- **Bump**: Stored in PolicyPda account
- **Data Structure**:
  ```rust
  pub struct PolicyPda {
      pub pool: Pubkey,                       // cp-amm pool
      pub quote_mint: Pubkey,                 // Quote token mint
      pub creator_quote_ata: Pubkey,          // Creator's ATA
      pub vault: Pubkey,                      // Vault reference
      pub honorary_position: Pubkey,          // Position account
      pub investor_fee_share_bps: u16,        // Base investor share (0-10000)
      pub daily_cap_lamports: Option<u64>,    // Optional daily cap
      pub min_payout_lamports: u64,           // Minimum per-investor payout
      pub dust_threshold_lamports: u64,       // Dust threshold
      pub page_size: u16,                     // Investors per page
      pub total_investor_count: u64,          // Total investors
      pub y0: u128,                           // Total allocation at TGE
      pub bump: u8,                           // PDA bump
  }
  ```

#### 3. ProgressPDA
- **Purpose**: Tracks per-day distribution state
- **Seeds**: `[b"progress", pool_pubkey, day_index_u64_le_bytes]`
- **Bump**: Stored in ProgressPda account
- **Data Structure**:
  ```rust
  pub struct ProgressPda {
      pub day_index: u64,                 // floor(timestamp / 86400)
      pub last_distribution_ts: i64,      // First crank timestamp for day
      pub cumulative_distributed: u128,   // Total distributed to investors
      pub carry_over: u64,                // Dust from previous day
      pub cursor: u64,                    // Investors processed so far
      pub completed: bool,                // Day distribution complete
      pub bump: u8,                       // PDA bump
  }
  ```

#### 4. TreasuryAuthority
- **Purpose**: Authority for program's quote token ATA
- **Seeds**: `[b"treasury", pool_pubkey]`
- **Associated ATA**: Program's quote treasury for claimed fees

#### 5. HonoraryPosition
- **Purpose**: The actual LP position in cp-amm (mock for testing)
- **Seeds**: `[b"mock_position", pool_pubkey]` (mock implementation)
- **Owner**: InvestorFeePositionOwnerPda

### State Accounts

| Account | Type | Owner | Purpose |
|---------|------|-------|---------|
| PolicyPda | PDA | Program | Configuration storage |
| ProgressPda | PDA | Program | Daily distribution state |
| HonoraryPosition | PDA | Program | LP position (owned by InvestorFeePositionOwnerPda) |
| ProgramQuoteTreasury | ATA | TreasuryAuthority PDA | Receives claimed fees |

## Instructions

### 1. initialize_honorary_position

Creates and configures the honorary position with quote-only validation.

**Accounts:**
- `payer` (mut, signer): Pays for account creation
- `pool`: cp-amm pool account
- `vault`: Vault reference for PDA derivation
- `quote_mint`: The quote token mint
- `creator_quote_ata`: Creator's quote token ATA
- `policy` (init): PolicyPDA to create
- `investor_fee_position_owner`: PDA that will own position
- `honorary_position` (init): Position account to create
- `system_program`, `token_program`, `rent`

**Parameters:**
```rust
pub fn initialize_honorary_position(
    tick_lower: i32,              // Lower tick bound
    tick_upper: i32,              // Upper tick bound
    investor_fee_share_bps: u16,  // 0-10000 basis points
    daily_cap: Option<u64>,       // Optional cap (lamports)
    min_payout: u64,              // Minimum per-investor (lamports)
    dust_threshold: u64,          // Dust threshold (lamports)
    page_size: u16,               // Investors per page
    total_investor_count: u64,    // Total number of investors
    y0: u128,                     // Total TGE allocation
) -> Result<()>
```

**Quote-Only Validation Algorithm:**

The instruction validates that the tick range will accrue fees ONLY in quote:

1. Read pool state to get `current_tick` and token ordering
2. Determine which token is quote (token_a or token_b)
3. Apply validation logic:
   - **If quote is token_b** (higher token): `tick_lower >= current_tick`
     - Position is entirely above current price → only quote deposited/accrued
   - **If quote is token_a** (lower token): `tick_upper <= current_tick`
     - Position is entirely below current price → only quote deposited/accrued
4. If validation fails, return `Error::NonQuoteFeeRisk`

**Events Emitted:**
- `HonoraryPositionInitialized`

**Failure Modes:**
- Invalid configuration parameters → `InvalidConfig`
- Tick range would allow base fees → `NonQuoteFeeRisk`
- Cannot determine token order → `CannotDetermineTokenOrder`
- Tick range invalid → `InvalidTickRange`

---

### 2. crank_distribute

Permissionless instruction to claim fees and distribute to investors.

**Accounts:**
- `payer` (mut, signer): Pays for ATA creation if needed
- `pool`: cp-amm pool
- `policy`: PolicyPDA (validated)
- `progress` (init_if_needed): ProgressPDA for current day
- `honorary_position` (mut): Position to claim fees from
- `program_quote_treasury` (init_if_needed): Program's treasury ATA
- `treasury_authority`: Treasury authority PDA
- `creator_quote_ata` (mut): Creator's ATA for remainder
- `system_program`, `token_program`, `associated_token_program`, `rent`

**Parameters:**
```rust
pub fn crank_distribute(
    now_ts: i64,                          // Current timestamp
    page: u64,                            // Page number (0-indexed)
    is_final_page: bool,                  // Whether this is last page
    investor_entries: Vec<InvestorEntry>, // Investor data for this page
) -> Result<()>

pub struct InvestorEntry {
    pub investor_pubkey: Pubkey,    // Investor wallet
    pub investor_quote_ata: Pubkey, // Investor's quote ATA
    pub stream_pubkey: Pubkey,      // Streamflow stream account
    pub locked_amount: u64,         // Locked tokens (from Streamflow)
}
```

**Execution Flow:**

1. **Day Gating & Initialization**
   - Compute `day_index = floor(now_ts / 86400)`
   - Load or create ProgressPDA for this day
   - If first page (page=0, cursor=0):
     - Validate 24h gate: `now_ts >= last_distribution_ts + 86400`
     - Set `last_distribution_ts = now_ts`
     - Claim fees from position via CPI

2. **Fee Claiming** (first page only)
   - Call cp-amm to claim fees into `program_quote_treasury`
   - Get `(claimed_base, claimed_quote)`
   - **CRITICAL**: If `claimed_base != 0`, abort with `BaseFeesNotAllowed`
   - Emit `QuoteFeesClaimed` event

3. **Compute Eligibility**
   - Calculate `locked_total = sum(locked_amount)` from entries
   - Calculate `f_locked = locked_total / Y0`
   - Calculate `eligible_investor_share_bps = min(investor_fee_share_bps, floor(f_locked * 10000))`
   - If `locked_total == 0`, `eligible_investor_share_bps = 0`

4. **Compute Investor Fee Amount**
   - `available_for_day = carry_over + treasury_balance` (first page) or `treasury_balance` (later pages)
   - `investor_fee_quote = floor(available_for_day * eligible_investor_share_bps / 10000)`
   - Apply daily cap: `investor_fee_quote = min(investor_fee_quote, daily_cap - cumulative_distributed)`
   - If `investor_fee_quote < min_payout_lamports`, set to 0

5. **Distribute to Investors (Per Page)**
   - For each `InvestorEntry`:
     - Calculate `payout = floor(investor_fee_quote * locked_amount / locked_total)`
     - If `payout < min_payout_lamports`, skip (dust) and increment skip counter
     - Transfer `payout` from `program_quote_treasury` to `investor_quote_ata`
     - If ATA doesn't exist, create it (emit `InvestorAtaCreated`)
     - Accumulate `page_distributed`
   - Update `cursor += entries.len()`
   - Update `cumulative_distributed += page_distributed`
   - Emit `InvestorPayoutPage` event

6. **Day Completion** (if `is_final_page` or `cursor >= total_investor_count`)
   - Calculate `creator_remainder = treasury_balance - page_distributed`
   - Transfer `creator_remainder` to `creator_quote_ata`
   - Calculate `carry_over = investor_fee_quote - cumulative_distributed` (rounding dust)
   - Emit `CreatorPayoutDayClosed` event
   - Set `progress.completed = true`

**Idempotency:**
- Each page is atomic - if it fails, cursor doesn't advance
- Progress tracks cursor position; retrying requires matching cursor to page
- Day completion is final; subsequent cranks return `DayAlreadyCompleted`

**Events Emitted:**
- `QuoteFeesClaimed` (first page only)
- `InvestorPayoutPage` (each page)
- `CreatorPayoutDayClosed` (final page)
- `InvestorAtaCreated` (as needed)

**Failure Modes:**
- Base fees detected → `BaseFeesNotAllowed`
- 24h gate not open → `DayGateNotOpen`
- Invalid pagination → `InvalidPagination`
- Day already completed → `DayAlreadyCompleted`
- Entry count exceeds page size → `InvalidEntryCount`
- Day index mismatch → `DayIndexMismatch`
- Insufficient treasury → `InsufficientTreasury`
- Math overflow → `MathOverflow`

---

### 3. get_policy (View)

Returns the policy configuration.

**Accounts:**
- `policy`: PolicyPDA

**Returns:** `PolicyData` struct

---

### 4. get_progress (View)

Returns progress for a specific day.

**Accounts:**
- `pool`: Pool reference
- `progress`: ProgressPDA for specific day

**Returns:** `ProgressData` struct

## Events

### HonoraryPositionInitialized
```rust
pub struct HonoraryPositionInitialized {
    pub pool: Pubkey,
    pub position: Pubkey,
    pub quote_mint: Pubkey,
    pub tick_lower: i32,
    pub tick_upper: i32,
    pub policy: Pubkey,
    pub investor_fee_share_bps: u16,
    pub total_investor_count: u64,
}
```

### QuoteFeesClaimed
```rust
pub struct QuoteFeesClaimed {
    pub day_index: u64,
    pub claimed_quote: u64,
    pub claimed_base: u64,  // Must be 0
    pub timestamp: i64,
}
```

### InvestorPayoutPage
```rust
pub struct InvestorPayoutPage {
    pub day_index: u64,
    pub page: u64,
    pub page_start_cursor: u64,
    pub page_end_cursor: u64,
    pub distributed_amount: u64,
    pub investors_paid: u64,
    pub investors_skipped_dust: u64,
}
```

### CreatorPayoutDayClosed
```rust
pub struct CreatorPayoutDayClosed {
    pub day_index: u64,
    pub cumulative_distributed: u64,
    pub creator_remainder: u64,
    pub carry_over: u64,
    pub timestamp: i64,
}
```

### InvestorAtaCreated
```rust
pub struct InvestorAtaCreated {
    pub investor: Pubkey,
    pub ata: Pubkey,
}
```

## Error Codes

| Code | Name | Description |
|------|------|-------------|
| 0x6000 | NonQuoteFeeRisk | Position config would allow base fees |
| 0x6001 | BaseFeesNotAllowed | Base fees detected during claim |
| 0x6002 | DayGateNotOpen | 24h gate not satisfied |
| 0x6003 | InvalidPagination | Page cursor invalid |
| 0x6004 | MissingStreamflowData | Cannot read Streamflow data |
| 0x6005 | InsufficientTreasury | Treasury balance too low |
| 0x6006 | MissingInvestorAta | Cannot create investor ATA |
| 0x6007 | MathOverflow | Arithmetic overflow |
| 0x6008 | Unauthorized | Caller not permitted |
| 0x6009 | AlreadyInitialized | Duplicate initialization |
| 0x600A | InvalidConfig | Invalid parameter |
| 0x600B | InvalidPoolState | Pool state unreadable |
| 0x600C | CannotDetermineTokenOrder | Token order unknown |
| 0x600D | InvalidTickRange | Tick range invalid |
| 0x600E | DayAlreadyCompleted | Day finished |
| 0x600F | PageAlreadyProcessed | Page duplicate |
| 0x6010 | InvalidEntryCount | Too many entries |
| 0x6011 | InvalidCarryOver | Carry over validation failed |
| 0x6012 | DayIndexMismatch | Day index doesn't match |
| 0x6013 | CreatorAtaMismatch | Wrong creator ATA |
| 0x6014 | InvalidLockedAmount | Invalid locked amount |

## Integration Guide

### Setup & Build

```bash
# Install dependencies
yarn install

# Build program
anchor build

# Run tests
anchor test
```

### Deployment

```bash
# Deploy to devnet
anchor deploy --provider.cluster devnet

# Update program ID in lib.rs and Anchor.toml
```

### Client Integration (TypeScript)

#### Initialize Honorary Position

```typescript
import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";

const program = anchor.workspace.HonoraryLpFees;

// Derive PDAs
const [policyPda] = PublicKey.findProgramAddressSync(
  [Buffer.from("policy"), poolPubkey.toBuffer()],
  program.programId
);

const [investorFeePositionOwner] = PublicKey.findProgramAddressSync(
  [
    Buffer.from("vault"),
    vaultPubkey.toBuffer(),
    Buffer.from("investor_fee_pos_owner")
  ],
  program.programId
);

const [honoraryPosition] = PublicKey.findProgramAddressSync(
  [Buffer.from("mock_position"), poolPubkey.toBuffer()],
  program.programId
);

// Initialize
await program.methods
  .initializeHonoraryPosition(
    tickLower,
    tickUpper,
    7000, // 70% to investors
    new anchor.BN(1_000_000_000), // 1 SOL cap
    new anchor.BN(1000), // min payout
    new anchor.BN(100), // dust threshold
    100, // page size
    new anchor.BN(500), // total investors
    new anchor.BN("1000000000000") // Y0
  )
  .accounts({
    payer: wallet.publicKey,
    pool: poolPubkey,
    vault: vaultPubkey,
    quoteMint: quoteMintPubkey,
    creatorQuoteAta: creatorAtaPubkey,
    policy: policyPda,
    investorFeePositionOwner,
    honoraryPosition,
    // ... standard programs
  })
  .rpc();
```

#### Run Crank (Permissionless)

```typescript
// Prepare investor entries by reading Streamflow
const investorEntries = await prepareInvestorEntries(
  streamflowProgram,
  investorList,
  page,
  pageSize
);

// Derive progress PDA for current day
const nowTs = Math.floor(Date.now() / 1000);
const dayIndex = Math.floor(nowTs / 86400);

const [progressPda] = PublicKey.findProgramAddressSync(
  [
    Buffer.from("progress"),
    poolPubkey.toBuffer(),
    Buffer.from(new anchor.BN(dayIndex).toArray("le", 8))
  ],
  program.programId
);

const [treasuryAuthority] = PublicKey.findProgramAddressSync(
  [Buffer.from("treasury"), poolPubkey.toBuffer()],
  program.programId
);

const programQuoteTreasury = await anchor.utils.token.associatedAddress({
  mint: quoteMint,
  owner: treasuryAuthority
});

// Execute crank
await program.methods
  .crankDistribute(
    new anchor.BN(nowTs),
    new anchor.BN(page),
    isLastPage,
    investorEntries
  )
  .accounts({
    payer: payer.publicKey,
    pool: poolPubkey,
    policy: policyPda,
    progress: progressPda,
    honoraryPosition,
    programQuoteTreasury,
    treasuryAuthority,
    creatorQuoteAta,
    // ... standard programs
  })
  .rpc();
```

### Streamflow Integration

The program expects caller to provide `locked_amount` for each investor by reading Streamflow accounts off-chain:

```typescript
async function prepareInvestorEntries(
  streamflowProgram: Program,
  investors: InvestorInfo[],
  page: number,
  pageSize: number
): Promise<InvestorEntry[]> {
  const start = page * pageSize;
  const end = Math.min(start + pageSize, investors.length);
  const pageInvestors = investors.slice(start, end);
  
  const entries = [];
  for (const inv of pageInvestors) {
    // Read Streamflow stream account
    const streamAccount = await streamflowProgram.account.stream.fetch(
      inv.streamPubkey
    );
    
    // Calculate locked amount at current time
    const lockedAmount = calculateLocked(
      streamAccount,
      Math.floor(Date.now() / 1000)
    );
    
    entries.push({
      investorPubkey: inv.wallet,
      investorQuoteAta: inv.quoteAta,
      streamPubkey: inv.streamPubkey,
      lockedAmount: new anchor.BN(lockedAmount),
    });
  }
  
  return entries;
}
```

## Testing

The test suite includes:

1. **Quote-only initialization** - Validates tick range enforcement
2. **Base fee rejection** - Confirms invalid configs are rejected
3. **Single page distribution** - Basic crank operation
4. **24h day gate enforcement** - Prevents premature cranks
5. **Multi-page pagination** - Tests resumable pagination
6. **View instructions** - Validates get_policy and get_progress

Run tests:
```bash
anchor test
```

## Security Considerations

1. **Quote-Only Validation**: The preflight validation is CRITICAL. If current_tick or pool state cannot be read, initialization MUST fail.

2. **Base Fee Detection**: Any non-zero base fees during claim cause immediate abort. This is a hard invariant.

3. **24h Gate**: Enforced at the progress account level. Bypassing requires creating a new day's progress account, which requires 24h elapsed.

4. **Pagination Safety**: Cursor tracking prevents duplicate payments. Pages are atomic - failures don't advance cursor.

5. **Math Overflow**: All fee calculations use u128 intermediate values with overflow checks.

6. **PDA Ownership**: All critical accounts are PDAs owned by the program. No external authority can manipulate them.

7. **ATA Creation**: Program creates investor ATAs on-demand, paying rent from payer. This ensures distribution can always complete.

## Production Deployment Checklist

- [ ] Replace mock cp-amm with actual CPI calls
- [ ] Integrate real Streamflow account reading
- [ ] Test on devnet with actual pools
- [ ] Audit tick validation logic with real pool data
- [ ] Configure appropriate page sizes for compute limits
- [ ] Set up off-chain crank automation
- [ ] Monitor events for distribution tracking
- [ ] Implement frontend for policy viewing
- [ ] Document exact cp-amm and Streamflow versions used
- [ ] Security audit by third party

## CPI Integration Notes

### cp-amm Integration

The program requires CPI calls to:
1. **Create Position**: `create_position` instruction (in initialize)
2. **Claim Fees**: `claim_fees` instruction (in crank)

Expected cp-amm accounts:
- Pool state (for reading current_tick, token mints)
- Position account (PDA-owned by InvestorFeePositionOwnerPda)
- Token vaults for the pool

Mock implementation provided for testing. Production deployment requires:
- Import cp-amm program IDL
- Implement CPI wrappers in `cpi/` module
- Pass required cp-amm accounts to instructions

### Streamflow Integration

The program reads Streamflow stream accounts to get `locked_amount`:

Expected Streamflow account structure:
```rust
pub struct Stream {
    pub recipient: Pubkey,
    pub deposit_amount: u64,
    pub withdrawn_amount: u64,
    pub start_time: i64,
    pub end_time: i64,
    // ... other fields
}
```

Locked calculation:
```rust
fn locked_amount(stream: &Stream, now: i64) -> u64 {
    if now <= stream.start_time {
        return stream.deposit_amount - stream.withdrawn_amount;
    }
    if now >= stream.end_time {
        return 0;
    }
    
    let elapsed = now - stream.start_time;
    let duration = stream.end_time - stream.start_time;
    let vested = (stream.deposit_amount * elapsed) / duration;
    let available = vested.saturating_sub(stream.withdrawn_amount);
    
    stream.deposit_amount.saturating_sub(available)
}
```

## License

MIT OR Apache-2.0

## Support

For issues, questions, or contributions, please open an issue in the repository.

---

**Note**: This implementation uses mock interfaces for cp-amm and Streamflow for testing. Production deployment requires integrating actual program CPIs with proper account validation.

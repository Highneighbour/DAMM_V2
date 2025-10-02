# Changelog

All notable design decisions and changes for the Honorary LP Fee Distribution Program.

## [0.1.0] - 2025-10-02

### Added

#### Core Functionality
- **Quote-Only Position Validation**: Implemented deterministic preflight validation that ensures LP positions can only accrue fees in the quote token. Position tick ranges are validated against current pool price.
  - For quote as token_b (higher): `tick_lower >= current_tick`
  - For quote as token_a (lower): `tick_upper <= current_tick`
  - Any configuration that could produce base fees is rejected at initialization

- **PDA Architecture**: All critical accounts use deterministic PDAs:
  - InvestorFeePositionOwnerPda: `[b"vault", vault, b"investor_fee_pos_owner"]`
  - PolicyPDA: `[b"policy", pool]`
  - ProgressPDA: `[b"progress", pool, day_index_le_bytes]`
  - TreasuryAuthority: `[b"treasury", pool]`

- **24-Hour Distribution Gate**: Enforced at ProgressPDA level. First crank of each day must wait 24h from previous day's first crank. Subsequent pages within same day are allowed.

- **Pagination System**: Supports distributing to unlimited investors via multi-page processing:
  - Configurable page size (default 100, max 500)
  - Cursor-based progress tracking
  - Idempotent page execution (safe retries)
  - Atomic page completion

- **Streamflow Integration**: Reads locked token amounts from Streamflow streams to calculate investor eligibility:
  - Dynamic share calculation: `eligible_share = min(config_share, locked_ratio * 100%)`
  - Falls back to 0% investor share when all tokens unlocked
  - Supports linear vesting schedules

- **Fee Distribution Logic**:
  - Pro-rata distribution based on locked amounts
  - Minimum payout threshold to prevent dust
  - Daily caps on investor distributions
  - Carry-over of rounding dust to next day
  - Creator receives all remainder after investor payouts

#### Instructions

1. **initialize_honorary_position**
   - Creates policy configuration
   - Validates quote-only tick range
   - Initializes honorary position (mock for testing)
   - Stores all parameters for distribution

2. **crank_distribute**
   - Permissionless execution (anyone can call)
   - Claims fees from position on first page
   - Validates no base fees present
   - Distributes to investors via pagination
   - Completes day and pays creator on final page

3. **get_policy** (view)
   - Returns configuration without modifying state

4. **get_progress** (view)
   - Returns specific day's distribution state

#### Events

- `HonoraryPositionInitialized`: Emitted on successful initialization
- `QuoteFeesClaimed`: Emitted when fees are claimed (with base/quote amounts)
- `InvestorPayoutPage`: Emitted after each page of distributions
- `CreatorPayoutDayClosed`: Emitted when day completes with creator payout
- `InvestorAtaCreated`: Emitted when program creates an investor's ATA

#### Error Handling

Comprehensive error codes (0x6000-0x6014):
- Deterministic failures for base fee risk
- Clear error messages for all failure modes
- Overflow protection on all arithmetic
- Validation of all inputs and account states

#### Testing

- Unit tests for state validation
- Integration tests with mock cp-amm and Streamflow
- Multi-page pagination scenarios
- Edge cases (zero locked, dust handling, caps)
- Security tests (base fee rejection, day gate enforcement)

### Design Decisions

#### Quote-Only Validation Algorithm

**Decision**: Validate tick range against current pool price rather than attempting to enforce through position parameters.

**Rationale**: 
- cp-amm positions naturally hold only one token when out of range
- Position above current price (tick_lower >= current_tick) holds only higher token (token_b)
- Position below current price (tick_upper <= current_tick) holds only lower token (token_a)
- This is deterministic and doesn't rely on pool price movements after initialization

**Trade-offs**:
- Positions become "inactive" if price moves out of range
- More restrictive than allowing symmetric ranges
- But guarantees zero base token exposure, meeting hard requirement

#### Day Index Calculation

**Decision**: Use `floor(timestamp / 86400)` for day index.

**Rationale**:
- Deterministic across all callers
- Based on Unix epoch (UTC)
- Simple integer division
- 86400 seconds = exactly 24 hours

**Alternative Considered**: Calendar days in specific timezone
- Rejected: Non-deterministic, requires oracle
- Rejected: Timezone complexity

#### Pagination Cursor Model

**Decision**: Cursor tracks total investors processed, not page number.

**Rationale**:
- Supports variable page sizes
- Enables exact resume point tracking
- Simpler validation (`cursor == page * page_size`)
- Natural completion check (`cursor >= total_count`)

**Trade-offs**:
- Caller must track page number separately
- But more flexible for different page sizes

#### Carry-Over Mechanism

**Decision**: Store carry-over in current day's ProgressPDA, apply to next day.

**Rationale**:
- Avoids losing dust to rounding
- Accumulates small amounts over time
- Eventually reaches min_payout threshold
- Fair to investors

**Alternative Considered**: Send dust to creator
- Rejected: Less fair to investors
- Rejected: Violates pro-rata principle

#### Eligible Share Calculation

**Decision**: `eligible_share = min(base_share, (locked_total / Y0) * 100%)`

**Rationale**:
- Reduces investor share as tokens unlock
- At 0% locked, investors get 0%
- At 100% locked, investors get full base_share
- Linear scaling in between
- Creator share increases as unlock progresses

**Example**:
- base_share = 70%, locked = 50% → investors get 50%, creator gets 50%
- base_share = 70%, locked = 100% → investors get 70%, creator gets 30%
- base_share = 70%, locked = 0% → investors get 0%, creator gets 100%

#### Mock Implementations

**Decision**: Provide mock cp-amm and Streamflow for testing.

**Rationale**:
- Enables full test coverage without external dependencies
- Allows testing all edge cases
- Production deployment requires real CPI integration
- Mocks clearly marked with `Mock` prefix

**Production TODO**:
- Replace `MockPosition` with real cp-amm CPI
- Replace `MockStreamflowStream` with real Streamflow account reading
- Validate against actual pool/stream account layouts

#### Math Precision

**Decision**: Use u128 for intermediate calculations, floor division for all splits.

**Rationale**:
- Prevents overflow on large token amounts
- Floor division is deterministic and gas-efficient
- Rounding errors favor creator (captured in carry-over)
- Consistent with DeFi best practices

**Trade-offs**:
- Investors may receive slightly less due to rounding
- But carry-over mechanism returns this over time

#### Daily Cap Design

**Decision**: Cap applies to cumulative investor distribution, not total fees.

**Rationale**:
- Limits exposure to investors
- Creator always receives remainder (uncapped)
- Prevents excessive dilution of creator share
- Respects investor allocation limits

**Alternative Considered**: Cap total distribution
- Rejected: Would cap creator unfairly
- Rejected: Violates remainder-to-creator principle

### Known Limitations

1. **Mock Integration**: cp-amm and Streamflow integrations are mocked for testing. Production requires actual CPI implementations.

2. **No Position Liquidity**: Current implementation creates zero-liquidity positions. If cp-amm requires non-zero liquidity, position creation logic needs updating.

3. **Single Quote Mint**: Each pool supports one quote mint. Multi-token fee splitting not supported.

4. **No Emergency Controls**: No admin override or pause mechanism. Design is intentionally permissionless but limits emergency response.

5. **Compute Limits**: Large page sizes may hit compute limits. Tested up to 500 investors/page; real limits depend on CPI complexity.

6. **No Slippage Protection**: Fee claims don't specify minimum amounts. Market conditions could reduce fees between crank calls.

### Security Audit Recommendations

Before production deployment:

1. **Formal verification** of quote-only validation logic across all possible pool states
2. **Audit** of cp-amm CPI integration for reentrancy and authority checks
3. **Stress testing** of pagination with maximum investor counts
4. **Verification** of overflow protection in fee calculations
5. **Review** of PDA seed uniqueness and collision resistance
6. **Testing** with actual Streamflow and cp-amm programs on devnet
7. **Validation** of day gate enforcement across clock skew scenarios

### Future Enhancements

Potential additions for v0.2.0:

- [ ] Multiple quote mint support
- [ ] Configurable vesting curve types
- [ ] Emergency pause mechanism (with timelock)
- [ ] Off-chain indexer for distribution history
- [ ] Gas optimization for large investor sets
- [ ] Support for non-Streamflow vesting programs
- [ ] Automated testing with real cp-amm/Streamflow programs
- [ ] Frontend dashboard for monitoring

---

## Version History

- **0.1.0** (2025-10-02): Initial implementation with core functionality

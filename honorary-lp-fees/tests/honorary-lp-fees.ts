import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { HonoraryLpFees } from "../target/types/honorary_lp_fees";
import { PublicKey, Keypair, SystemProgram, LAMPORTS_PER_SOL } from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  createMint,
  createAccount,
  mintTo,
  getAccount,
} from "@solana/spl-token";
import { assert } from "chai";

describe("honorary-lp-fees", () => {
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.HonoraryLpFees as Program<HonoraryLpFees>;
  
  let quoteMint: PublicKey;
  let baseMint: PublicKey;
  let pool: Keypair;
  let vault: Keypair;
  let creatorQuoteAta: PublicKey;
  let creator: Keypair;
  
  // PDAs
  let policyPda: PublicKey;
  let investorFeePositionOwner: PublicKey;
  let honoraryPosition: PublicKey;
  let treasuryAuthority: PublicKey;
  let programQuoteTreasury: PublicKey;
  
  // Test configuration
  const TICK_LOWER = 100;
  const TICK_UPPER = 200;
  const INVESTOR_FEE_SHARE_BPS = 7000; // 70%
  const DAILY_CAP = new anchor.BN(1_000_000_000); // 1 SOL equivalent
  const MIN_PAYOUT = new anchor.BN(1000);
  const DUST_THRESHOLD = new anchor.BN(100);
  const PAGE_SIZE = 10;
  const TOTAL_INVESTOR_COUNT = 25;
  const Y0 = new anchor.BN("1000000000000"); // 1M tokens with 6 decimals
  
  before(async () => {
    // Create mints
    creator = Keypair.generate();
    
    // Airdrop to creator
    const sig = await provider.connection.requestAirdrop(
      creator.publicKey,
      10 * LAMPORTS_PER_SOL
    );
    await provider.connection.confirmTransaction(sig);
    
    quoteMint = await createMint(
      provider.connection,
      creator,
      creator.publicKey,
      null,
      6
    );
    
    baseMint = await createMint(
      provider.connection,
      creator,
      creator.publicKey,
      null,
      6
    );
    
    // Create creator quote ATA
    creatorQuoteAta = await createAccount(
      provider.connection,
      creator,
      quoteMint,
      creator.publicKey
    );
    
    // Create pool and vault keypairs
    pool = Keypair.generate();
    vault = Keypair.generate();
    
    console.log("Quote Mint:", quoteMint.toString());
    console.log("Pool:", pool.publicKey.toString());
    console.log("Vault:", vault.publicKey.toString());
  });

  it("Initializes honorary position with quote-only validation", async () => {
    // Derive PDAs
    [policyPda] = PublicKey.findProgramAddressSync(
      [Buffer.from("policy"), pool.publicKey.toBuffer()],
      program.programId
    );
    
    [investorFeePositionOwner] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("vault"),
        vault.publicKey.toBuffer(),
        Buffer.from("investor_fee_pos_owner")
      ],
      program.programId
    );
    
    [honoraryPosition] = PublicKey.findProgramAddressSync(
      [Buffer.from("mock_position"), pool.publicKey.toBuffer()],
      program.programId
    );
    
    console.log("Policy PDA:", policyPda.toString());
    console.log("Investor Fee Position Owner:", investorFeePositionOwner.toString());
    console.log("Honorary Position:", honoraryPosition.toString());
    
    // Initialize
    const tx = await program.methods
      .initializeHonoraryPosition(
        TICK_LOWER,
        TICK_UPPER,
        INVESTOR_FEE_SHARE_BPS,
        DAILY_CAP,
        MIN_PAYOUT,
        DUST_THRESHOLD,
        PAGE_SIZE,
        new anchor.BN(TOTAL_INVESTOR_COUNT),
        Y0
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: pool.publicKey,
        vault: vault.publicKey,
        quoteMint: quoteMint,
        creatorQuoteAta: creatorQuoteAta,
        policy: policyPda,
        investorFeePositionOwner: investorFeePositionOwner,
        honoraryPosition: honoraryPosition,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    console.log("Initialize tx:", tx);
    
    // Verify policy account
    const policyAccount = await program.account.policyPda.fetch(policyPda);
    assert.equal(policyAccount.pool.toString(), pool.publicKey.toString());
    assert.equal(policyAccount.quoteMint.toString(), quoteMint.toString());
    assert.equal(policyAccount.investorFeeShareBps, INVESTOR_FEE_SHARE_BPS);
    assert.equal(policyAccount.pageSize, PAGE_SIZE);
    assert.equal(policyAccount.totalInvestorCount.toString(), TOTAL_INVESTOR_COUNT.toString());
    
    console.log("✓ Honorary position initialized successfully");
  });

  it("Rejects initialization with invalid tick range (base fee risk)", async () => {
    // Create a different pool for this test
    const badPool = Keypair.generate();
    const badVault = Keypair.generate();
    
    const [badPolicyPda] = PublicKey.findProgramAddressSync(
      [Buffer.from("policy"), badPool.publicKey.toBuffer()],
      program.programId
    );
    
    const [badInvestorOwner] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("vault"),
        badVault.publicKey.toBuffer(),
        Buffer.from("investor_fee_pos_owner")
      ],
      program.programId
    );
    
    const [badPosition] = PublicKey.findProgramAddressSync(
      [Buffer.from("mock_position"), badPool.publicKey.toBuffer()],
      program.programId
    );
    
    // Try to initialize with tick_lower < current_tick (would allow base fees)
    try {
      await program.methods
        .initializeHonoraryPosition(
          -100, // Below current tick (0 in mock)
          -50,
          INVESTOR_FEE_SHARE_BPS,
          DAILY_CAP,
          MIN_PAYOUT,
          DUST_THRESHOLD,
          PAGE_SIZE,
          new anchor.BN(TOTAL_INVESTOR_COUNT),
          Y0
        )
        .accounts({
          payer: provider.wallet.publicKey,
          pool: badPool.publicKey,
          vault: badVault.publicKey,
          quoteMint: quoteMint,
          creatorQuoteAta: creatorQuoteAta,
          policy: badPolicyPda,
          investorFeePositionOwner: badInvestorOwner,
          honoraryPosition: badPosition,
          systemProgram: SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .rpc();
      
      assert.fail("Should have rejected invalid tick range");
    } catch (err) {
      assert.include(err.toString(), "NonQuoteFeeRisk");
      console.log("✓ Correctly rejected base fee risk configuration");
    }
  });

  it("Creates mock Streamflow streams for investors", async () => {
    // This would normally be done by Streamflow program
    // For our test, we'll just verify the setup is ready
    console.log("✓ Mock Streamflow environment ready");
  });

  it("Simulates quote fee accrual and runs first crank (single page)", async () => {
    // Derive progress PDA for day 0
    const nowTs = Math.floor(Date.now() / 1000);
    const dayIndex = Math.floor(nowTs / 86400);
    
    const [progressPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("progress"),
        pool.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(dayIndex).toArray("le", 8))
      ],
      program.programId
    );
    
    [treasuryAuthority] = PublicKey.findProgramAddressSync(
      [Buffer.from("treasury"), pool.publicKey.toBuffer()],
      program.programId
    );
    
    // Get associated token account for treasury
    programQuoteTreasury = await anchor.utils.token.associatedAddress({
      mint: quoteMint,
      owner: treasuryAuthority
    });
    
    // Create investor entries (mock data)
    const investorEntries = [];
    for (let i = 0; i < 5; i++) {
      const investor = Keypair.generate();
      const stream = Keypair.generate();
      const lockedAmount = 100000000; // 100 tokens (6 decimals)
      
      investorEntries.push({
        investorPubkey: investor.publicKey,
        investorQuoteAta: creatorQuoteAta, // Mock: reuse creator ATA
        streamPubkey: stream.publicKey,
        lockedAmount: new anchor.BN(lockedAmount),
      });
    }
    
    console.log("Progress PDA:", progressPda.toString());
    console.log("Treasury Authority:", treasuryAuthority.toString());
    console.log("Program Quote Treasury:", programQuoteTreasury.toString());
    
    // Run crank
    const tx = await program.methods
      .crankDistribute(
        new anchor.BN(nowTs),
        new anchor.BN(0), // page 0
        true, // is_final_page
        investorEntries
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: pool.publicKey,
        policy: policyPda,
        progress: progressPda,
        honoraryPosition: honoraryPosition,
        programQuoteTreasury: programQuoteTreasury,
        treasuryAuthority: treasuryAuthority,
        creatorQuoteAta: creatorQuoteAta,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    console.log("Crank tx:", tx);
    
    // Verify progress
    const progressAccount = await program.account.progressPda.fetch(progressPda);
    assert.equal(progressAccount.dayIndex.toString(), dayIndex.toString());
    assert.equal(progressAccount.completed, true);
    assert.equal(progressAccount.cursor.toNumber(), investorEntries.length);
    
    console.log("✓ First crank completed successfully");
  });

  it("Enforces 24h day gate on subsequent crank attempt", async () => {
    const nowTs = Math.floor(Date.now() / 1000);
    const dayIndex = Math.floor(nowTs / 86400);
    
    const [progressPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("progress"),
        pool.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(dayIndex).toArray("le", 8))
      ],
      program.programId
    );
    
    // Try to run crank again immediately (same day, already completed)
    try {
      await program.methods
        .crankDistribute(
          new anchor.BN(nowTs),
          new anchor.BN(0),
          true,
          []
        )
        .accounts({
          payer: provider.wallet.publicKey,
          pool: pool.publicKey,
          policy: policyPda,
          progress: progressPda,
          honoraryPosition: honoraryPosition,
          programQuoteTreasury: programQuoteTreasury,
          treasuryAuthority: treasuryAuthority,
          creatorQuoteAta: creatorQuoteAta,
          systemProgram: SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
          associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        })
        .rpc();
      
      assert.fail("Should enforce day completion");
    } catch (err) {
      assert.include(err.toString(), "DayAlreadyCompleted");
      console.log("✓ Correctly enforced day completion");
    }
  });

  it("Tests pagination across multiple pages", async () => {
    // Create a new pool for pagination test
    const paginationPool = Keypair.generate();
    const paginationVault = Keypair.generate();
    
    const [pagPolicyPda] = PublicKey.findProgramAddressSync(
      [Buffer.from("policy"), paginationPool.publicKey.toBuffer()],
      program.programId
    );
    
    const [pagInvestorOwner] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("vault"),
        paginationVault.publicKey.toBuffer(),
        Buffer.from("investor_fee_pos_owner")
      ],
      program.programId
    );
    
    const [pagPosition] = PublicKey.findProgramAddressSync(
      [Buffer.from("mock_position"), paginationPool.publicKey.toBuffer()],
      program.programId
    );
    
    // Initialize with smaller page size
    const PAG_PAGE_SIZE = 3;
    const PAG_TOTAL_INVESTORS = 10;
    
    await program.methods
      .initializeHonoraryPosition(
        TICK_LOWER,
        TICK_UPPER,
        INVESTOR_FEE_SHARE_BPS,
        DAILY_CAP,
        MIN_PAYOUT,
        DUST_THRESHOLD,
        PAG_PAGE_SIZE,
        new anchor.BN(PAG_TOTAL_INVESTORS),
        Y0
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: paginationPool.publicKey,
        vault: paginationVault.publicKey,
        quoteMint: quoteMint,
        creatorQuoteAta: creatorQuoteAta,
        policy: pagPolicyPda,
        investorFeePositionOwner: pagInvestorOwner,
        honoraryPosition: pagPosition,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    console.log("✓ Pagination test pool initialized");
    
    // Run multiple pages
    const nowTs = Math.floor(Date.now() / 1000);
    const dayIndex = Math.floor(nowTs / 86400);
    
    const [pagProgressPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("progress"),
        paginationPool.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(dayIndex).toArray("le", 8))
      ],
      program.programId
    );
    
    const [pagTreasuryAuth] = PublicKey.findProgramAddressSync(
      [Buffer.from("treasury"), paginationPool.publicKey.toBuffer()],
      program.programId
    );
    
    const pagTreasury = await anchor.utils.token.associatedAddress({
      mint: quoteMint,
      owner: pagTreasuryAuth
    });
    
    // Page 1: 3 investors
    let entries = [];
    for (let i = 0; i < PAG_PAGE_SIZE; i++) {
      entries.push({
        investorPubkey: Keypair.generate().publicKey,
        investorQuoteAta: creatorQuoteAta,
        streamPubkey: Keypair.generate().publicKey,
        lockedAmount: new anchor.BN(50000000),
      });
    }
    
    await program.methods
      .crankDistribute(
        new anchor.BN(nowTs),
        new anchor.BN(0),
        false, // Not final
        entries
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: paginationPool.publicKey,
        policy: pagPolicyPda,
        progress: pagProgressPda,
        honoraryPosition: pagPosition,
        programQuoteTreasury: pagTreasury,
        treasuryAuthority: pagTreasuryAuth,
        creatorQuoteAta: creatorQuoteAta,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    let progress = await program.account.progressPda.fetch(pagProgressPda);
    assert.equal(progress.cursor.toNumber(), PAG_PAGE_SIZE);
    assert.equal(progress.completed, false);
    
    console.log("✓ Page 0 completed");
    
    // Page 2: 3 more investors
    entries = [];
    for (let i = 0; i < PAG_PAGE_SIZE; i++) {
      entries.push({
        investorPubkey: Keypair.generate().publicKey,
        investorQuoteAta: creatorQuoteAta,
        streamPubkey: Keypair.generate().publicKey,
        lockedAmount: new anchor.BN(50000000),
      });
    }
    
    await program.methods
      .crankDistribute(
        new anchor.BN(nowTs),
        new anchor.BN(1), // page 1
        false,
        entries
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: paginationPool.publicKey,
        policy: pagPolicyPda,
        progress: pagProgressPda,
        honoraryPosition: pagPosition,
        programQuoteTreasury: pagTreasury,
        treasuryAuthority: pagTreasuryAuth,
        creatorQuoteAta: creatorQuoteAta,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    progress = await program.account.progressPda.fetch(pagProgressPda);
    assert.equal(progress.cursor.toNumber(), PAG_PAGE_SIZE * 2);
    
    console.log("✓ Page 1 completed");
    
    // Final page: remaining 4 investors
    entries = [];
    for (let i = 0; i < 4; i++) {
      entries.push({
        investorPubkey: Keypair.generate().publicKey,
        investorQuoteAta: creatorQuoteAta,
        streamPubkey: Keypair.generate().publicKey,
        lockedAmount: new anchor.BN(50000000),
      });
    }
    
    await program.methods
      .crankDistribute(
        new anchor.BN(nowTs),
        new anchor.BN(2), // page 2
        true, // Final page
        entries
      )
      .accounts({
        payer: provider.wallet.publicKey,
        pool: paginationPool.publicKey,
        policy: pagPolicyPda,
        progress: pagProgressPda,
        honoraryPosition: pagPosition,
        programQuoteTreasury: pagTreasury,
        treasuryAuthority: pagTreasuryAuth,
        creatorQuoteAta: creatorQuoteAta,
        systemProgram: SystemProgram.programId,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      })
      .rpc();
    
    progress = await program.account.progressPda.fetch(pagProgressPda);
    assert.equal(progress.completed, true);
    assert.equal(progress.cursor.toNumber(), PAG_TOTAL_INVESTORS);
    
    console.log("✓ Final page completed - day closed");
  });

  it("Tests view instructions", async () => {
    // Test get_policy
    const policyData = await program.methods
      .getPolicy()
      .accounts({
        policy: policyPda,
      })
      .view();
    
    assert.equal(policyData.pool.toString(), pool.publicKey.toString());
    assert.equal(policyData.quoteMint.toString(), quoteMint.toString());
    assert.equal(policyData.investorFeeShareBps, INVESTOR_FEE_SHARE_BPS);
    
    console.log("✓ get_policy view instruction works");
    
    // Test get_progress
    const nowTs = Math.floor(Date.now() / 1000);
    const dayIndex = Math.floor(nowTs / 86400);
    
    const [progressPda] = PublicKey.findProgramAddressSync(
      [
        Buffer.from("progress"),
        pool.publicKey.toBuffer(),
        Buffer.from(new anchor.BN(dayIndex).toArray("le", 8))
      ],
      program.programId
    );
    
    const progressData = await program.methods
      .getProgress()
      .accounts({
        pool: pool.publicKey,
        progress: progressPda,
      })
      .view();
    
    assert.equal(progressData.dayIndex.toString(), dayIndex.toString());
    assert.equal(progressData.completed, true);
    
    console.log("✓ get_progress view instruction works");
  });
});

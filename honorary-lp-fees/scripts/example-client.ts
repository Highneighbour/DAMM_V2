/**
 * Example client code for interacting with Honorary LP Fees program
 * 
 * This demonstrates:
 * - Deriving PDAs
 * - Initializing honorary position
 * - Running the distribution crank
 * - Reading policy and progress data
 */

import * as anchor from "@coral-xyz/anchor";
import { Program, AnchorProvider } from "@coral-xyz/anchor";
import { PublicKey, Keypair, Connection, clusterApiUrl } from "@solana/web3.js";
import { HonoraryLpFees } from "../target/types/honorary_lp_fees";

// Configuration
const PROGRAM_ID = new PublicKey("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

/**
 * Derives all PDAs for a given pool
 */
export function derivePDAs(programId: PublicKey, pool: PublicKey, vault: PublicKey) {
  const [policyPda, policyBump] = PublicKey.findProgramAddressSync(
    [Buffer.from("policy"), pool.toBuffer()],
    programId
  );

  const [investorFeePositionOwner, ownerBump] = PublicKey.findProgramAddressSync(
    [
      Buffer.from("vault"),
      vault.toBuffer(),
      Buffer.from("investor_fee_pos_owner"),
    ],
    programId
  );

  const [honoraryPosition, positionBump] = PublicKey.findProgramAddressSync(
    [Buffer.from("mock_position"), pool.toBuffer()],
    programId
  );

  const [treasuryAuthority, treasuryBump] = PublicKey.findProgramAddressSync(
    [Buffer.from("treasury"), pool.toBuffer()],
    programId
  );

  return {
    policyPda,
    policyBump,
    investorFeePositionOwner,
    ownerBump,
    honoraryPosition,
    positionBump,
    treasuryAuthority,
    treasuryBump,
  };
}

/**
 * Derives progress PDA for a specific day
 */
export function deriveProgressPDA(
  programId: PublicKey,
  pool: PublicKey,
  dayIndex: number
): [PublicKey, number] {
  return PublicKey.findProgramAddressSync(
    [
      Buffer.from("progress"),
      pool.toBuffer(),
      Buffer.from(new anchor.BN(dayIndex).toArray("le", 8)),
    ],
    programId
  );
}

/**
 * Computes day index from timestamp
 */
export function computeDayIndex(timestamp: number): number {
  return Math.floor(timestamp / 86400);
}

/**
 * Example: Initialize honorary position
 */
export async function exampleInitialize(
  program: Program<HonoraryLpFees>,
  pool: PublicKey,
  vault: PublicKey,
  quoteMint: PublicKey,
  creatorQuoteAta: PublicKey,
  payer: PublicKey
) {
  const pdas = derivePDAs(program.programId, pool, vault);

  const tx = await program.methods
    .initializeHonoraryPosition(
      100,    // tick_lower
      200,    // tick_upper
      7000,   // 70% to investors
      new anchor.BN(1_000_000_000), // 1 SOL cap
      new anchor.BN(1000),  // min payout
      new anchor.BN(100),   // dust threshold
      100,    // page size
      new anchor.BN(500),   // total investors
      new anchor.BN("1000000000000") // Y0
    )
    .accounts({
      payer,
      pool,
      vault,
      quoteMint,
      creatorQuoteAta,
      policy: pdas.policyPda,
      investorFeePositionOwner: pdas.investorFeePositionOwner,
      honoraryPosition: pdas.honoraryPosition,
    })
    .rpc();

  console.log("Initialized honorary position. TX:", tx);
  return { tx, pdas };
}

/**
 * Example: Run distribution crank for a page
 */
export async function exampleCrankDistribute(
  program: Program<HonoraryLpFees>,
  pool: PublicKey,
  creatorQuoteAta: PublicKey,
  payer: PublicKey,
  page: number,
  isFinalPage: boolean,
  investorEntries: InvestorEntry[]
) {
  const pdas = derivePDAs(program.programId, pool, PublicKey.default);

  const nowTs = Math.floor(Date.now() / 1000);
  const dayIndex = computeDayIndex(nowTs);

  const [progressPda] = deriveProgressPDA(program.programId, pool, dayIndex);

  // Get associated token account for treasury
  const programQuoteTreasury = await anchor.utils.token.associatedAddress({
    mint: (await program.account.policyPda.fetch(pdas.policyPda)).quoteMint,
    owner: pdas.treasuryAuthority,
  });

  const tx = await program.methods
    .crankDistribute(
      new anchor.BN(nowTs),
      new anchor.BN(page),
      isFinalPage,
      investorEntries
    )
    .accounts({
      payer,
      pool,
      policy: pdas.policyPda,
      progress: progressPda,
      honoraryPosition: pdas.honoraryPosition,
      programQuoteTreasury,
      treasuryAuthority: pdas.treasuryAuthority,
      creatorQuoteAta,
    })
    .rpc();

  console.log(`Cranked page ${page}. TX:`, tx);
  return { tx, progressPda };
}

/**
 * Example: Read policy configuration
 */
export async function exampleGetPolicy(
  program: Program<HonoraryLpFees>,
  pool: PublicKey
) {
  const pdas = derivePDAs(program.programId, pool, PublicKey.default);

  const policyData = await program.methods
    .getPolicy()
    .accounts({
      policy: pdas.policyPda,
    })
    .view();

  console.log("Policy configuration:", {
    pool: policyData.pool.toString(),
    quoteMint: policyData.quoteMint.toString(),
    investorShareBps: policyData.investorFeeShareBps,
    pageSize: policyData.pageSize,
    totalInvestors: policyData.totalInvestorCount.toString(),
  });

  return policyData;
}

/**
 * Example: Read progress for a specific day
 */
export async function exampleGetProgress(
  program: Program<HonoraryLpFees>,
  pool: PublicKey,
  dayIndex: number
) {
  const [progressPda] = deriveProgressPDA(program.programId, pool, dayIndex);

  const progressData = await program.methods
    .getProgress()
    .accounts({
      pool,
      progress: progressPda,
    })
    .view();

  console.log(`Progress for day ${dayIndex}:`, {
    lastDistributionTs: new Date(progressData.lastDistributionTs.toNumber() * 1000).toISOString(),
    cumulativeDistributed: progressData.cumulativeDistributed.toString(),
    carryOver: progressData.carryOver.toString(),
    cursor: progressData.cursor.toString(),
    completed: progressData.completed,
  });

  return progressData;
}

/**
 * Helper: Prepare investor entries by reading Streamflow
 * 
 * In production, this would:
 * 1. Read Streamflow stream accounts
 * 2. Calculate locked amounts
 * 3. Format as InvestorEntry objects
 */
export async function prepareInvestorEntries(
  connection: Connection,
  investors: Array<{
    wallet: PublicKey;
    quoteAta: PublicKey;
    streamPubkey: PublicKey;
  }>,
  currentTime: number
): Promise<InvestorEntry[]> {
  const entries: InvestorEntry[] = [];

  for (const investor of investors) {
    // TODO: Read actual Streamflow stream account
    // const streamAccount = await connection.getAccountInfo(investor.streamPubkey);
    // const lockedAmount = parseStreamflowAndCalculateLocked(streamAccount, currentTime);

    // Mock locked amount for example
    const lockedAmount = 100_000_000; // 100 tokens with 6 decimals

    entries.push({
      investorPubkey: investor.wallet,
      investorQuoteAta: investor.quoteAta,
      streamPubkey: investor.streamPubkey,
      lockedAmount: new anchor.BN(lockedAmount),
    });
  }

  return entries;
}

/**
 * Example: Full distribution flow (all pages)
 */
export async function exampleFullDistribution(
  program: Program<HonoraryLpFees>,
  pool: PublicKey,
  creatorQuoteAta: PublicKey,
  payer: PublicKey,
  allInvestors: Array<{
    wallet: PublicKey;
    quoteAta: PublicKey;
    streamPubkey: PublicKey;
  }>
) {
  // Get policy to determine page size
  const policyData = await exampleGetPolicy(program, pool);
  const pageSize = policyData.pageSize;

  const totalPages = Math.ceil(allInvestors.length / pageSize);
  console.log(`Distributing to ${allInvestors.length} investors across ${totalPages} pages`);

  const currentTime = Math.floor(Date.now() / 1000);

  for (let page = 0; page < totalPages; page++) {
    const start = page * pageSize;
    const end = Math.min(start + pageSize, allInvestors.length);
    const pageInvestors = allInvestors.slice(start, end);
    const isFinalPage = page === totalPages - 1;

    console.log(`Processing page ${page} (investors ${start}-${end})...`);

    const investorEntries = await prepareInvestorEntries(
      program.provider.connection,
      pageInvestors,
      currentTime
    );

    await exampleCrankDistribute(
      program,
      pool,
      creatorQuoteAta,
      payer,
      page,
      isFinalPage,
      investorEntries
    );

    // Small delay to avoid rate limits
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }

  console.log("Full distribution complete!");

  // Check final progress
  const dayIndex = computeDayIndex(currentTime);
  await exampleGetProgress(program, pool, dayIndex);
}

// Type definitions
interface InvestorEntry {
  investorPubkey: PublicKey;
  investorQuoteAta: PublicKey;
  streamPubkey: PublicKey;
  lockedAmount: anchor.BN;
}

/**
 * Main example function
 */
async function main() {
  // Setup provider
  const connection = new Connection(clusterApiUrl("devnet"), "confirmed");
  const wallet = anchor.Wallet.local();
  const provider = new AnchorProvider(connection, wallet, {
    commitment: "confirmed",
  });

  // Load program
  const program = anchor.workspace.HonoraryLpFees as Program<HonoraryLpFees>;

  console.log("Honorary LP Fees Client Example");
  console.log("Program ID:", program.programId.toString());
  console.log("Wallet:", wallet.publicKey.toString());

  // Example usage:
  // 1. Initialize (run once)
  // await exampleInitialize(program, pool, vault, quoteMint, creatorAta, wallet.publicKey);

  // 2. Run crank (permissionless, can run daily)
  // await exampleFullDistribution(program, pool, creatorAta, wallet.publicKey, investors);

  // 3. View state
  // await exampleGetPolicy(program, pool);
  // await exampleGetProgress(program, pool, dayIndex);
}

// Uncomment to run
// main().catch(console.error);

export {
  PROGRAM_ID,
  InvestorEntry,
};

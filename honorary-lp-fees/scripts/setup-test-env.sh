#!/bin/bash

# Setup script for local test environment
# This script prepares a local validator with necessary programs

set -e

echo "Setting up Honorary LP Fees test environment..."

# Check if solana-test-validator is available
if ! command -v solana-test-validator &> /dev/null; then
    echo "Error: solana-test-validator not found. Please install Solana CLI tools."
    exit 1
fi

# Check if anchor is available
if ! command -v anchor &> /dev/null; then
    echo "Error: anchor not found. Please install Anchor CLI."
    exit 1
fi

# Build the program
echo "Building program..."
anchor build

# Get program ID
PROGRAM_ID=$(solana address -k target/deploy/honorary_lp_fees-keypair.json)
echo "Program ID: $PROGRAM_ID"

# Update Anchor.toml and lib.rs with program ID if needed
echo "Ensure program ID matches in:"
echo "  - Anchor.toml [programs.localnet]"
echo "  - programs/honorary-lp-fees/src/lib.rs declare_id!()"

echo ""
echo "Test environment setup complete!"
echo ""
echo "To run tests:"
echo "  anchor test"
echo ""
echo "To start local validator manually:"
echo "  solana-test-validator --reset"

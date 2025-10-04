# Contributing to Honorary LP Fees

Thank you for your interest in contributing to the Honorary LP Fee Distribution Program!

## Development Setup

1. **Install Prerequisites**
   ```bash
   # Install Rust
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   
   # Install Solana CLI
   sh -c "$(curl -sSfL https://release.solana.com/stable/install)"
   
   # Install Anchor
   cargo install --git https://github.com/coral-xyz/anchor avm --locked --force
   avm install latest
   avm use latest
   
   # Install Node.js dependencies
   yarn install
   ```

2. **Build the Program**
   ```bash
   anchor build
   ```

3. **Run Tests**
   ```bash
   anchor test
   ```

## Code Style

- Follow Rust standard formatting: `cargo fmt`
- Run clippy before submitting: `cargo clippy -- -D warnings`
- Add comments for complex logic
- Document all public functions and structs
- Use meaningful variable names

## Testing Guidelines

### Required Tests for New Features

1. **Unit Tests**: Test individual functions in isolation
2. **Integration Tests**: Test instruction handlers end-to-end
3. **Edge Cases**: Test boundary conditions, overflows, empty sets
4. **Failure Cases**: Verify expected errors are raised
5. **Security**: Test access controls and validation

### Running Specific Tests

```bash
# Run all tests
anchor test

# Run with logs
anchor test -- --nocapture

# Run specific test file
anchor test tests/honorary-lp-fees.ts
```

## Pull Request Process

1. **Fork the Repository**
   - Create a fork on GitHub
   - Clone your fork locally
   - Add upstream remote: `git remote add upstream <original-repo>`

2. **Create a Feature Branch**
   ```bash
   git checkout -b feature/your-feature-name
   ```

3. **Make Your Changes**
   - Write clean, documented code
   - Add tests for new functionality
   - Ensure all tests pass
   - Update documentation as needed

4. **Commit Your Changes**
   ```bash
   git add .
   git commit -m "feat: add your feature description"
   ```
   
   Use conventional commit format:
   - `feat:` for new features
   - `fix:` for bug fixes
   - `docs:` for documentation
   - `test:` for test additions/changes
   - `refactor:` for code refactoring
   - `chore:` for maintenance tasks

5. **Push and Create PR**
   ```bash
   git push origin feature/your-feature-name
   ```
   - Open PR on GitHub
   - Provide clear description of changes
   - Link any related issues

6. **Code Review**
   - Address reviewer feedback
   - Keep PR focused and concise
   - Ensure CI passes

## Security Considerations

When contributing, pay special attention to:

1. **Overflow Protection**: Use checked arithmetic (`checked_mul`, `checked_add`, etc.)
2. **Account Validation**: Verify all accounts with appropriate constraints
3. **PDA Security**: Ensure PDA seeds are deterministic and documented
4. **Integer Division**: Document rounding behavior (floor, ceil, etc.)
5. **Access Controls**: Verify signers and account ownership
6. **Reentrancy**: Ensure state changes happen after external calls

## Areas for Contribution

### High Priority

- [ ] Real cp-amm CPI integration
- [ ] Real Streamflow account reading
- [ ] Gas optimization for large investor sets
- [ ] Additional test coverage for edge cases
- [ ] Security audit findings remediation

### Medium Priority

- [ ] Frontend dashboard for monitoring
- [ ] Off-chain indexer for distribution history
- [ ] Multi-quote-mint support
- [ ] Alternative vesting curve support
- [ ] Enhanced error messages

### Documentation

- [ ] Integration examples with popular frontends
- [ ] Video tutorials
- [ ] Architecture diagrams
- [ ] API reference documentation
- [ ] Deployment guides for different networks

## Reporting Issues

### Bug Reports

Include:
- Program version
- Solana cluster (localnet, devnet, mainnet)
- Steps to reproduce
- Expected vs actual behavior
- Relevant logs/errors
- Transaction signatures (if applicable)

### Feature Requests

Include:
- Use case description
- Proposed solution
- Alternative approaches considered
- Impact on existing functionality

### Security Vulnerabilities

**DO NOT** open public issues for security vulnerabilities.

Instead, email security reports to: [security contact - to be added]

Include:
- Description of vulnerability
- Steps to reproduce
- Potential impact
- Suggested fix (if any)

## Code of Conduct

- Be respectful and inclusive
- Provide constructive feedback
- Focus on the code, not the person
- Welcome newcomers and help them learn
- Follow the project's technical standards

## Getting Help

- **Discord**: [Link to be added]
- **GitHub Discussions**: Use for questions and ideas
- **Documentation**: Check README and CHANGELOG first

## License

By contributing, you agree that your contributions will be licensed under the same license as the project (MIT OR Apache-2.0).

---

Thank you for contributing! 🚀

# Technical Debt and Known Issues

## Embassy-RP Update Blocked by dfplayer-async

### Issue Description
The embassy-rp crate cannot be updated from version 0.9.0 to 0.10.0 due to version conflicts in the embedded-io-async dependency.

### Root Cause
- **embassy-rp 0.10.0** depends on `embedded-io-async v0.7.0`
- **dfplayer-async 0.5.0** depends on `embedded-io-async v0.6.1`
- This creates a version conflict in the dependency tree

### Current Status
- embassy-rp remains at version 0.9.0
- All other embassy crates have been successfully updated to their latest versions
- Project builds and functions correctly with current versions

### Potential Solutions

#### Option 1: Fork dfplayer-async (Recommended)
1. Fork the dfplayer-async repository into the Supren organization
2. Update the fork to use embedded-io-async v0.7.0
3. Update Cargo.toml to use the local fork: `dfplayer-async = { path = "../dfplayer-async" }`
4. Submit a pull request upstream with the changes

#### Option 2: Wait for Upstream Update
- Monitor dfplayer-async for updates that support embedded-io-async v0.7.0
- This may take time depending on maintainer availability

#### Option 3: Alternative Crate
- Research alternative DFPlayer drivers that support newer embedded-io versions
- Evaluate compatibility and feature parity

### Implementation Notes for Fork
If forking dfplayer-async, the following changes will likely be needed:
- Update `Cargo.toml` dependency: `embedded-io-async = "0.7.0"`
- Update trait imports and implementations to match new embedded-io-async API
- Test compatibility with embassy-rp 0.10.0
- Ensure all DFPlayer functionality remains intact

### Impact
- **Low**: Current functionality works perfectly
- **Medium**: Missing potential performance improvements and bug fixes from embassy-rp 0.10.0
- **Future**: May become blocking if other dependencies require embassy-rp 0.10.0+

### Priority
Medium - Should be addressed within the next few development cycles to prevent future dependency conflicts.

---

*Last updated: April 16, 2026*

#!/bin/bash
set -e

echo "Building UB Provider..."
cargo build --release -p ub-provider

echo "Installing to /usr/local/bin..."
cp target/release/ub-provider /usr/local/bin/ub-provider

echo ""
echo "✓ UB Provider installed!"
echo ""
echo "Get started:"
echo "  1. Generate an API key in the UB Personal dApp (Settings → API Keys)"
echo "  2. ub-provider auth login --did <your-did> --api-key <key>"
echo "  3. ub-provider start"

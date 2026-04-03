#!/usr/bin/env bash
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

echo "Building backend (release)..."
cd "$ROOT"
~/.cargo/bin/cargo build --release

echo "Building frontend..."
cd "$ROOT/frontend"
npm run build

echo ""
echo "Backend binary: $ROOT/target/release/genetic-orbits-backend"
echo "Frontend dist:  $ROOT/frontend/dist/"

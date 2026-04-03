#!/usr/bin/env bash
# Start backend (cargo watch) and frontend (vite dev) in parallel.
# Requires: cargo-watch (`cargo install cargo-watch`)
set -e
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

# Start backend in background
echo "Starting backend..."
cd "$ROOT/backend"
~/.cargo/bin/cargo watch -x run &
BACKEND_PID=$!

# Start frontend
echo "Starting frontend..."
cd "$ROOT/frontend"
npm run dev &
FRONTEND_PID=$!

trap "kill $BACKEND_PID $FRONTEND_PID 2>/dev/null; exit" INT TERM

echo ""
echo "  Backend:  http://localhost:3001"
echo "  Frontend: http://localhost:5173"
echo ""
echo "Press Ctrl+C to stop."
wait

#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
npm ci
npm run build -- --bundles appimage
# Fan helper and permissive sysfs rules are intentionally excluded.

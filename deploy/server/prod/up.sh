#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
[ -s state/service.fks1 ] || { echo "Falta state/service.fks1 firmado por la raíz" >&2; exit 1; }
grep -Eq '^[a-zA-Z0-9_-]+$' state/turnstile-sitekey.txt ||
  { echo "Completa state/turnstile-sitekey.txt" >&2; exit 1; }
for name in FERIMENTY_RESEND_API_KEY FERIMENTY_RESEND_FROM FERIMENTY_TURNSTILE_SECRET FERIMENTY_CLOUD_ROOT_PUBLIC FERIMENTY_CLOUD_SIGNING_KEY; do
  grep -Eq "^${name}=.+" state/backend.env || { echo "Falta $name" >&2; exit 1; }
done
docker compose config -q
docker compose up -d --no-build --wait --wait-timeout 180

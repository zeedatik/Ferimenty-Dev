#!/usr/bin/env bash
set -euo pipefail
install -o mongodb -g mongodb -m 400 /config/mongo-key /run/ferimenty/mongo-key
exec docker-entrypoint.sh mongod --replSet ferimenty-prod --bind_ip_all \
  --keyFile /run/ferimenty/mongo-key --wiredTigerCacheSizeGB 0.5

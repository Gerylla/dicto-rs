#!/usr/bin/env bash
# Trägt deinen GitHub-Namen überall ein, wo noch GITHUB_USER steht.
#   ./scripts/set-github-user.sh deinname
set -euo pipefail
user="${1:?Bitte GitHub-Namen angeben: ./scripts/set-github-user.sh deinname}"
cd "$(dirname "$0")/.."
files=$(grep -rl --exclude-dir=.git --exclude-dir=target --exclude="set-github-user.sh" "GITHUB_USER" . || true)
if [ -z "$files" ]; then echo "Nichts zu tun – GITHUB_USER kommt nirgends mehr vor."; exit 0; fi
for f in $files; do
  sed -i.bak "s/GITHUB_USER/${user}/g" "$f" && rm -f "$f.bak"
  echo "✔ $f"
done

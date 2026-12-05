#!/usr/bin/env bash
# Noxide Browser'i GitHub'a gönderir.
#
# Kullanım:
#   ./push.sh [owner/repo] [branch]
#
# Örnek:
#   ./push.sh Stegizm/Noxide-Browser main
#
# Token şu sırayla okunur:
#   1) GITHUB_TOKEN ortam değişkeni
#   2) proje kökündeki .gh-token dosyası (gitignore'lu, commit edilmez)
set -euo pipefail

REPO="${1:-Stegizm/Noxide-Browser}"
BRANCH="${2:-main}"

here="$(cd "$(dirname "$0")" && pwd)"
cd "$here"

TOKEN="${GITHUB_TOKEN:-}"
if [ -z "$TOKEN" ] && [ -f "$here/.gh-token" ]; then
    TOKEN="$(tr -d '[:space:]' < "$here/.gh-token")"
fi
if [ -z "$TOKEN" ]; then
    echo "HATA: token bulunamadi (.gh-token veya GITHUB_TOKEN)." >&2
    exit 1
fi

if [ ! -d .git ]; then
    git init -q
    git add -A
    git -c user.name="Noxide" -c user.email="noxide@local" commit -qm "Noxide Browser: ilk surum"
fi

if git check-ignore -q .gh-token; then
    :
else
    echo "UYARI: .gh-token .gitignore'da degil; commit etmeyin!" >&2
fi

# Token'i .git/config'e YAZMADAN, tek seferlik kimlik dogrulamayla push et.
git -c credential.helper= \
    push "https://x-access-token:${TOKEN}@github.com/${REPO}.git" "HEAD:${BRANCH}"

echo "Push tamamlandi: https://github.com/${REPO}"
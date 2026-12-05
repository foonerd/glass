#!/bin/bash
# The components the plugin ships but does not build, each from its own GitHub release
# at the version its lock file names (components/<name>.lock), one archive per
# architecture. Nothing is unpacked before it is verified: the release's SHA256SUMS
# against its Ed25519 signature with the evo release key the plugin carries
# (keys/release-signing.pub), each archive against the sums, and each archive's own
# MANIFEST against its signature and its files. Unpacked under
# target/components/<name>/<arch>/, where package.sh looks. The same fetch Outcast
# uses for evotap and evopeg. GH_TOKEN, when set, authenticates the questions
# to GitHub's API that scripts/fetch.sh falls back to.
#
#   scripts/fetch-components.sh                 every component, every architecture
#   scripts/fetch-components.sh outcast-lite    one component
#
# COMPONENTS_ROOT names another tree to unpack under (its target/components/),
# the locks and the key still this tree's: glass-evo's package scripts fetch
# the movie's decoder through this script from the Glass they are built on,
# so the one lock names the version both flavours of a remote carry.
set -euo pipefail
ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
cd "$ROOT"
ARCHES="arm armv7 armv8 x64"
PUB="$ROOT/keys/release-signing.pub"
COMPONENTS_ROOT=${COMPONENTS_ROOT:-$ROOT}

# Every file through the build's one download (scripts/fetch.sh): tried
# again where a connection fails or stalls, and asked for through GitHub's
# API where the release's download address does not deliver. What arrives
# is held to the signed sums below, whichever way it came.
fetch() { # url, file
  bash "$ROOT/scripts/fetch.sh" "$1" "$2" || { echo "fetch-components: $1 did not arrive" >&2; exit 1; }
}

# This machine's openssl must be able to make the check every component is
# held to: an Ed25519 signature over the file as it is, which OpenSSL has
# from 3.0. Tried once, on a key and a text made for it, before the first
# component is fetched, so that a check openssl cannot make is never taken
# for a file that is not signed.
CAN_CHECK=
openssl_checks() {
  [[ -z "$CAN_CHECK" ]] || return 0
  local trial
  trial=$(mktemp -d)
  if printf 'glass\n' > "$trial/text" \
    && openssl genpkey -algorithm ed25519 -out "$trial/key" > /dev/null 2>&1 \
    && openssl pkey -in "$trial/key" -pubout -out "$trial/pub" > /dev/null 2>&1 \
    && openssl pkeyutl -sign -inkey "$trial/key" -rawin -in "$trial/text" -out "$trial/sig" > /dev/null 2>&1 \
    && openssl pkeyutl -verify -pubin -inkey "$trial/pub" -rawin -in "$trial/text" -sigfile "$trial/sig" > /dev/null 2>&1; then
    CAN_CHECK=yes
  fi
  rm -f "$trial/text" "$trial/key" "$trial/pub" "$trial/sig"
  rmdir "$trial" 2> /dev/null || true
  [[ -n "$CAN_CHECK" ]] || {
    echo "fetch-components: this machine's openssl ($(openssl version 2> /dev/null | cut -d' ' -f1-2)) cannot check the signature a component carries (OpenSSL 3.0 and later can); nothing was fetched, and nothing says a component is not signed" >&2
    exit 1
  }
}

one() {
  local lock=$1 name version repository base dir arch top
  name=$(sed -n 's/^NAME=//p' "$lock")
  version=$(sed -n 's/^VERSION=//p' "$lock")
  repository=$(sed -n 's/^REPOSITORY=//p' "$lock")
  [[ -n "$name" && -n "$version" && -n "$repository" ]] || { echo "fetch-components: $lock needs NAME, VERSION and REPOSITORY" >&2; exit 1; }
  base="https://github.com/$repository/releases/download/v$version"
  dir="$COMPONENTS_ROOT/target/components/$name"
  if [[ -f "$dir/VERSION" && "$(cat "$dir/VERSION")" == "$version" ]]; then
    echo "fetch-components: $name $version is here already"
    return 0
  fi
  openssl_checks
  rm -rf "$dir" && mkdir -p "$dir/download"
  echo "fetch-components: $name $version from $base"
  fetch "$base/SHA256SUMS" "$dir/download/SHA256SUMS"
  fetch "$base/SHA256SUMS.sig" "$dir/download/SHA256SUMS.sig"
  openssl pkeyutl -verify -pubin -inkey "$PUB" -rawin -in "$dir/download/SHA256SUMS" -sigfile "$dir/download/SHA256SUMS.sig" > /dev/null \
    || { echo "fetch-components: the SHA256SUMS of $name $version is not signed with the evo release key" >&2; exit 1; }
  for arch in $ARCHES; do
    top="$name-$version-$arch"
    fetch "$base/$top.tar.gz" "$dir/download/$top.tar.gz"
    (cd "$dir/download" && grep -F " $top.tar.gz" SHA256SUMS | sha256sum -c --quiet -) \
      || { echo "fetch-components: $top.tar.gz is not the file the signed sums name" >&2; exit 1; }
    mkdir -p "$dir/$arch"
    tar -C "$dir/$arch" -xzf "$dir/download/$top.tar.gz"
    [[ -f "$dir/$arch/MANIFEST" && -f "$dir/$arch/MANIFEST.sig" ]] || { echo "fetch-components: $top.tar.gz carries no MANIFEST" >&2; exit 1; }
    openssl pkeyutl -verify -pubin -inkey "$PUB" -rawin -in "$dir/$arch/MANIFEST" -sigfile "$dir/$arch/MANIFEST.sig" > /dev/null \
      || { echo "fetch-components: the MANIFEST of $top.tar.gz is not signed with the evo release key" >&2; exit 1; }
    (cd "$dir/$arch" && sha256sum -c --quiet MANIFEST) || { echo "fetch-components: $top.tar.gz does not match its MANIFEST" >&2; exit 1; }
    # The archive's top folder, by its name, so package.sh finds the files without it.
    [[ -d "$dir/$arch/$top" ]] || { echo "fetch-components: $top.tar.gz does not unpack to $top/" >&2; exit 1; }
    echo "  $top: verified, $(grep -c . "$dir/$arch/MANIFEST") files"
  done
  # A Windows build, where the lock names its asset (WINDOWS=windows-x64): a
  # zip, held to the same sums and the same manifest inside it.
  local windows
  windows=$(sed -n 's/^WINDOWS=//p' "$lock")
  if [[ -n "$windows" ]]; then
    top="$name-$version-$windows"
    fetch "$base/$top.zip" "$dir/download/$top.zip"
    (cd "$dir/download" && grep -F " $top.zip" SHA256SUMS | sha256sum -c --quiet -) \
      || { echo "fetch-components: $top.zip is not the file the signed sums name" >&2; exit 1; }
    mkdir -p "$dir/$windows"
    unzip -q -o "$dir/download/$top.zip" -d "$dir/$windows"
    [[ -f "$dir/$windows/MANIFEST" && -f "$dir/$windows/MANIFEST.sig" ]] || { echo "fetch-components: $top.zip carries no MANIFEST" >&2; exit 1; }
    openssl pkeyutl -verify -pubin -inkey "$PUB" -rawin -in "$dir/$windows/MANIFEST" -sigfile "$dir/$windows/MANIFEST.sig" > /dev/null \
      || { echo "fetch-components: the MANIFEST of $top.zip is not signed with the evo release key" >&2; exit 1; }
    (cd "$dir/$windows" && sha256sum -c --quiet MANIFEST) || { echo "fetch-components: $top.zip does not match its MANIFEST" >&2; exit 1; }
    [[ -d "$dir/$windows/$top" ]] || { echo "fetch-components: $top.zip does not unpack to $top/" >&2; exit 1; }
    echo "  $top: verified, $(grep -c . "$dir/$windows/MANIFEST") files"
  fi
  echo "$version" > "$dir/VERSION"
}

if [[ $# -gt 0 ]]; then
  for name in "$@"; do one "components/$name.lock"; done
else
  for lock in components/*.lock; do one "$lock"; done
fi

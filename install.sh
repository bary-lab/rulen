#!/bin/sh
# One-command verified installer for `rulen` (macOS arm64 & Linux x86_64)
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bary-lab/rulen/main/install.sh | sh
#   RULEN_VERSION=v4.4.0 RULEN_INSTALL_DIR=/usr/local/bin sh install.sh
set -eu

REPO="bary-lab/rulen"
INSTALL_DIR="${RULEN_INSTALL_DIR:-$HOME/.local/bin}"

err() {
  printf 'rulen installer error: %s\n' "$1" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"
}

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os:$arch" in
    Darwin:arm64|Darwin:aarch64)
      printf 'macos-arm64'
      ;;
    Linux:x86_64|Linux:amd64)
      printf 'linux-x86_64'
      ;;
    *)
      err "unsupported platform '$os/$arch' (prebuilt archives cover macos-arm64 & linux-x86_64; build from source via 'cargo build --profile release-lite -p rulen-cli')"
      ;;
  esac
}

resolve_tag() {
  if [ -n "${RULEN_VERSION:-}" ]; then
    case "$RULEN_VERSION" in
      v*) printf '%s' "$RULEN_VERSION" ;;
      *)  printf 'v%s' "$RULEN_VERSION" ;;
    esac
    return
  fi
  effective_url="$(curl -fsSL --retry 3 --retry-delay 1 -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")" \
    || err "failed resolving latest release from GitHub"
  tag="${effective_url##*/}"
  case "$tag" in
    v*) printf '%s' "$tag" ;;
    *)  err "unexpected latest release tag resolved: '$tag'" ;;
  esac
}

verify_sha256() {
  file_path="$1"
  expected="$2"
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$file_path" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$file_path" | awk '{print $1}')"
  else
    err "neither sha256sum nor shasum found to verify download integrity"
  fi
  if [ "$actual" != "$expected" ]; then
    err "SHA-256 mismatch! expected=${expected} actual=${actual}"
  fi
}

main() {
  need_cmd curl
  need_cmd tar
  need_cmd awk

  target="$(detect_target)"
  tag="$(resolve_tag)"
  archive="rulen-${tag}-${target}.tar.gz"

  if [ -n "${RULEN_VERSION:-}" ]; then
    base_url="https://github.com/${REPO}/releases/download/${tag}"
  else
    base_url="https://github.com/${REPO}/releases/latest/download"
  fi

  tmpdir="$(mktemp -d)"
  trap 'rm -rf "$tmpdir"' EXIT INT TERM

  printf 'Installing rulen %s (%s)...\n' "$tag" "$target"
  curl -fsSL --retry 3 --retry-delay 1 "${base_url}/${archive}" -o "${tmpdir}/${archive}" \
    || err "failed downloading ${base_url}/${archive}"
  curl -fsSL --retry 3 --retry-delay 1 "${base_url}/SHA256SUMS.txt" -o "${tmpdir}/SHA256SUMS.txt" \
    || err "failed downloading ${base_url}/SHA256SUMS.txt"

  expected="$(awk -v name="$archive" '$2 == name { print $1; exit }' "${tmpdir}/SHA256SUMS.txt")"
  [ -n "$expected" ] || err "checksum entry for '${archive}' not found in SHA256SUMS.txt"
  verify_sha256 "${tmpdir}/${archive}" "$expected"
  printf 'Verified SHA-256 (%s)\n' "$expected"

  tar -xzf "${tmpdir}/${archive}" -C "$tmpdir"
  extracted="${tmpdir}/rulen-${tag}-${target}/rulen"
  [ -f "$extracted" ] || err "expected binary not found inside archive: $extracted"

  mkdir -p "$INSTALL_DIR"
  cp "$extracted" "${INSTALL_DIR}/rulen"
  chmod +x "${INSTALL_DIR}/rulen"

  printf 'Installed to %s/rulen\n' "$INSTALL_DIR"
  "${INSTALL_DIR}/rulen" --version

  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      printf '\nNote: add %s to your PATH:\n  export PATH="%s:$PATH"\n' "$INSTALL_DIR" "$INSTALL_DIR"
      ;;
  esac
}

main "$@"

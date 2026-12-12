#!/usr/bin/env bash
# Build tintfetch release archives with the Rust toolchain on PATH.
#
# With no arguments this builds the host triple. Extra arguments are Cargo
# target triples, or a few legacy goos/goarch names (linux/amd64,
# windows/amd64, darwin/arm64). The selected target's standard library must
# already be installed. Windows archives are zip files; every other target
# is a tar.gz.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

version="${VERSION:-0.3.7}"
version="${version#v}"
dist="${DIST_DIR:-$root/dist}"
mode=build
requested=()

usage() {
	cat <<EOF
Usage: VERSION=${version} $0 [--print-targets | --expect-dist] [target ...]

  (no args)        build the host triple
  target           Cargo triple or legacy goos/goarch (linux/amd64, windows/amd64, ...)
  --print-targets  print archive names, do not build
  --expect-dist    exit 1 if dist/ is missing any selected archive
EOF
}

while [[ $# -gt 0 ]]; do
	case "$1" in
	--print-targets) mode=print ;;
	--expect-dist) mode=expect ;;
	-h | --help)
		usage
		exit 0
		;;
	*)
		requested+=("$1")
		;;
	esac
	shift
done

if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
	echo "rustc and cargo must be on PATH" >&2
	exit 1
fi

host_triple() {
	rustc -vV | sed -n 's/^host: //p'
}

normalize_target() {
	case "$1" in
	linux/amd64) printf '%s\n' x86_64-unknown-linux-gnu ;;
	linux/arm64) printf '%s\n' aarch64-unknown-linux-gnu ;;
	windows/amd64) printf '%s\n' x86_64-pc-windows-gnu ;;
	windows/arm64) printf '%s\n' aarch64-pc-windows-gnullvm ;;
	darwin/amd64) printf '%s\n' x86_64-apple-darwin ;;
	darwin/arm64) printf '%s\n' aarch64-apple-darwin ;;
	*) printf '%s\n' "$1" ;;
	esac
}

archive_label() {
	local triple=$1 os arch
	case "$triple" in
	*-pc-windows-*) os=windows ;;
	*-apple-darwin) os=darwin ;;
	*-unknown-linux-*) os=linux ;;
	*) os=${triple#*-} ;;
	esac
	case "$triple" in
	x86_64-*) arch=amd64 ;;
	aarch64-*) arch=arm64 ;;
	i686-*) arch=386 ;;
	*) arch=${triple%%-*} ;;
	esac
	printf '%s_%s\n' "$os" "$arch"
}

archive_name() {
	local triple=$1 label ext=tar.gz
	label=$(archive_label "$triple")
	[[ "$triple" == *-pc-windows-* ]] && ext=zip
	printf 'tintfetch_%s_%s.%s' "$version" "$label" "$ext"
}

targets=()
if [[ ${#requested[@]} -eq 0 ]]; then
	targets+=("$(host_triple)")
else
	for item in "${requested[@]}"; do
		targets+=("$(normalize_target "$item")")
	done
fi

source_name="tintfetch_${version}_source.tar.gz"

if [[ "$mode" == print || "$mode" == expect ]]; then
	missing=0
	for triple in "${targets[@]}"; do
		name=$(archive_name "$triple")
		if [[ "$mode" == print ]]; then
			printf '%s\n' "$name"
			continue
		fi
		if [[ ! -f "$dist/$name" ]]; then
			echo "missing $name" >&2
			missing=1
		fi
	done
	if [[ "$mode" == print ]]; then
		printf '%s\n' "$source_name"
	elif [[ ! -f "$dist/$source_name" ]]; then
		echo "missing $source_name" >&2
		missing=1
	fi
	exit "$missing"
fi

python3 scripts/check-provenance.py
python3 scripts/generate-arm-ids.py --check

workdir=$(mktemp -d)
trap 'rm -rf "$workdir"' EXIT
rm -rf "$dist"
mkdir -p "$dist"

export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
host=$(host_triple)
built=0

for triple in "${targets[@]}"; do
	binname=tintfetch
	[[ "$triple" == *-pc-windows-* ]] && binname=tintfetch.exe
	stage="$workdir/stage"
	rm -rf "$stage"
	mkdir -p "$stage"

	echo "build $triple"
	VERSION="$version" cargo build --release --locked --offline --target "$triple"
	cp "target/$triple/release/$binname" "$stage/$binname"
	cp "$root/LICENSE" "$root/COPYING" "$root/README.md" "$root/THIRD_PARTY_NOTICES" "$stage/"
	cat >"$stage/SOURCE.txt" <<EOF
Tintfetch ${version}
This executable is distributed under GPL-2.0-or-later with MIT notices.
Complete corresponding source: tintfetch_${version}_source.tar.gz, provided
alongside the executable archives in the same release. Keep that source
available when redistributing these executables in accordance with GPL section 3.
Build and installation instructions are included in the source archive.
Project: https://github.com/ffgan/tintfetch
EOF
	name=$(archive_name "$triple")
	if [[ "$triple" == *-pc-windows-* ]]; then
		python3 - "$dist/$name" "$binname" "$stage" <<'PY'
import os, sys, zipfile
dest, binname, stage = sys.argv[1], sys.argv[2], sys.argv[3]
with zipfile.ZipFile(dest, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    for fn in (binname, "LICENSE", "COPYING", "README.md", "THIRD_PARTY_NOTICES", "SOURCE.txt"):
        zf.write(os.path.join(stage, fn), fn)
PY
	else
		tar -C "$stage" -czf "$dist/$name" "$binname" LICENSE COPYING README.md THIRD_PARTY_NOTICES SOURCE.txt
	fi
	built=$((built + 1))

	if [[ "$triple" == "$host" && "$name" == *.tar.gz ]]; then
		smoke="$workdir/smoke"
		rm -rf "$smoke"
		mkdir -p "$smoke"
		tar -C "$smoke" -xzf "$dist/$name"
		got=$("$smoke/tintfetch" --version | tr -d '\r')
		if [[ "$got" != "tintfetch ${version}" ]]; then
			echo "$triple --version = ${got}, want tintfetch ${version}" >&2
			exit 1
		fi
	fi
done

if [[ "$built" -eq 0 ]]; then
	echo "no targets built" >&2
	exit 1
fi

python3 scripts/create-source-archive.py "$version" "$dist/$source_name"
python3 scripts/check-release-source.py "$dist" "$version"
echo "built ${built} binary archives and corresponding source in ${dist}"

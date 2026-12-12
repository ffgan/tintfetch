#!/bin/sh
set -eu
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM
mkdir -p "$stage/one" "$stage/two"
# Build the same source from different absolute paths, without VCS metadata.
tar --exclude=./.git --exclude=./build --exclude=./target --exclude=./dist -cf "$stage/source.tar" .
tar -xf "$stage/source.tar" -C "$stage/one"
tar -xf "$stage/source.tar" -C "$stage/two"
build() {
	cd "$1"
	RUSTFLAGS="--remap-path-prefix=$PWD=/tintfetch" \
		CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
		make build VERSION=0.3.7-test
}
build "$stage/one"
build "$stage/two"
cmp "$stage/one/build/tintfetch" "$stage/two/build/tintfetch"
echo 'Reproducible binary verified across two source paths'

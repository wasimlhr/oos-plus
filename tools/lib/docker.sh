# Copyright (C) 2026 dekajoule
# SPDX-License-Identifier: GPL-2.0-or-later
# docker.sh - sourced by the scripts that build or test in Docker: the base images, the arm64 check, and the images
# OOS builds on top of them. The functions keep their variables to the oos_ prefix: they run in the caller's shell.
# The caller sources tools/lib/portable.sh first.
#
#   $OOS_ALPINE, $OOS_UBUNTU     the base images, named here only, each with the digest of its index for all
#                                platforms: the tag says which release, the digest which build of it Docker takes
#                                (docs/adr/process/0045; docs/fork/deps.md says how to bump)
#   need_docker_arm64            stop with a hint unless Docker runs and runs arm64 containers; says when buildx is
#                                missing (oos-plus: then the legacy builder, see oos_image)
#   native_arm64_test NAME       report a skipped test on non-arm64 hosts
#   oos_image NAME [PLATFORM]    the image whose Dockerfile comes on stdin (@ALPINE@ and @UBUNTU@ stand for the base
#                                images), built unless it is there, as NAME:<hash of the Dockerfile and PLATFORM>;
#                                prints that tag. An edit of the Dockerfile is a new tag, so it is built again
#   initramfs_image              oos_image of the arm64 image the initramfs is put together in
command -v oos_hash >/dev/null 2>&1 || { echo "tools/lib/docker.sh: source tools/lib/portable.sh first" >&2; exit 1; }
OOS_ALPINE=alpine:3.22@sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f
OOS_UBUNTU=ubuntu:26.04@sha256:d66b366dac61b575bee2aef07e9c26e8070096fbe84a3d4d3eb0da069b5d76db

native_arm64_test() {
	case "$(uname -m)" in
		arm64|aarch64) return 0 ;;
	esac
	echo "SKIP: $1 needs an arm64 host"
	return 1
}

need_docker_buildx() {
	docker buildx version >/dev/null 2>&1 || {
		echo "Docker buildx is unavailable. Install or enable the Docker Buildx plugin and check docker buildx version." >&2
		return 1
	}
}

need_docker_arm64() {
	docker info >/dev/null 2>&1 || {
		echo "Docker is not running (macOS: open -a Docker; Linux: systemctl start docker, and be in the docker group)" >&2
		exit 1
	}
	# oos-plus: without buildx (Ubuntu's docker.io in WSL) oos_image builds with the legacy builder
	need_docker_buildx || echo "oos-plus: building with Docker's legacy builder, its arm64 images checked" >&2
	# on other hosts arm64 containers need QEMU's binfmt
	docker run --rm --platform linux/arm64 "$OOS_ALPINE" true >/dev/null 2>&1 || {
		echo "Docker cannot run arm64 containers. On an x86-64 host, once: docker run --privileged --rm tonistiigi/binfmt --install arm64" >&2
		exit 1
	}
}

oos_image() {
	oos_df=$(sed -e "s|@ALPINE@|$OOS_ALPINE|g" -e "s|@UBUNTU@|$OOS_UBUNTU|g")
	oos_h=$(printf '%s\n%s\n' "${2:-}" "$oos_df" | oos_hash sha256 | cut -c1-12)
	[ -n "$oos_h" ] || { echo "oos_image: no hash of the Dockerfile of $1" >&2; return 1; }
	# the hash first: without one, no Docker command runs at all. oos-plus: without buildx the legacy builder
	oos_buildx=yes
	need_docker_buildx 2>/dev/null || oos_buildx=
	oos_tag="$1:$oos_h"
	if ! docker image inspect "$oos_tag" >/dev/null 2>&1; then
		if [ -n "$oos_buildx" ]; then
			printf '%s\n' "$oos_df" | docker buildx build --load ${2:+--platform "$2"} -t "$oos_tag" - >&2 || return 1
		else
			echo "$oos_tag: no Docker buildx, built with the legacy builder" >&2
			printf '%s\n' "$oos_df" | docker build ${2:+--platform "$2"} -t "$oos_tag" - >&2 || return 1
		fi
	fi
	if [ -z "$oos_buildx" ] && [ "${2:-}" = linux/arm64 ] && [ "$(oos_platform_of "$oos_tag")" != linux/arm64 ]; then
		oos_arm64_again "$oos_tag" "$oos_df" || return 1
	fi
	if [ -n "${2:-}" ]; then
		oos_platform=$(docker image inspect --format '{{.Os}}/{{.Architecture}}' "$oos_tag") || return 1
		if [ "$oos_platform" != "$2" ]; then
			echo "Docker image $oos_tag is $oos_platform, expected $2. Remove it with docker image rm $oos_tag and rebuild." >&2
			return 1
		fi
	fi
	echo "$oos_tag"
}

# oos-plus: Docker's legacy builder (Docker without the buildx plugin, as Ubuntu's docker.io in WSL) ignores
# --platform for a base image it already has and builds an image of the host's architecture without a word; its
# programs would then end up in the image for the scope. So an arm64 image it made is checked, and when it is not arm64
# it is made again with `docker run --platform linux/arm64` and `docker commit` (through QEMU on an x86-64 host), before
# upstream's check of the platform. For that the Dockerfile may hold only FROM and RUN lines (and their continuation
# lines).
oos_platform_of() { docker image inspect --format '{{.Os}}/{{.Architecture}}' "$1" 2>/dev/null || true; }

oos_arm64_again() {
	echo "$1: docker build made a $(oos_platform_of "$1") image, not linux/arm64 (no BuildKit?):" \
		"built again with docker run and commit" >&2
	if printf '%s\n' "$2" | grep -v -E '^(FROM|RUN)[[:space:]]|^[[:space:]]|^$' | grep -q .; then
		echo "$1: the Dockerfile holds more than FROM and RUN lines" >&2
		return 1
	fi
	oos_from=$(printf '%s\n' "$2" | sed -n 's/^FROM[[:space:]][[:space:]]*//p' | head -n 1)
	# the RUN lines, continuation lines kept, joined with && and each in a sub-shell
	oos_cmd=$(printf '%s\n' "$2" | awk '
		/^RUN[[:space:]]/ { sub(/^RUN[[:space:]]+/, ""); printf "%s(", (n++ ? " && " : ""); r = 1 }
		r { if (/\\$/) { print } else { printf "%s)", $0; r = 0 } }')
	docker rmi -f "$1" >/dev/null 2>&1 || true
	oos_c="oos-arm64-image-$$"
	docker rm -f "$oos_c" >/dev/null 2>&1 || true
	if ! docker run --platform linux/arm64 --name "$oos_c" "$oos_from" sh -euc "$oos_cmd" >&2; then
		docker rm -f "$oos_c" >/dev/null 2>&1 || true
		echo "$1: building in an arm64 container failed" >&2
		return 1
	fi
	docker commit "$oos_c" "$1" >/dev/null
	docker rm "$oos_c" >/dev/null
	[ "$(oos_platform_of "$1")" = linux/arm64 ] || { echo "$1: is $(oos_platform_of "$1"), not linux/arm64" >&2; return 1; }
}

initramfs_image() {
	oos_image oos-initramfs linux/arm64 <<'DOCKERFILE'
FROM @UBUNTU@
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      cpio gzip device-tree-compiler && rm -rf /var/lib/apt/lists/*
DOCKERFILE
}

#!/usr/bin/env bash
# Run BRUNO OS build steps inside the Fedora builder container.
#   scripts/builder.sh image          build the builder image
#   scripts/builder.sh run <cmd...>   run a command in the builder (repo mounted at /src)
#   scripts/builder.sh shell          interactive shell
# Optional environment:
#   BRUNO_EXTRA_CA   path to an extra CA bundle (corporate/egress proxies)
#   https_proxy      forwarded to the container when set
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FEDORA_RELEASE="${FEDORA_RELEASE:-$(cat "$ROOT/distribution/FEDORA_RELEASE")}"
IMAGE="${BRUNO_BUILDER_IMAGE:-bruno-os-builder:$FEDORA_RELEASE}"
ENGINE="${CONTAINER_ENGINE:-$(command -v podman || command -v docker)}"

common_args=(--rm --privileged --network host -v "$ROOT:/src" -w /src)
[[ -n "${https_proxy:-}" ]] && common_args+=(-e "https_proxy=$https_proxy" -e "http_proxy=${http_proxy:-$https_proxy}")
if [[ -n "${BRUNO_EXTRA_CA:-}" ]]; then
  common_args+=(-v "$BRUNO_EXTRA_CA:/etc/pki/ca-trust/source/anchors/bruno-extra.crt:ro" -e BRUNO_EXTRA_CA_MOUNTED=1)
fi
# Cargo cache persists between runs.
mkdir -p "$ROOT/.cache/cargo"
common_args+=(-v "$ROOT/.cache/cargo:/root/.cargo/registry")

# shellcheck disable=SC2016  # expanded inside the container
prelude='if [ -n "${BRUNO_EXTRA_CA_MOUNTED:-}" ]; then update-ca-trust; fi; if [ -n "${https_proxy:-}" ] && ! grep -q "^proxy=" /etc/dnf/dnf.conf; then echo "proxy=$https_proxy" >> /etc/dnf/dnf.conf; fi;'

case "${1:-}" in
  image)
    secret=()
    [[ -n "${BRUNO_EXTRA_CA:-}" ]] && secret=(--secret "id=extra_ca,src=$BRUNO_EXTRA_CA")
    build_env=()
    [[ -n "${https_proxy:-}" ]] && build_env=(--build-arg "https_proxy=$https_proxy" --build-arg "http_proxy=${http_proxy:-$https_proxy}")
    DOCKER_BUILDKIT=1 "$ENGINE" build --network host "${secret[@]}" "${build_env[@]}" \
      --build-arg "FEDORA_RELEASE=$FEDORA_RELEASE" -t "$IMAGE" -f "$ROOT/infrastructure/build/Containerfile" "$ROOT"
    ;;
  run)
    shift
    "$ENGINE" run "${common_args[@]}" "$IMAGE" bash -c "$prelude $*"
    ;;
  shell)
    "$ENGINE" run -it "${common_args[@]}" "$IMAGE" bash -c "$prelude exec bash"
    ;;
  *)
    echo "usage: $0 {image|run <cmd>|shell}" >&2; exit 2 ;;
esac

#!/usr/bin/env bash
# Build the image for linux/amd64 and linux/arm64 locally and load it into the local Docker, without push.
#   scripts/image-lokal.sh bauen        build the platforms one after the other, then load one multi-arch image
#                                       (one manifest) as newsletter-rs:abnahme
#   scripts/image-lokal.sh aufraeumen   remove only its own leftovers: images newsletter-rs:abnahme*
#                                       and the own builder newsletter-rs-bau including its build cache
# It builds with its own builder (docker-container) so that its cache can be removed without prune.
# The platforms run one after the other because small Docker VMs are overloaded otherwise; the final
# multi-arch run then comes entirely from the cache. Requires: Docker with the containerd image store
# (multi-arch images locally) and emulation for the foreign architecture.
set -euo pipefail
cd "$(dirname "$0")/.."

ABBILD=${ABBILD:-newsletter-rs:abnahme}
PLATTFORMEN=${PLATTFORMEN:-linux/amd64 linux/arm64}
BUILDER=${BUILDER:-newsletter-rs-bau}

log() { printf '[%s] %s\n' "$(date -u +%H:%M:%S)" "$*"; }

case "${1:-}" in
  bauen)
    if [[ "$(docker info --format '{{json .DriverStatus}}')" != *io.containerd.snapshotter* ]]; then
      echo "Docker ohne containerd-Abbildspeicher: Multi-Arch-Abbilder lassen sich nicht lokal laden" >&2
      exit 1
    fi
    docker buildx inspect "$BUILDER" >/dev/null 2>&1 ||
      docker buildx create --name "$BUILDER" --driver docker-container >/dev/null
    # The builder's first start occasionally fails ("lease does not exist"); a second attempt is enough.
    docker buildx inspect "$BUILDER" --bootstrap >/dev/null 2>&1 ||
      docker buildx inspect "$BUILDER" --bootstrap >/dev/null
    log "Builder $BUILDER, Plattformen: $PLATTFORMEN"
    for p in $PLATTFORMEN; do
      log "Baue $p …"
      docker buildx build --builder "$BUILDER" --platform "$p" -t "$ABBILD-${p#linux/}" --load .
      log "$p fertig: $ABBILD-${p#linux/}"
    done
    log "Multi-Arch-Abbild $ABBILD (aus dem Cache) …"
    docker buildx build --builder "$BUILDER" --platform "${PLATTFORMEN// /,}" -t "$ABBILD" --load .
    for p in $PLATTFORMEN; do
      log "$ABBILD $p: $(docker image inspect --platform "$p" "$ABBILD" --format '{{.Os}}/{{.Architecture}} {{.Id}}')"
    done
    ;;
  aufraeumen)
    for p in $PLATTFORMEN; do docker image rm "$ABBILD-${p#linux/}" >/dev/null 2>&1 || true; done
    docker image rm "$ABBILD" >/dev/null 2>&1 || true
    docker buildx rm "$BUILDER" >/dev/null 2>&1 || true
    log "Entfernt: $ABBILD, $ABBILD-* und Builder $BUILDER"
    ;;
  *)
    echo "Aufruf: scripts/image-lokal.sh bauen|aufraeumen" >&2
    exit 2
    ;;
esac

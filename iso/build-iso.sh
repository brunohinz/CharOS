#!/usr/bin/env bash
# Monta a ISO instaladora do CharOS. Precisa de Linux com podman e sudo.
# Uso: ./iso/build-iso.sh [imagem]   (padrão: ghcr.io/brunohinz/charos:latest)
set -euo pipefail

IMAGE="${1:-ghcr.io/brunohinz/charos:latest}"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/out"
mkdir -p "$OUT"

sed "s|@IMAGE@|$IMAGE|" "$HERE/config.toml" > "$OUT/config.toml"

sudo podman pull "$IMAGE"

# O bootc-image-builder falha com ID=bazzite. A cópia usada só para montar a ISO
# se apresenta como Fedora. O sistema instalado troca para a imagem real (config.toml).
printf 'FROM %s\nRUN sed -i "s/^ID=.*/ID=fedora/" /usr/lib/os-release\n' "$IMAGE" > "$OUT/Containerfile.iso"
sudo podman build -t localhost/charos-iso:latest -f "$OUT/Containerfile.iso" "$OUT"
sudo podman run --rm --privileged --pull=newer \
  --security-opt label=type:unconfined_t \
  -v "$OUT/config.toml:/config.toml:ro" \
  -v "$OUT:/output" \
  -v /var/lib/containers/storage:/var/lib/containers/storage \
  quay.io/centos-bootc/bootc-image-builder:latest \
  --type anaconda-iso --rootfs btrfs --use-librepo=True \
  localhost/charos-iso:latest

sudo mv "$OUT/bootiso/install.iso" "$OUT/charos.iso"
sudo chown "$(id -u):$(id -g)" "$OUT/charos.iso"
echo "pronto: $OUT/charos.iso"

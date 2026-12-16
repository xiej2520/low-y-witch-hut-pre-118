#!/bin/sh
# usage: just/gpu-build.sh -- builds tools/gpu/stagea into target/gpu/ (inside `nix develop .#gpu`).
# GPU_ARCH: the card's gfx target (default gfx1101, RX 7800 XT; `rocminfo | grep gfx` shows it).
set -e
: "${HIP_DEVICE_LIB_PATH:?run inside nix develop .#gpu}"
mkdir -p target/gpu
hipcc --offload-arch="${GPU_ARCH:-gfx1101}" --rocm-device-lib-path="$HIP_DEVICE_LIB_PATH" -O3 -ffp-contract=off \
  tools/gpu/stagea.hip -o target/gpu/stagea
# hipcc links against the system loader path; point the binary at Nix's glibc.
patchelf --set-interpreter "$GLIBC/lib/ld-linux-x86-64.so.2" \
  --set-rpath "$GLIBC/lib:$(patchelf --print-rpath target/gpu/stagea | tr ':' '\n' | grep -v -e '^/lib' -e '^/usr' -e glibc | paste -sd:)" \
  target/gpu/stagea
echo "built target/gpu/stagea"

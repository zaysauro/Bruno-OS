#!/usr/bin/env bash
# Boots the BRUNO OS ISO in QEMU (headless), saves the serial log and periodic
# screenshots, and checks that the live session reaches the desktop.
#   scripts/test-iso.sh [path/to.iso] [bios|uefi] [seconds]
# Uses KVM when /dev/kvm exists, otherwise TCG (slow: allow ~15-25 minutes).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ISO="${1:-$ROOT/out/iso/bruno-os-0.1-x86_64.iso}"
FIRMWARE="${2:-uefi}"
DURATION="${3:-1500}"
OUT="$ROOT/out/test/$FIRMWARE"
rm -rf "$OUT" && mkdir -p "$OUT/shots"
test -f "$ISO" || { echo "ISO not found: $ISO" >&2; exit 1; }

accel=(-accel "tcg,thread=multi" -cpu Nehalem-v2)
[ -w /dev/kvm ] && accel=(-accel kvm -cpu host)
fw=()
if [ "$FIRMWARE" = uefi ]; then
  cp /usr/share/OVMF/OVMF_VARS_4M.fd "$OUT/vars.fd"
  fw=(-drive "if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd"
      -drive "if=pflash,format=raw,file=$OUT/vars.fd")
fi
qemu-img create -f qcow2 "$OUT/disk.qcow2" 40G >/dev/null

qemu-system-x86_64 "${accel[@]}" -machine q35 -smp 4 -m 6144 "${fw[@]}" \
  -cdrom "$ISO" -boot d -drive file="$OUT/disk.qcow2",if=virtio \
  -device virtio-vga -display none -vga none \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
  -serial file:"$OUT/serial.log" -monitor unix:"$OUT/monitor.sock",server,nowait &
QPID=$!
trap 'kill $QPID 2>/dev/null || :' EXIT

for ((t = 30; t <= DURATION; t += 30)); do
  sleep 30
  kill -0 $QPID 2>/dev/null || { echo "QEMU exited early"; break; }
  python3 -c 'import socket,sys,time; s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); s.sendall(("screendump "+sys.argv[2]+"\n").encode()); time.sleep(1)' \
    "$OUT/monitor.sock" "$OUT/shots/t$(printf %04d "$t").ppm" || :
done
for f in "$OUT"/shots/*.ppm; do [ -e "$f" ] && convert "$f" "${f%.ppm}.png" && rm "$f"; done
echo "serial log: $OUT/serial.log"; find "$OUT/shots" -name "*.png" | sort | tail -3
grep -E "Reached target|BRUNO|Started .*sddm|Failed" "$OUT/serial.log" | tail -20 || :

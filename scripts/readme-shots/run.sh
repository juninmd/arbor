#!/usr/bin/env bash
# Retakes the README screenshots with the real app: docs/readme/{en,pt}/*.webp plus the banner.
# usage: sudo scripts/readme-shots/run.sh <arbor binary> [en|pt] [shot name...]
# Needs Linux, root (private mounts hide this machine's own disks), Xvfb, xdotool, ImageMagick, ffmpeg, poppler-utils,
# a Vulkan driver (mesa-vulkan-drivers works without a GPU), node with playwright, and the packages listed in demo.py.
set -euo pipefail
bin=$(realpath "${1:?arbor binary}"); lang=${2:-}; shift; shift || true
here=$(dirname "$(realpath "$0")"); root=$(realpath "$here/../.."); export PYTHONDONTWRITEBYTECODE=1
if [[ -z $lang ]]; then ok=0; for l in en pt; do "$0" "$bin" $l || ok=1; done; exit $ok; fi
base=${XDG_CACHE_HOME:-$HOME/.cache}/arbor-readme-shots/$lang
[[ -d $base ]] || { mkdir -p "$base"; python3 "$here/demo.py" "$lang" "$base/demo"; }
parts=(0/3 1/3 2/3); [[ $# -eq 0 ]] || parts=("$*")
pids=(); xs=(); trap 'kill "${xs[@]}" 2>/dev/null || true' EXIT
for i in "${!parts[@]}"; do
  display=:$((91 + i)); Xvfb "$display" -screen 0 1980x1260x24 >/dev/null 2>&1 & xs+=($!)
  # shellcheck disable=SC2016,SC2086
  unshare -m bash -ec '
    base=$1; display=$2; shift 2; mount --make-rprivate /; mkdir -p /home/demo /media/demo
    mount -t tmpfs none /home/demo; cp -a "$base/demo/." /home/demo/
    mount -t tmpfs none /mnt; mount -t tmpfs none /media/demo; mkdir /media/demo/Backup
    mount -t tmpfs -o size=500m none /media/demo/Backup; cp -a "$base/backup/." /media/demo/Backup/
    sleep 1; exec "$@"
  ' _ "$base" "$display" python3 "$here/shots.py" "$bin" "$lang" "$root/docs/readme/$lang" "$display" ${parts[$i]} & pids+=($!)
done
status=0; for p in "${pids[@]}"; do wait "$p" || status=1; done
[[ $# -ne 0 ]] || node "$here/header.mjs" "$lang"
exit $status

#!/bin/sh
# Runs only inside the selected ZimaOS live installer initramfs.
# Do not start the stock installer if the image backing disk cannot be protected.
PATH=/sbin:/bin:/usr/sbin:/usr/bin
export PATH
stop() {
    printf 'SlothBoot ZimaOS: %s. Restart to return to SlothBoot.\n' "$1" >/dev/console
    while :; do sleep 60; done
}
mount -t devtmpfs devtmpfs /dev || stop "cannot mount devtmpfs"
mount -t proc proc /proc || stop "cannot mount proc"
mount -t sysfs sysfs /sys || stop "cannot mount sysfs"

unset source_uuid iso_name
for arg in $(cat /proc/cmdline); do
    case "$arg" in
        slothboot_source=*) source_uuid=${arg#*=} ;;
        slothboot_iso=*) iso_name=${arg#*=} ;;
    esac
done
case "${source_uuid:-}" in
    [0-9A-F][0-9A-F][0-9A-F][0-9A-F]-[0-9A-F][0-9A-F][0-9A-F][0-9A-F]) ;;
    *) stop "invalid FAT volume identifier" ;;
esac
case "${iso_name:-}" in
    ''|*[!A-Za-z0-9._-]*) stop "invalid ISO name" ;;
esac
i=0
while :; do
    set -- $(blkid -c /dev/null -t "UUID=$source_uuid" -o device 2>/dev/null)
    [ "$#" -le 1 ] || stop "more than one device has the SlothBoot FAT identifier"
    [ "$#" -ne 1 ] || break
    i=$((i + 1))
    [ "$i" -lt 20 ] || stop "SlothBoot FAT volume not found"
    sleep 1
done
source_volume=$1
disk=$(lsblk -spno NAME,TYPE "$source_volume" | awk '$2 == "disk" {print $1}')
[ -b "$source_volume" ] && [ -b "$disk" ] || stop "unable to identify the source disk"
blockdev --setro "$disk" && blockdev --setro "$source_volume" &&
    [ "$(blockdev --getro "$disk")" = 1 ] &&
    [ "$(blockdev --getro "$source_volume")" = 1 ] || stop "unable to protect the source disk"

# Use a directory outside /run: the stock init sequence can remount /run.
mountpoint=/slothboot-source
mkdir -p "$mountpoint" || stop "unable to create source mountpoint"
mount -t vfat -o ro,nosuid,nodev,noexec "$source_volume" "$mountpoint" ||
    stop "unable to mount the source read-only"
iso="$mountpoint/SlothBootISO/$iso_name"
[ -f "$iso" ] || stop "selected ISO not found on the protected drive"
loop=$(losetup -f 2>/dev/null) || stop "no loop device available"
[ -b "$loop" ] && losetup -r "$loop" "$iso" || stop "unable to expose the ISO read-only"
[ "$(blockdev --getro "$loop")" = 1 ] || stop "ISO loop is not read-only"
[ "$(blkid -p -s LABEL -o value "$loop")" = ZIMAOSISO ] || stop "unexpected ZimaOS ISO label"
uuid=$(blkid -p -s UUID -o value "$loop") || stop "ISO identity could not be read"
[ "$uuid" = 2026-04-21-21-05-00-00 ] || stop "unexpected ZimaOS ISO identity"
mkdir -p /dev/disk/by-uuid || stop "unable to prepare installer media link"
ln -s "$loop" "/dev/disk/by-uuid/$uuid" || stop "conflicting ZimaOS installer media"
printf 'SLOTHBOOT_ZIMA_MEDIA_READY: %s on %s (read-only)\n' "$loop" "$disk" >/dev/console
exec /init

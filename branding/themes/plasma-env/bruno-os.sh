# shellcheck shell=sh
# BRUNO OS defaults for Plasma: our settings directory comes first in the XDG
# configuration cascade, so users can still override everything.
case ":${XDG_CONFIG_DIRS:-/etc/xdg}:" in
  *:/usr/share/bruno-os/xdg:*) ;;
  *) export XDG_CONFIG_DIRS="/usr/share/bruno-os/xdg:${XDG_CONFIG_DIRS:-/etc/xdg}" ;;
esac

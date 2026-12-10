#!/bin/sh
# Chromium's first-run preferences: open the new tab page instead of the
# Fedora start page shipped in /etc/chromium/master_preferences. Re-run by an
# RPM trigger whenever chromium is installed or updated.
set -e
f=/etc/chromium/master_preferences
[ -d /etc/chromium ] || exit 0
cat > "$f" <<'JSON'
{
  "homepage": "chrome://newtab",
  "homepage_is_newtabpage": true,
  "distribution": {
     "alternate_shortcut_text": false,
     "oem_bubble": true,
     "chrome_shortcut_icon_index": 0,
     "create_all_shortcuts": true,
     "show_welcome_page": false,
     "system_level": false,
     "verbose_logging": false
  },
  "first_run_tabs": [
     "chrome://newtab"
  ]
}
JSON

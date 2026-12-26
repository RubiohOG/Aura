"""Finder layout for the local Aura disk image. Consumed by dmgbuild."""
import os

app = defines["app"]
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents/Resources/ytm-rs.icns")
background = defines["background"]
window_rect = ((150, 150), (660, 416))
icon_locations = {"Aura.app": (185, 206), "Applications": (475, 206)}
# Let Finder decide how to display .app. SetFile would add FinderInfo to the
# signed bundle, which fails strict verification on the mounted disk image.
icon_size = 108
text_size = 14
format = "UDZO"

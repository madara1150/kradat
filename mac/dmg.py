# The window of the disk image, for dmgbuild: drag the program onto the Applications folder.
import os.path

app = defines["app"]  # noqa: F821
files = [app]
symlinks = {"Applications": "/Applications"}
icon = os.path.join(app, "Contents/Resources/Kradat.icns")
format = "UDZO"
filesystem = "HFS+"
background = os.path.join(defines["here"], "background.png")  # noqa: F821  (background@2x.png beside it is found by itself)
window_rect = ((200, 160), (660, 440))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size = 112
text_size = 13
icon_locations = {"Kradat.app": (180, 205), "Applications": (480, 205)}
# No hide_extensions: it writes Finder information onto the program, which breaks its signature.

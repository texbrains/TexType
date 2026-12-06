# Notices shipped with the program

The packaging folder (`npm run package`) carries this folder as `notices`.

## Qt

The windows use Qt 6.12.1 (The Qt Company Ltd. and other contributors), modules Qt Core, Qt Gui, Qt Widgets and
Qt Svg, with Qt's own translations, under the GNU Lesser General Public License version 3 (`LGPL-3.0.txt`, which
builds on `GPL-3.0.txt`). Qt is linked as separate libraries (the `Qt6*.dll` files and the `plugins` folder beside the
program): you may replace them with your own build of the same Qt version, and you may reverse engineer the program
as far as needed to debug such changes.

The exact source of the Qt libraries shipped: Qt's source archives `qtbase`, `qtsvg`, `qttools` and `qttranslations`
`-everywhere-src-6.12.1.zip` from download.qt.io (their SHA-256 are written in `tools/qt/build-qt.ps1` of TexType's
source), built without changes by that script. On request we provide the archives, the script and any patches to Qt
for at least three years after we last ship this version.

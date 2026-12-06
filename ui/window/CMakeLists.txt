# The windows on Qt Widgets (docs/EDITOR.md): the theme, the shared controls, the icons, the translations and the
# formula field (drawing the engine's view through the app's C interface) as one library; the gallery of every
# control, the standalone editor window, and the tests (QtTest, no screen needed).

find_package(Qt6 6.12 REQUIRED COMPONENTS Core Gui Widgets Svg LinguistTools Test)
qt_standard_project_setup()

qt_add_library(window STATIC
    src/theme/palette.h
    src/theme/roles.h src/theme/roles.cpp
    src/controls/shade.h src/controls/shade.cpp
    src/controls/icons.h src/controls/icons.cpp
    src/controls/button.h src/controls/button.cpp
    src/controls/floating_box.h src/controls/floating_box.cpp
    src/controls/menu_item.h src/controls/menu_item.cpp
    src/texts.h src/texts.cpp
    src/language.h src/language.cpp
    src/formula/paint.h src/formula/paint.cpp
    src/formula/formula_field.h src/formula/formula_field.cpp
    src/formula/formula_rows.h src/formula/formula_rows.cpp
    src/formula/candidates_box.h src/formula/candidates_box.cpp
    src/layout/layout_rules.h src/layout/layout_rules.cpp
    src/layout/module_layout.h src/layout/module_layout.cpp
    src/formula/picture.h src/formula/picture.cpp
    src/editor/popup.h src/editor/popup.cpp
    src/editor/format_controls.h src/editor/format_controls.cpp
    src/editor/size_control.h src/editor/size_control.cpp
    src/editor/symbol_panel.h src/editor/symbol_panel.cpp
    src/editor/matrix_menu.h src/editor/matrix_menu.cpp
    src/source/source_completions.h src/source/source_completions.cpp
    src/source/source_edit.h src/source/source_edit.cpp
    src/source/source_dock.h src/source/source_dock.cpp
    src/editor/editor_window.h src/editor/editor_window.cpp
)
target_link_libraries(window PUBLIC Qt6::Widgets Qt6::Svg app_ffi)

file(GLOB icon_files RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS assets/icons/*.svg)
qt_add_resources(window icons PREFIX /icons BASE assets/icons FILES ${icon_files})
qt_add_translations(window TS_FILES translations/window_zh_CN.ts RESOURCE_PREFIX /i18n)

qt_add_executable(gallery gallery/gallery.cpp)
target_link_libraries(gallery PRIVATE window)
set_target_properties(gallery PROPERTIES WIN32_EXECUTABLE ON)

qt_add_executable(standalone standalone/standalone.cpp)
target_link_libraries(standalone PRIVATE window)
set_target_properties(standalone PROPERTIES WIN32_EXECUTABLE ON)

qt_add_executable(tst_controls tests/tst_controls.cpp)
target_link_libraries(tst_controls PRIVATE window Qt6::Test)
add_test(NAME controls COMMAND tst_controls)
# without a screen, with the system's fonts, and Qt's libraries found where they were built
set_tests_properties(controls PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

qt_add_executable(tst_editor tests/tst_editor.cpp)
target_link_libraries(tst_editor PRIVATE window Qt6::Test)
add_test(NAME editor COMMAND tst_editor)
set_tests_properties(editor PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

qt_add_executable(tst_layout tests/tst_layout.cpp)
target_link_libraries(tst_layout PRIVATE window Qt6::Test)
add_test(NAME layout COMMAND tst_layout)
set_tests_properties(layout PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

qt_add_executable(tst_source tests/tst_source.cpp)
target_link_libraries(tst_source PRIVATE window Qt6::Test)
add_test(NAME source COMMAND tst_source)
set_tests_properties(source PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

qt_add_executable(tst_window tests/tst_window.cpp)
target_link_libraries(tst_window PRIVATE window Qt6::Test)
add_test(NAME window COMMAND tst_window)
set_tests_properties(window PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

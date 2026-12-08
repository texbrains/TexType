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
    src/controls/split_button.h src/controls/split_button.cpp
    src/controls/label.h src/controls/label.cpp
    src/controls/floating_box.h src/controls/floating_box.cpp
    src/controls/window_edges.h src/controls/window_edges.cpp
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
    src/editor/symbol_panel.h src/editor/symbol_panel.cpp
    src/editor/matrix_menu.h src/editor/matrix_menu.cpp
    src/source/source_completions.h src/source/source_completions.cpp
    src/source/source_edit.h src/source/source_edit.cpp
    src/source/source_dock.h src/source/source_dock.cpp
    src/recognition/recognizer.h src/recognition/recognizer.cpp
    src/recognition/capture.h src/recognition/capture.cpp
    src/recognition/recognition_module.h src/recognition/recognition_module.cpp
    src/editor/editor_window.h src/editor/editor_window.cpp
    src/settings/settings_rows.h src/settings/settings_rows.cpp
    src/settings/recognition_page.h src/settings/recognition_page.cpp
    src/settings/addins_page.h src/settings/addins_page.cpp
    src/settings/settings_window.h src/settings/settings_window.cpp
    src/program/program.h src/program/program.cpp
    src/program/hotkey.h src/program/hotkey.cpp
    src/program/test_door.h src/program/test_door.cpp
)
target_link_libraries(window PUBLIC Qt6::Widgets Qt6::Svg app_ffi)

file(GLOB icon_files RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS assets/icons/*.svg)
qt_add_resources(window icons PREFIX /icons BASE assets/icons FILES ${icon_files})
qt_add_resources(window app_icon PREFIX /app BASE assets/app FILES assets/app/icon.ico)
qt_add_translations(window TS_FILES translations/window_zh_CN.ts RESOURCE_PREFIX /i18n)

qt_add_executable(gallery gallery/gallery.cpp)
target_link_libraries(gallery PRIVATE window)
set_target_properties(gallery PROPERTIES WIN32_EXECUTABLE ON)

# the program: its file named after the product, with the program's icon
qt_add_executable(program program/main.cpp $<$<PLATFORM_ID:Windows>:program/program.rc>)
target_link_libraries(program PRIVATE window)
set_target_properties(program PROPERTIES WIN32_EXECUTABLE ON OUTPUT_NAME TexType)

# The packaging folder (`npm run package`: cmake --install into target/package/TexType): the program, the Qt
# libraries, plugins and translations it needs beside it (Qt's deploy script), the C++ runtime, the notices and the
# bundled fonts.
install(TARGETS program RUNTIME DESTINATION .)
# only what the windows use: no touch input (TUIO pulls in Qt Network), network or TLS plugins, no style plugin (the
# program uses Fusion, built in), no Direct3D shader compilers or the runtime's installer (its DLLs are installed below)
qt_generate_deploy_script(TARGET program OUTPUT_SCRIPT program_deploy CONTENT "
qt_deploy_runtime_dependencies(EXECUTABLE $<TARGET_FILE_NAME:program> BIN_DIR .
    DEPLOY_TOOL_OPTIONS --skip-plugin-types generic,networkinformation,tls,styles --no-system-d3d-compiler
    --no-system-dxc-compiler --no-compiler-runtime --no-opengl-sw)
")
install(SCRIPT "${program_deploy}")
# Qt's plugins and translations in their folders beside the program
install(FILES program/qt.conf DESTINATION .)
set(CMAKE_INSTALL_SYSTEM_RUNTIME_DESTINATION .)
include(InstallRequiredSystemLibraries)
install(DIRECTORY notices/ DESTINATION notices)
# the bundled fonts the app draws MathType pictures with and installs (resources/fonts, read beside the program)
install(DIRECTORY ${PROJECT_SOURCE_DIR}/resources/fonts/ DESTINATION resources/fonts PATTERN README.md EXCLUDE)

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

# the main window's recognition and settings, with no recognition models (a test folder for the local data)
qt_add_executable(tst_main tests/tst_main.cpp)
target_link_libraries(tst_main PRIVATE window Qt6::Test)
add_test(NAME main COMMAND tst_main)
set_tests_properties(main PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts;LOCALAPPDATA=${CMAKE_CURRENT_BINARY_DIR}/tst_main_data"
    ENVIRONMENT_MODIFICATION "PATH=path_list_prepend:$<TARGET_FILE_DIR:Qt6::Core>")

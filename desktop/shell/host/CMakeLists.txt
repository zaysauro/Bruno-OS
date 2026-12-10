cmake_minimum_required(VERSION 3.21)
project(bruno-app VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Network)

add_executable(bruno-app main.cpp brunobridge.cpp brunobridge.h)
target_link_libraries(bruno-app PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::QuickControls2 Qt6::Network)
target_compile_definitions(bruno-app PRIVATE
    BRUNO_VERSION="${PROJECT_VERSION}"
    BRUNO_QML_DIR="${CMAKE_INSTALL_PREFIX}/share/bruno-os")
install(TARGETS bruno-app RUNTIME DESTINATION bin)

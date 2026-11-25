# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Rescue app (factory partition): installs a staged Supren update from SD.
# Built and flashed by p4/build.sh together with the Supren app.

cmake_minimum_required(VERSION 3.22)
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
# Only what the rescue app uses, to stay inside its 512 KiB slot.
idf_build_set_property(MINIMAL_BUILD ON)
project(supren_rescue)

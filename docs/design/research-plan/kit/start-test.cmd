@echo off
rem Copyright (c) Preck.Dev
rem
rem This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
rem
rem Starts the browser window for one person of the usability test of docs/design/research-plan.md:
rem on the welcome page, with a new and empty profile folder of that person's number. Put this file
rem in the folder that holds preck-shell.exe and start it there. The page README.md beside this file
rem in the repository says what to do if it does not work.
setlocal
cd /d "%~dp0"
if not exist "preck-shell.exe" (
  echo This file has to be in the folder that holds preck-shell.exe. Move it there and start it again.
  pause
  exit /b 1
)
set "WHO="
set /p "WHO=Number of the person (1 to 10), then Enter: "
if "%WHO%"=="" (
  echo No number was typed. Nothing was started.
  pause
  exit /b 1
)
if exist "test-profiles\P%WHO%" (
  echo The folder test-profiles\P%WHO% is there already. Every person starts with a new one.
  echo Start again with another number, or delete that folder first.
  pause
  exit /b 1
)
start "" "preck-shell.exe" --welcome --profile "test-profiles\P%WHO%"

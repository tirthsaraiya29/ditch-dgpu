@echo off
setlocal EnableExtensions
set "MODE=%~1"
if "%MODE%"=="" set "MODE=debug"
if /I not "%MODE%"=="debug" if /I not "%MODE%"=="release" (
  echo Usage: build.bat [debug^|release]
  exit /b 2
)

set "ROOT=%~dp0"
for %%I in ("%ROOT%") do set "ROOT=%%~fI"
set "GRADLE_VERSION=9.9.4"
if not defined GRADLE_USER_HOME set "GRADLE_USER_HOME=%USERPROFILE%\.gradle"
set "GRADLE_DIR=%GRADLE_USER_HOME%\bootstrap\gradle-%GRADLE_VERSION%"
set "GRADLE=%GRADLE_DIR%\bin\gradle.bat"

where java >nul 2>nul || (echo ERROR: JDK 17 or newer is required. & exit /b 1)
where cargo >nul 2>nul || (echo ERROR: Rust/Cargo is missing. Install rustup from https://rustup.rs/ & exit /b 1)
where powershell >nul 2>nul || (echo ERROR: PowerShell is required to bootstrap Gradle. & exit /b 1)

for /f "tokens=3" %%V in ('java -version 2^>^&1 ^| findstr /i "version"') do set "JAVA_RAW=%%~V"
for /f "tokens=1 delims=." %%V in ("%JAVA_RAW:"=%") do set "JAVA_MAJOR=%%V"
if not defined JAVA_MAJOR (echo ERROR: Could not determine Java version. & exit /b 1)
if %JAVA_MAJOR% LSS 17 (echo ERROR: JDK 17 or newer is required. & exit /b 1)

if defined ANDROID_SDK_ROOT (
  set "SDK=%ANDROID_SDK_ROOT%"
) else if defined ANDROID_HOME (
  set "SDK=%ANDROID_HOME%"
) else (
  if exist "%LOCALAPPDATA%\Android\Sdk" set "SDK=%LOCALAPPDATA%\Android\Sdk"
)
if not defined SDK (echo ERROR: Android SDK not found. Install Android SDK Platform 35 and set ANDROID_HOME or ANDROID_SDK_ROOT. & exit /b 1)
set "SDK_MISSING="
if not exist "%SDK%\platforms\android-35" set "SDK_MISSING=1"
if not exist "%SDK%\build-tools\35.0.0" set "SDK_MISSING=1"
if defined SDK_MISSING (
  if exist "%SDK%\cmdline-tools\latest\bin\sdkmanager.bat" (
    echo Installing Android SDK Platform 35 and Build Tools 35.0.0...
    call "%SDK%\cmdline-tools\latest\bin\sdkmanager.bat" --sdk_root="%SDK%" "platforms;android-35" "build-tools;35.0.0" "platform-tools"
    if errorlevel 1 exit /b 1
  ) else (
    echo ERROR: Android SDK Platform 35 or Build Tools 35.0.0 is missing and sdkmanager was not found.
    exit /b 1
  )
)
set "ANDROID_HOME=%SDK%"
set "ANDROID_SDK_ROOT=%SDK%"

if not exist "%GRADLE%" (
  echo Bootstrapping Gradle %GRADLE_VERSION%...
  if not exist "%GRADLE_USER_HOME%\bootstrap" mkdir "%GRADLE_USER_HOME%\bootstrap"
  powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; $zip=Join-Path $env:TEMP 'ditch-gradle-%GRADLE_VERSION%.zip'; Invoke-WebRequest -Uri 'https://services.gradle.org/distributions/gradle-%GRADLE_VERSION%-bin.zip' -OutFile $zip; Expand-Archive -LiteralPath $zip -DestinationPath '%GRADLE_USER_HOME%\bootstrap' -Force; Remove-Item $zip"
  if errorlevel 1 (echo ERROR: Gradle download or extraction failed. & exit /b 1)
)

cd /d "%ROOT%"
if /I "%MODE%"=="debug" (
  echo Building Rust workspace (debug)...
  cargo build --workspace
  if errorlevel 1 exit /b 1
  echo Building Android application (debug)...
  call "%GRADLE%" --no-daemon --stacktrace :app:assembleDebug
  if errorlevel 1 exit /b 1
  echo.
  echo Build completed successfully.
  echo Rust binaries: %ROOT%\target\debug\
  echo Android APK:   %ROOT%\app\build\outputs\apk\debug\app-debug.apk
  set "INSTALL_BIN=%LOCALAPPDATA%\ditch-dgpu\bin"
  if not exist "%INSTALL_BIN%" mkdir "%INSTALL_BIN%"
  copy /Y "%ROOT%\target\debug\ditch.exe" "%INSTALL_BIN%\" >nul
  copy /Y "%ROOT%\target\debug\ditchd.exe" "%INSTALL_BIN%\" >nul
  copy /Y "%ROOT%\target\debug\ditch-desktop.exe" "%INSTALL_BIN%\" >nul
  powershell -NoProfile -ExecutionPolicy Bypass -Command "$ws=New-Object -ComObject WScript.Shell; $sc=$ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'ditchd.lnk')); $sc.TargetPath='%INSTALL_BIN%\ditchd.exe'; $sc.Arguments='--listen 0.0.0.0:4190'; $sc.WindowStyle=7; $sc.Save()"
) else (
  echo Building Rust workspace (release)...
  cargo build --workspace --release
  if errorlevel 1 exit /b 1
  echo Building Android application (release)...
  call "%GRADLE%" --no-daemon --stacktrace :app:assembleRelease
  if errorlevel 1 exit /b 1
  echo.
  echo Build completed successfully.
  echo Rust binaries: %ROOT%\target\release\
  echo Android APK:   %ROOT%\app\build\outputs\apk\release\app-release-unsigned.apk
  echo NOTE: Release APK is unsigned unless a signing configuration is supplied.
  set "INSTALL_BIN=%LOCALAPPDATA%\ditch-dgpu\bin"
  if not exist "%INSTALL_BIN%" mkdir "%INSTALL_BIN%"
  copy /Y "%ROOT%\target\release\ditch.exe" "%INSTALL_BIN%\" >nul
  copy /Y "%ROOT%\target\release\ditchd.exe" "%INSTALL_BIN%\" >nul
  copy /Y "%ROOT%\target\release\ditch-desktop.exe" "%INSTALL_BIN%\" >nul
  powershell -NoProfile -ExecutionPolicy Bypass -Command "$ws=New-Object -ComObject WScript.Shell; $sc=$ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'ditchd.lnk')); $sc.TargetPath='%INSTALL_BIN%\ditchd.exe'; $sc.Arguments='--listen 0.0.0.0:4190'; $sc.WindowStyle=7; $sc.Save()"
)
endlocal

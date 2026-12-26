@echo off
setlocal EnableExtensions
set "MODE=debug"
set "BUILD_ENGINE=1"
for %%A in (%*) do (
  if /I "%%~A"=="debug" set "MODE=debug"
  if /I "%%~A"=="release" set "MODE=release"
  if /I "%%~A"=="--no-engine" set "BUILD_ENGINE=0"
  if /I not "%%~A"=="debug" if /I not "%%~A"=="release" if /I not "%%~A"=="--no-engine" (
    echo Usage: build.bat [debug^|release] [--no-engine]
    exit /b 2
  )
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
if not defined SDK (echo ERROR: Android SDK not found. Install Android SDK Platform 37.2 and set ANDROID_HOME or ANDROID_SDK_ROOT. & exit /b 1)
set "SDK_MISSING="
if not exist "%SDK%\platforms\android-37.2" set "SDK_MISSING=1"
if not exist "%SDK%\build-tools\35.0.0" set "SDK_MISSING=1"
if defined SDK_MISSING (
  if exist "%SDK%\cmdline-tools\latest\bin\sdkmanager.bat" (
    echo Installing Android SDK Platform 37.2 and Build Tools 35.0.0...
    call "%SDK%\cmdline-tools\latest\bin\sdkmanager.bat" --sdk_root="%SDK%" "platforms;android-37.2" "build-tools;35.0.0" "platform-tools"
    if errorlevel 1 exit /b 1
  ) else (
    echo ERROR: Android SDK Platform 37.2 or Build Tools 35.0.0 is missing and sdkmanager was not found.
    exit /b 1
  )
)
set "ANDROID_HOME=%SDK%"
set "ANDROID_SDK_ROOT=%SDK%"

if not exist "%GRADLE%" (
  echo Bootstrapping Gradle %GRADLE_VERSION%...
  if not exist "%GRADLE_USER_HOME%\bootstrap" mkdir "%GRADLE_USER_HOME%\bootstrap"
  powershell -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; $zip=Join-Path $env:TEMP 'ditch-gradle-%GRADLE_VERSION%.zip'; Invoke-WebRequest -Uri 'https://services.gradle.org/distributions/gradle-%GRADLE_VERSION%-bin.zip' -OutFile $zip; $exp=(Invoke-WebRequest -Uri 'https://services.gradle.org/distributions/gradle-%GRADLE_VERSION%-bin.zip.sha256').Content.Trim(); $act=(Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLower(); if($act -ne $exp.ToLower()){ throw 'Gradle SHA-256 mismatch' }; Expand-Archive -LiteralPath $zip -DestinationPath '%GRADLE_USER_HOME%\bootstrap' -Force; Remove-Item $zip"
  if errorlevel 1 (echo ERROR: Gradle download or extraction failed. & exit /b 1)
)

cd /d "%ROOT%"
if "%BUILD_ENGINE%"=="1" (
  where cmake >nul 2>nul || (echo ERROR: CMake 3.20+ is required for engine build. Pass --no-engine to skip. & exit /b 1)
  set "ENGINE_CMAKE_TYPE=Debug"
  if /I "%MODE%"=="release" set "ENGINE_CMAKE_TYPE=Release"
  set "HAS_VULKAN=OFF"
  if defined VULKAN_SDK set "HAS_VULKAN=ON"
  set "HAS_NEON=OFF"
  if /I "%PROCESSOR_ARCHITECTURE%"=="ARM64" set "HAS_NEON=ON"
  set "BUILD_JOBS=%NUMBER_OF_PROCESSORS%"
  if not defined BUILD_JOBS set "BUILD_JOBS=4"
  echo Probing device: arch=%PROCESSOR_ARCHITECTURE% jobs=%BUILD_JOBS% vulkan=%HAS_VULKAN% neon=%HAS_NEON%
  echo Building C/C++ inference engine (%ENGINE_CMAKE_TYPE%)...
  cmake -S "%ROOT%\engine" -B "%ROOT%\build-engine" -DCMAKE_BUILD_TYPE=%ENGINE_CMAKE_TYPE% -DDITCH_VULKAN=%HAS_VULKAN% -DDITCH_NEON=%HAS_NEON% -DDITCH_NPU=ON -DDITCH_TESTS=ON
  if errorlevel 1 exit /b 1
  cmake --build "%ROOT%\build-engine" --config %ENGINE_CMAKE_TYPE% --parallel %BUILD_JOBS%
  if errorlevel 1 exit /b 1
  ctest --test-dir "%ROOT%\build-engine" -C %ENGINE_CMAKE_TYPE% --output-on-failure
  if errorlevel 1 exit /b 1
)
if /I "%MODE%"=="debug" (
  echo Building Rust workspace (debug)...
  cargo build --workspace
  if errorlevel 1 exit /b 1
  echo Building Android application (debug)...
  call "%GRADLE%" --no-daemon --stacktrace :app:assembleDebug
  if errorlevel 1 exit /b 1
  set "CARGO_OUT=%ROOT%\target\debug"
  set "APK_OUT=%ROOT%\app\build\outputs\apk\debug\app-debug.apk"
) else (
  echo Building Rust workspace (release)...
  cargo build --workspace --release
  if errorlevel 1 exit /b 1
  echo Building Android application (release)...
  call "%GRADLE%" --no-daemon --stacktrace :app:assembleRelease
  if errorlevel 1 exit /b 1
  set "CARGO_OUT=%ROOT%\target\release"
  set "APK_OUT=%ROOT%\app\build\outputs\apk\release\app-release-unsigned.apk"
)
set "INSTALL_BIN=%LOCALAPPDATA%\ditch-dgpu\bin"
set "INSTALL_UI=%LOCALAPPDATA%\ditch-dgpu\ui"
if not exist "%INSTALL_BIN%" mkdir "%INSTALL_BIN%"
if not exist "%INSTALL_UI%" mkdir "%INSTALL_UI%"
copy /Y "%CARGO_OUT%\ditch.exe" "%INSTALL_BIN%\" >nul
copy /Y "%CARGO_OUT%\ditchd.exe" "%INSTALL_BIN%\" >nul
copy /Y "%CARGO_OUT%\ditch-desktop.exe" "%INSTALL_BIN%\" >nul
if "%BUILD_ENGINE%"=="1" (
  if exist "%ROOT%\build-engine\%ENGINE_CMAKE_TYPE%\ditch-infer.exe" (
    copy /Y "%ROOT%\build-engine\%ENGINE_CMAKE_TYPE%\ditch-infer.exe" "%INSTALL_BIN%\" >nul
  ) else if exist "%ROOT%\build-engine\ditch-infer.exe" (
    copy /Y "%ROOT%\build-engine\ditch-infer.exe" "%INSTALL_BIN%\" >nul
  )
)
if exist "%ROOT%\apps\ditch-desktop\ui\package.json" (
  echo Building Desktop web UI...
  pushd "%ROOT%\apps\ditch-desktop\ui"
  where bun >nul 2>nul
  if not errorlevel 1 (
    call bun install --frozen-lockfile && call bun run build
  ) else (
    where npm >nul 2>nul
    if not errorlevel 1 (
      call npm install --no-audit --no-fund && call npm run build
    )
  )
  set "UI_RC=%ERRORLEVEL%"
  popd
  if not "%UI_RC%"=="0" exit /b %UI_RC%
)
if exist "%ROOT%\apps\ditch-desktop\ui\dist" (
  xcopy /E /I /Y "%ROOT%\apps\ditch-desktop\ui\dist\*" "%INSTALL_UI%\" >nul
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "$ws=New-Object -ComObject WScript.Shell; $sc=$ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Startup')) 'ditchd.lnk')); $sc.TargetPath='%INSTALL_BIN%\ditchd.exe'; $sc.Arguments='--listen 127.0.0.1:4190 --static-dir \"%INSTALL_UI%\"'; $sc.WindowStyle=7; $sc.Save()"
echo.
echo Build completed successfully.
echo Rust binaries: %CARGO_OUT%\
echo Android APK:   %APK_OUT%
if /I "%MODE%"=="release" echo NOTE: Release APK is unsigned unless a signing configuration is supplied.
endlocal

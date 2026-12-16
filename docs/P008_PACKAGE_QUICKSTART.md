# Caro Iced 0.2.0 — internal candidate

This is a CI test package, not an installer, signed release or publicly cleared distribution. Real GUI/provider UAT: NOT_RUN. Use only for authorized project testing. Do not redistribute until project and third-party license clearance is complete. DEPENDENCIES.json is metadata, not a complete license/notice bundle.

## Windows x64
Verify the archive SHA-256 against its separate .sha256 file, then extract to a new directory. Launch caro-iced.exe as a normal user. No Rust compiler needed to launch the packaged executable. Windows runtime libraries may be required; missing DLLs or OS warnings must be recorded, not bypassed. No signing or clean-machine Windows dependency closure claim.

PowerShell verification example (replace ARCHIVE.zip with the downloaded filename):
```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\ARCHIVE.zip
Get-Content -LiteralPath .\ARCHIVE.zip.sha256
```

## Linux x64
Built natively on Ubuntu 24.04 GNU/Linux; older distro compatibility is not established. Verify and extract in a new directory with tar, then launch ./caro-iced in an existing graphical X11/Wayland session. Read RUNTIME.txt for the native builder loader/version report; it does not prove clean-system compatibility. No headless GUI claim. Do not run as root.

```bash
sha256sum -c ARCHIVE.tar.gz.sha256
mkdir caro-test
tar -xzf ARCHIVE.tar.gz -C caro-test
cd caro-test
./caro-iced
```

## Play
Default is offline Rust Expert (12 ply maximum, 1700 ms soft budget, one worker). For AI Provider (local), select Ollama or OpenAI-compatible, supply a trusted root server URL and exact model ID; choose HTTP timeout 5/10/25 seconds. HTTP failures fall back to Rust. The package does not include an AI model, server or Python. No authenticated cloud API support. Keep local model servers protected; do not publish unauthenticated endpoints.

## Evidence
BUILD.json identifies exact source, accepted app source, CI run/attempt, dependency lock and binary SHA-256. MANIFEST.json hashes all payload files except itself. Retain archive and external checksum. A successful static package verification is not a runtime or strength test. Report actual launch/interaction results separately (including OS/architecture, missing dependencies, renderer, provider version/model, failures and screenshot/trace where appropriate). Do not include secrets.

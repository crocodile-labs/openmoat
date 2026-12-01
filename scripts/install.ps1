# Install OpenMoat on Windows, then offer to run `openmoat init`.
#
#   irm https://raw.githubusercontent.com/crocodile-labs/openmoat/main/scripts/install.ps1 | iex
#
# What it does, in order (docs/INSTALL.md "Install"):
#   1. Downloads the release's Windows archive and its .sha256 file, and stops
#      unless the archive's SHA-256 matches.
#   2. Puts openmoat.exe and moat.exe in %USERPROFILE%\.cargo\bin (or
#      $env:CARGO_HOME\bin), where the release's own installer puts them.
#   3. Changes your user PATH only if you answer yes. Without a person at the
#      console it changes nothing and prints the line to run yourself.
#   4. Asks whether to run `openmoat init` now (Enter is yes). `init` asks again,
#      per agent, before it changes anything, and `openmoat uninstall` undoes it.
#
# Environment:
#   $env:OPENMOAT_VERSION = "0.30.0"   install that release instead of the latest
#   $env:OPENMOAT_NO_INIT = "1"        do not offer to run `openmoat init`
#   $env:OPENMOAT_NO_MODIFY_PATH = "1" do not offer to change PATH
#
# Windows PowerShell 5.1 or PowerShell 7. Needs no administrator rights.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

function Install-OpenMoat {
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'OpenMoat has a 64-bit Windows build only.'
    }
    # Windows PowerShell 5.1 may not offer TLS 1.2 by default.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'https://github.com/crocodile-labs/openmoat/releases'
    if ($env:OPENMOAT_VERSION) {
        $version = $env:OPENMOAT_VERSION.TrimStart('v')
        if ($version -notmatch '^[0-9A-Za-z.-]+$') { throw 'OPENMOAT_VERSION must look like 0.30.0' }
        $base = "$repo/download/v$version"
    } else {
        $base = "$repo/latest/download"
    }
    $archive = 'openmoat-x86_64-pc-windows-msvc.zip'

    # A person answers at the console. Under CI, a service or an agent's tool
    # call, input is redirected or there is no user session, and nothing is asked.
    $person = [Environment]::UserInteractive -and -not [Console]::IsInputRedirected

    function Ask([string]$question) {
        $answer = Read-Host "$question [Y/n]"
        return ($answer -eq '' -or $answer -match '^(y|yes)$')
    }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("openmoat-install-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Write-Host "Downloading $base/$archive"
        $zip = Join-Path $tmp $archive
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive" -OutFile $zip
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive.sha256" -OutFile "$zip.sha256"

        # The .sha256 file holds the hex digest, then the file name.
        $want = ((Get-Content -Raw "$zip.sha256").Trim() -split '\s+')[0].ToLowerInvariant()
        $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
        if ($want -notmatch '^[0-9a-f]{64}$' -or $want -ne $got) {
            throw "SHA-256 mismatch for ${archive}: expected $want, got $got. Nothing was installed."
        }
        Write-Host "SHA-256 checked: $got"

        $unpacked = Join-Path $tmp 'unpacked'
        Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
        $home_dir = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
        $dir = Join-Path $home_dir 'bin'
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        foreach ($name in 'openmoat.exe', 'moat.exe') {
            $file = Get-ChildItem -LiteralPath $unpacked -Recurse -Filter $name | Select-Object -First 1
            if (-not $file) { throw "$name is missing from $archive" }
            Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $dir $name) -Force
        }
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }

    $exe = Join-Path $dir 'openmoat.exe'
    Write-Host ''
    Write-Host ("Installed: " + (& $exe --version))

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $onPath = (($userPath -split ';') -contains $dir) -or (($env:Path -split ';') -contains $dir)
    if (-not $onPath) {
        if ($person -and -not $env:OPENMOAT_NO_MODIFY_PATH -and (Ask "Add $dir to your user PATH?")) {
            $new = if ($userPath) { "$dir;$userPath" } else { $dir }
            [Environment]::SetEnvironmentVariable('Path', $new, 'User')
            Write-Host 'Added. A new terminal finds `openmoat`; until you open one, use the full path.'
        } else {
            Write-Host "$dir is not on your PATH. To add it for this terminal:"
            Write-Host "    `$env:Path = `"$dir;`$env:Path`""
        }
    }

    $found = Get-Command openmoat -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($found -and $found.Source -ne $exe) {
        Write-Host "Note: $($found.Source) comes first on your PATH. Keep one install (docs/INSTALL.md `"Upgrading`")."
    }

    if ($person -and -not $env:OPENMOAT_NO_INIT) {
        Write-Host ''
        Write-Host '`openmoat init` writes the default policy, then asks before it protects each agent it finds.'
        Write-Host 'It backs up every file first; `openmoat uninstall` undoes it.'
        if (Ask 'Run openmoat init now?') {
            Write-Host ''
            & $exe init
            return
        }
    }
    Write-Host ''
    Write-Host 'Next: run this in your own terminal (not from inside an agent):'
    Write-Host "    & `"$exe`" init"
}

Install-OpenMoat

# Installs bykit from its GitHub release on Windows.
#
#   irm https://bykit.bycoda.codes/install.ps1 | iex
#
# $env:BYKIT_VERSION      optional release version (defaults to the latest release)
# $env:BYKIT_INSTALL_DIR  where to put bykit.exe (default: the folder of the bykit already on
#                         PATH, otherwise %LOCALAPPDATA%\Programs\bykit)
# $env:BYKIT_NO_SETUP     set to 1 to skip automatic global agent setup (`bykit setup --global`)
# $env:BYKIT_AUTO_UPDATE  1 turns the daily update check on, 0 leaves it off; without it a
#                         terminal is asked once
#
# The archive is checked against the SHA256SUMS file of the same release before anything is
# installed. The install folder is added to the user PATH only when it was chosen by default
# and is not on PATH yet.
#
# Works in Windows PowerShell 5.1 and PowerShell 7.

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'bahadryalcn/bykit'
    $target = 'x86_64-pc-windows-msvc'

    if ($env:PROCESSOR_ARCHITECTURE -eq 'x86' -and -not $env:PROCESSOR_ARCHITEW6432) {
        throw 'bykit install: there is no 32-bit Windows build'
    }

    if ($env:BYKIT_VERSION) {
        $tag = 'v' + $env:BYKIT_VERSION.TrimStart('v')
    } else {
        # The address the latest release redirects to ends in its tag. This needs no API token
        # and has no rate limit.
        $request = [Net.WebRequest]::Create("https://github.com/$repo/releases/latest")
        $request.Method = 'HEAD'
        $request.AllowAutoRedirect = $true
        $response = $request.GetResponse()
        try { $tag = $response.ResponseUri.Segments[-1] } finally { $response.Close() }
        if ($tag -notmatch '^v\d') {
            throw "bykit install: could not read the latest version from $($response.ResponseUri)"
        }
    }

    $archive = "bykit-$tag-$target.zip"
    $base = "https://github.com/$repo/releases/download/$tag"
    $work = Join-Path ([IO.Path]::GetTempPath()) ("bykit-install-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        Write-Host "Downloading bykit $tag for $target"
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$archive" -OutFile (Join-Path $work $archive)
        Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile (Join-Path $work 'SHA256SUMS')

        $wanted = $null
        foreach ($line in Get-Content (Join-Path $work 'SHA256SUMS')) {
            $parts = $line -split '\s+', 2
            if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq $archive) { $wanted = $parts[0] }
        }
        if (-not $wanted) { throw "bykit install: SHA256SUMS of $tag does not list $archive" }
        $got = (Get-FileHash -Algorithm SHA256 (Join-Path $work $archive)).Hash
        if ($got -ne $wanted) {
            throw "bykit install: checksum of $archive is $got, the release says $wanted; nothing was installed"
        }

        Expand-Archive -Path (Join-Path $work $archive) -DestinationPath (Join-Path $work 'unpacked')
        $new = Join-Path $work 'unpacked\bykit.exe'
        if (-not (Test-Path $new)) { throw "bykit install: $archive holds no bykit.exe" }

        $chosen = $false
        if ($env:BYKIT_INSTALL_DIR) {
            $dir = $env:BYKIT_INSTALL_DIR
            $chosen = $true
        } else {
            # Replace the non-Bycoda bykit already on PATH so there are never two user copies.
            $bycodaBin = Join-Path $env:USERPROFILE '.bycoda-host\bin'
            $current = Get-Command bykit.exe -All -CommandType Application -ErrorAction SilentlyContinue |
                Where-Object { (Split-Path -Parent $_.Source).TrimEnd('\') -ine $bycodaBin.TrimEnd('\') } |
                Select-Object -First 1
            if ($current) {
                $dir = Split-Path -Parent $current.Source
                $chosen = $true
            } else {
                $dir = Join-Path $env:LOCALAPPDATA 'Programs\bykit'
            }
        }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $destination = Join-Path $dir 'bykit.exe'
        # A copy that knows `update` was installed after the question about automatic updates.
        $asked = $false
        if (Test-Path $destination) {
            try { $null = & $destination update --help 2>&1; $asked = $LASTEXITCODE -eq 0 } catch { $asked = $false }
        }
        # Windows does not let a running program be overwritten, but it can be renamed. The old
        # file is moved aside first and removed if nothing uses it.
        $old = Join-Path $dir ("bykit.old-" + [Guid]::NewGuid().ToString('N') + ".exe")
        # Copied beside it first, so bykit.exe is missing only between two renames.
        $ready = "$old.new"
        Copy-Item -Path $new -Destination $ready
        try {
            if (Test-Path $destination) { Move-Item -Path $destination -Destination $old }
            Move-Item -Path $ready -Destination $destination
        } catch {
            Remove-Item -Path $ready -Force -ErrorAction SilentlyContinue
            if (Test-Path $old) { Move-Item -Path $old -Destination $destination -Force }
            throw
        }
        # Also removes the copy that was still running during an earlier update.
        Remove-Item -Path (Join-Path $dir 'bykit.old-*.exe') -Force -ErrorAction SilentlyContinue

        $installed = & $destination --version
        if ($LASTEXITCODE -ne 0) { throw "bykit install: $destination does not run" }
        Write-Host "Installed $installed in $dir"

        # Existing opt-in PowerShell workers follow the verified executable.
        # Old archives, standalone custom installs and new users need no module.
        $daemonSetup = Join-Path $work 'unpacked\BykitDaemon\install.ps1'
        if ($env:BYKIT_NO_SETUP -ne '1' -and !$env:BYKIT_INSTALL_DIR -and (Test-Path -LiteralPath $daemonSetup -PathType Leaf)) {
            try {
                & $daemonSetup -Binary $destination -UpdateOnly
            } catch {
                Write-Warning "Bykit installed but the PowerShell worker was not updated: $_"
            }
        }

        $otherCopies = @(Get-Command bykit.exe -All -CommandType Application -ErrorAction SilentlyContinue |
            Where-Object { $_.Source -ine $destination } |
            Select-Object -ExpandProperty Source -Unique)
        if ($otherCopies.Count -gt 0) {
            Write-Host "Note: another bykit exists on PATH ($($otherCopies -join ', ')). Run 'bykit doctor' to inspect precedence."
        }

        $onPath = ($env:Path -split ';' | Where-Object { $_.TrimEnd('\') -ieq $dir.TrimEnd('\') }).Count -gt 0
        if (-not $onPath) {
            if ($chosen) {
                Write-Host "$dir is not on your PATH."
            } else {
                $user = [Environment]::GetEnvironmentVariable('Path', 'User')
                $entries = @()
                if ($user) { $entries = @($user -split ';' | Where-Object { $_ }) }
                if (-not ($entries | Where-Object { $_.TrimEnd('\') -ieq $dir.TrimEnd('\') })) {
                    [Environment]::SetEnvironmentVariable('Path', (($entries + $dir) -join ';'), 'User')
                }
                $env:Path = "$env:Path;$dir"
                Write-Host "Added $dir to your user PATH. Open a new terminal to use bykit there."
            }
        }

        if ($env:BYKIT_NO_SETUP -ne '1') {
            $prevEap = $ErrorActionPreference
            $ErrorActionPreference = 'Continue'
            try {
                $setupOut = & $destination setup --global --binary (Resolve-Path -LiteralPath $destination).ProviderPath 2>&1
                $setupExit = $LASTEXITCODE
            } catch {
                $setupOut = $null
                $setupExit = 1
            } finally {
                $ErrorActionPreference = $prevEap
            }
            if ($setupExit -eq 0) {
                $setupText = ($setupOut | Out-String).Trim()
                if ($setupText) {
                    Write-Host "Configured detected coding agents globally (MCP, hooks, and marked bykit instruction block):`n$setupText"
                } else {
                    Write-Host "Configured detected coding agents globally (MCP, hooks, and marked bykit instruction block)."
                }
                Write-Host "Tip: run 'bykit setup --global --uninstall' to undo, or 'bykit setup' inside a repo for project-only setup."
            } else {
                $global:LASTEXITCODE = 0
                $setupText = ($setupOut | Out-String).Trim()
                if ($setupText -like '*no installed coding agents detected*') {
                    Write-Host "Skipped global agent setup (no supported agents detected). Run 'bykit setup --global --all' to configure all agents."
                } elseif ($setupText) {
                    Write-Host "Skipped global agent setup: $setupText"
                } else {
                    Write-Host "Skipped global agent setup. Run 'bykit setup --global --all' to configure all agents."
                }
            }

            $answer = $env:BYKIT_AUTO_UPDATE
            if (-not $answer -and -not $asked -and -not $env:CI -and [Environment]::UserInteractive -and
                -not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected) {
                try {
                    $answer = Read-Host 'Check for a new bykit once a day and install it? This contacts github.com. [y/N]'
                } catch { $answer = '' }
            }
            if ($answer -match '^(1|y|yes)$') {
                & $destination update --auto on
                if ($LASTEXITCODE -ne 0) {
                    $global:LASTEXITCODE = 0
                    Write-Host 'Automatic updates stay off. Turn them on with: bykit update --auto on'
                }
            } elseif (-not $asked) {
                Write-Host 'Update later with: bykit update'
            }
        }
    } finally {
        Remove-Item -Recurse -Force -Path $work -ErrorAction SilentlyContinue
    }
}

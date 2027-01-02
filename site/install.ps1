# Installs Enbate7 on Windows, for this person only and without an administrator:
#
#   irm https://iknevo.github.io/enbate7/install.ps1 | iex
#
# Running it again updates Enbate7, and it replaces a copy from when Enbate7 was
# called Oolha. Remove it from Settings > Apps, like any other app, which keeps
# settings, history, annotations and models; uninstall.ps1 deletes those too.

function Install-Enbate7 {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

  $downloads = if ($env:ENBATE7_DOWNLOADS) { $env:ENBATE7_DOWNLOADS } else { 'https://github.com/iknevo/enbate7/releases/latest/download' }
  $file = 'Enbate7-windows-x64.zip'
  $folder = Join-Path $env:LOCALAPPDATA 'Programs\Enbate7'
  $program = Join-Path $folder 'Enbate7.exe'
  $formerFolder = Join-Path $env:LOCALAPPDATA 'Programs\Oolha'
  $former = Join-Path $formerFolder 'Oolha.exe'

  $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
  if ($arch -ne 'AMD64') { throw 'Enbate7 needs a 64-bit Intel or AMD PC.' }

  $work = Join-Path ([IO.Path]::GetTempPath()) ('enbate7-install-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory $work | Out-Null
  try {
    Write-Host 'Downloading Enbate7...'
    $zip = Join-Path $work $file
    $sums = Join-Path $work 'SHA256SUMS'
    Invoke-WebRequest -UseBasicParsing "$downloads/$file" -OutFile $zip
    Invoke-WebRequest -UseBasicParsing "$downloads/SHA256SUMS" -OutFile $sums
    $expected = Get-Content $sums | ForEach-Object {
      $hash, $name = $_ -split '\s+', 2
      # Some tools mark a binary file with a star before its name.
      if ($name -and $name.TrimStart('*') -eq $file) { $hash }
    }
    if (-not $expected -or (Get-FileHash $zip -Algorithm SHA256).Hash -ne $expected) {
      throw 'The download is damaged or is not the published file. Try again.'
    }
    $new = Join-Path $work 'new'
    Expand-Archive $zip $new
    if (-not (Test-Path (Join-Path $new 'Enbate7.exe'))) { throw 'The downloaded file is not what was expected.' }

    # Quitting while the speech model loads can take 20 seconds.
    # Only the copy being replaced; one running from elsewhere is left alone.
    foreach ($open in $program, $former) {
      if (-not (Get-Process | Where-Object { $_.Path -eq $open })) { continue }
      Write-Host 'Closing the running Enbate7...'
      Start-Process $open 'quit' -Wait -WindowStyle Hidden
      for ($i = 0; $i -lt 40 -and (Get-Process | Where-Object { $_.Path -eq $open }); $i++) { Start-Sleep 1 }
      if (Get-Process | Where-Object { $_.Path -eq $open }) {
        throw 'Enbate7 is still open. Quit it from the tray, then try again.'
      }
    }

    # Copied beside the old version first, then renamed into its place, so a full
    # disk or a locked file never leaves half a copy. An update made in the app
    # uses a folder with such a name too, and both remove what is left of them.
    New-Item -ItemType Directory -Force $folder | Out-Null
    $update = Join-Path (Split-Path $folder) ('.Oolha-update-' + [Guid]::NewGuid().ToString('N'))
    $previous = Join-Path $update 'previous'
    $placed = @()
    $done = $false
    try {
      New-Item -ItemType Directory $previous | Out-Null
      Copy-Item -LiteralPath $new -Destination (Join-Path $update 'new') -Recurse
      foreach ($part in Get-ChildItem -LiteralPath (Join-Path $update 'new') -Force) {
        $place = Join-Path $folder $part.Name
        if (Test-Path -LiteralPath $place) { Move-Item -LiteralPath $place -Destination (Join-Path $previous $part.Name) }
        Move-Item -LiteralPath $part.FullName -Destination $place
        $placed += $place
      }
      $done = $true
    } finally {
      if (-not $done) {
        # Moved, not removed: an antivirus reading a file still lets it be renamed.
        foreach ($place in $placed) { Move-Item -LiteralPath $place -Destination (Join-Path $update 'new') -ErrorAction SilentlyContinue }
        foreach ($part in Get-ChildItem -LiteralPath $previous -Force -ErrorAction SilentlyContinue) {
          Move-Item -LiteralPath $part.FullName -Destination (Join-Path $folder $part.Name) -Force -ErrorAction SilentlyContinue
        }
        if (Get-ChildItem -LiteralPath $previous -Force -ErrorAction SilentlyContinue) {
          Write-Host "Enbate7 could not be updated. Part of the old version is still in $previous."
        } else {
          Remove-Item -LiteralPath $update -Recurse -Force -ErrorAction SilentlyContinue
          Write-Host 'Enbate7 could not be installed. What was here before was not changed.'
        }
      }
    }
    # The old version, and what an update made in the app may have left.
    Get-ChildItem (Split-Path $folder) -Directory -Force -Filter '.Oolha-update-*' | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue

    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Enbate7.lnk'
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    $link.TargetPath = $program
    $link.WorkingDirectory = $folder
    $link.Save()

    # What Settings > Apps runs to remove it: only the files installed here.
    $remove = Join-Path $folder 'uninstall.ps1'
    @'
$folder = Split-Path -Parent $MyInvocation.MyCommand.Path
$program = Join-Path $folder 'Enbate7.exe'
if (Get-Process | Where-Object { $_.Path -eq $program }) {
  Start-Process $program 'quit' -Wait -WindowStyle Hidden
  for ($i = 0; $i -lt 40 -and (Get-Process | Where-Object { $_.Path -eq $program }); $i++) { Start-Sleep 1 }
  if (Get-Process | Where-Object { $_.Path -eq $program }) {
    Write-Host 'Quit Enbate7 from the tray, then try again.'
    Start-Sleep 5
    exit 1
  }
}
Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'Enbate7.lnk') -ErrorAction SilentlyContinue
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'Enbate7' -ErrorAction SilentlyContinue
# Whether Startup Apps allowed it.
Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run' 'Enbate7' -ErrorAction SilentlyContinue
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Enbate7' -Recurse -ErrorAction SilentlyContinue
foreach ($name in 'Enbate7.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'uninstall.ps1') {
  Remove-Item (Join-Path $folder $name) -Force -ErrorAction SilentlyContinue
}
Get-ChildItem (Split-Path $folder) -Directory -Force -Filter '.Oolha-update-*' | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
Set-Location ([IO.Path]::GetTempPath())
if (-not (Get-ChildItem $folder -Force)) { Remove-Item $folder }
'@ | Set-Content $remove -Encoding UTF8

    $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Enbate7'
    New-Item $key -Force | Out-Null
    $size = [int]((Get-ChildItem $folder -Recurse | Measure-Object Length -Sum).Sum / 1KB)
    Set-ItemProperty $key DisplayName 'Enbate7'
    Set-ItemProperty $key DisplayIcon $program
    Set-ItemProperty $key InstallLocation $folder
    Set-ItemProperty $key UninstallString "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$remove`""
    Set-ItemProperty $key EstimatedSize $size -Type DWord
    Set-ItemProperty $key NoModify 1 -Type DWord
    Set-ItemProperty $key NoRepair 1 -Type DWord

    # The copy from when Enbate7 was called Oolha, whose place this one takes.
    if (Test-Path $former) {
      # Starting with Windows, and whether Startup Apps allows it, stay as they were.
      $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
      $approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
      $starts = (Get-ItemProperty $run -ErrorAction SilentlyContinue).Oolha
      if ($starts) {
        Set-ItemProperty $run 'Enbate7' $starts.Replace($former, $program)
        $choice = (Get-ItemProperty $approved -ErrorAction SilentlyContinue).Oolha
        if ($choice) { Set-ItemProperty $approved 'Enbate7' ([byte[]]$choice) -Type Binary }
      }
      foreach ($values in $run, $approved) { Remove-ItemProperty $values 'Oolha' -ErrorAction SilentlyContinue }
      Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Oolha' -Recurse -ErrorAction SilentlyContinue
      Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'Oolha.lnk') -ErrorAction SilentlyContinue
      foreach ($name in 'Oolha.exe', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'uninstall.ps1') {
        Remove-Item (Join-Path $formerFolder $name) -Force -ErrorAction SilentlyContinue
      }
      if (-not (Get-ChildItem $formerFolder -Force)) { Remove-Item $formerFolder }
    }

    Write-Host "Enbate7 is installed in $folder. You can also open it from the Start menu."
    if (-not $env:ENBATE7_NO_OPEN) { Start-Process $program }
  } finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
  }
}

Install-Enbate7

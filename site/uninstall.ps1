# Removes Enbate7 from Windows and deletes its settings, history, annotations and
# models, for this person only. This can't be undone:
#
#   irm https://iknevo.github.io/enbate7/uninstall.ps1 | iex
#
# To keep them, remove Enbate7 from Settings > Apps instead. An annotations
# folder chosen in Enbate7 is kept either way.

function Uninstall-Enbate7 {
  $ErrorActionPreference = 'Stop'

  # Without one of these, a path below would lead somewhere else.
  foreach ($name in 'LOCALAPPDATA', 'APPDATA', 'USERPROFILE') {
    $value = [Environment]::GetEnvironmentVariable($name)
    if (-not $value -or -not [IO.Path]::IsPathRooted($value)) {
      throw "Windows doesn't say where your $name folder is, so nothing was removed."
    }
  }
  $folder = Join-Path $env:LOCALAPPDATA 'Programs\Enbate7'
  $program = Join-Path $folder 'Enbate7.exe'
  $remove = Join-Path $folder 'uninstall.ps1'
  # Only these exact folders: one beside them with a similar name isn't Enbate7's.
  $places = @(
    (Join-Path $env:APPDATA 'oolha'),
    (Join-Path $env:LOCALAPPDATA 'oolha'),
    (Join-Path $env:LOCALAPPDATA 'Enbate7'),
    (Join-Path $env:USERPROFILE '.config\oolha')
  )

  # Finds the file, folder or link at a path, or nothing.
  function Find-Item($path) { Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue }
  function Test-Link($item) { [bool]($item.Attributes -band [IO.FileAttributes]::ReparsePoint) }

  # Deletes a file or folder and says whether it did, going on past a file that
  # can't be deleted. A link is deleted itself, never what it leads to.
  function Remove-Whole($item) {
    try {
      $empty = $true
      if ($item -is [IO.DirectoryInfo] -and -not (Test-Link $item)) {
        foreach ($inside in $item.GetFileSystemInfos()) {
          if (-not (Remove-Whole $inside)) { $empty = $false }
        }
      }
      if ($empty) {
        if ($item.Attributes -band [IO.FileAttributes]::ReadOnly) { $item.Attributes = [IO.FileAttributes]::Normal }
        $item.Delete()
      }
      $empty
    } catch {
      Write-Host "$($item.FullName) could not be deleted. $($_.Exception.Message)"
      $false
    }
  }

  if (Test-Path -LiteralPath $remove) {
    Write-Host 'Removing Enbate7...'
    # What Settings > Apps runs. In a PowerShell of its own, as it can end with
    # "exit", which would close this window.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $remove
    if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $program)) {
      throw 'Enbate7 could not be removed, so your data was not deleted. Quit it from the tray, then try again.'
    }
  } elseif (Test-Path -LiteralPath $program) {
    throw "The uninstaller is missing from $folder, so nothing was removed. Install Enbate7 again, then try again."
  } elseif (-not ($places | Where-Object { Find-Item $_ })) {
    throw 'Enbate7 is not installed, and there is no data to delete.'
  }

  # An open copy, such as one run from Downloads, would write its data again.
  if (Get-Process -Name 'Enbate7', 'Oolha' -ErrorAction SilentlyContinue) {
    throw 'Another copy of Enbate7 is still open, so your data was not deleted. Quit it from the tray, then try again.'
  }

  $left = @()
  foreach ($place in $places) {
    $item = Find-Item $place
    if (-not $item) { continue }
    $link = Test-Link $item
    if (-not (Remove-Whole $item)) { $left += $place }
    elseif ($link) { Write-Host "Deleted $place, a link. What it leads to is still there." }
    else { Write-Host "Deleted $place" }
  }
  if ($left) { throw "These could not be deleted: $($left -join ', ')" }
  Write-Host 'Enbate7 is removed and its data is deleted. If you chose another folder for your annotations, that one is still there.'
}

Uninstall-Enbate7

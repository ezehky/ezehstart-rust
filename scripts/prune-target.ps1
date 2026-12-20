# Cargo keeps a build folder per settings hash (target/<profile>/build/<crate>/<hash>)
# and never removes the old ones. The workspace's own crates pile up fastest, since
# every dependency or feature change re-hashes them. For each, keep the folders from
# its latest build session and delete the rest. Dependencies are left alone: several
# hashes of one dependency are often all live, and deleting them only forces rebuilds.
param(
    [string]$Target = (Join-Path $PSScriptRoot '..\target'),
    [switch]$DryRun
)

$session = New-TimeSpan -Hours 1
$packages = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.name

$freed = 0
$removed = 0

foreach ($profile in Get-ChildItem $Target -Directory -ErrorAction SilentlyContinue) {
    foreach ($package in $packages) {
        $crate = Join-Path $profile.FullName "build\$package"
        if (-not (Test-Path $crate)) { continue }

        $dirs = Get-ChildItem $crate -Directory | Sort-Object LastWriteTime -Descending
        if (-not $dirs) { continue }
        $cutoff = $dirs[0].LastWriteTime - $session

        foreach ($dir in $dirs | Where-Object LastWriteTime -lt $cutoff) {
            $freed += (Get-ChildItem $dir.FullName -Recurse -File -ErrorAction SilentlyContinue |
                Measure-Object Length -Sum).Sum
            $removed++
            if (-not $DryRun) {
                Remove-Item $dir.FullName -Recurse -Force -Confirm:$false
            }
        }
    }
}

$verb = if ($DryRun) { 'Would remove' } else { 'Removed' }
'{0} {1} stale build folders ({2:N2} GB).' -f $verb, $removed, ($freed / 1GB)

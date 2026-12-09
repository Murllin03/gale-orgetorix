# Releases Gale: Modpack Edition.
#
#   .\release.ps1 -Check        # is there a newer official Gale release?
#   .\release.ps1               # publish: moves the patches onto the newest Gale
#                               # release if there is one, otherwise bumps the
#                               # build number (1.24.0-modpack.1 -> .2)
#   .\release.ps1 -Tag 1.25.0   # move onto a specific Gale release
#   .\release.ps1 -LocalOnly    # same, but only build the installer here;
#                               # nothing is committed, tagged or pushed
#   .\release.ps1 -Auto         # publish only if there is a newer Gale release
#                               # (used by the sync-upstream workflow, every 4 hours)
#
# Publishing pushes the "modpack-edition" branch and a version tag to the fork
# (remote "origin"); GitHub Actions then builds the installer, signs the
# in-app update with the key in the repo secrets, and publishes the release.
# Official Gale is the remote "upstream".
#
# Patches are the commits on "modpack-edition" after the Gale release tag it is based
# on. "Release ..." commits only change the version and are not carried over.

param(
    [string]$Tag,
    [switch]$Check,
    [switch]$LocalOnly,
    [switch]$Auto
)

# 'Continue', not 'Stop': Windows PowerShell treats git's harmless stderr
# warnings (e.g. line endings) as errors. Failures are checked with Assert-Ok.
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot

function Assert-Ok([string]$What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed (exit $LASTEXITCODE)." }
}
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:APPDATA\npm;C:\Program Files\GitHub CLI;$env:Path"

$branch = 'modpack-edition'
$conf = Join-Path $PSScriptRoot 'src-tauri\tauri.conf.json'

function Get-AppVersion { (Get-Content $conf -Raw | ConvertFrom-Json).version }

function Set-AppVersion([string]$Version) {
    $text = [IO.File]::ReadAllText($conf)
    $text = [regex]::Replace($text, '"version": "[^"]+"', "`"version`": `"$Version`"", 1)
    [IO.File]::WriteAllText($conf, $text) # no BOM
}

git fetch --tags --quiet upstream
Assert-Ok 'Fetching Gale releases'
$latest = git tag --list '[0-9]*.[0-9]*.[0-9]*' |
    Where-Object { $_ -match '^\d+\.\d+\.\d+$' } |
    Sort-Object { [version]$_ } | Select-Object -Last 1

$version = Get-AppVersion
# The Gale release the branch actually sits on (not the version number, which a
# -LocalOnly run leaves unchanged after moving the branch).
$base = git describe --tags --abbrev=0 --match '[0-9]*.[0-9]*.[0-9]*' --exclude '*-*' $branch
Assert-Ok 'Finding the Gale release this branch is on'
# build number continues only while the version belongs to the same Gale release
$build = if ($version -match "^$([regex]::Escape($base))-modpack\.(\d+)$") { [int]$Matches[1] } else { 0 }

if ($Check) {
    "This build: $version (on Gale $base). Newest official Gale: $latest."
    if ($latest -ne $base) { "Run .\release.ps1 to move onto Gale $latest." }
    return
}

if ($Auto -and $latest -eq $base) {
    "Up to date: on Gale $base, the newest official release."
    return
}

if ((git rev-parse --abbrev-ref HEAD) -ne $branch) { throw "Check out the '$branch' branch first." }
if (git status --porcelain --untracked-files=no) { throw 'Commit or stash your changes first.' }

if (-not $Tag) { $Tag = $latest }

if ($Tag -ne $base) {
    "Moving patches from Gale $base to Gale $Tag ..."
    $patches = git log --reverse --format='%H %s' "$base..$branch" |
        Where-Object { $_ -notmatch '^\w+ Release ' } |
        ForEach-Object { $_.Split(' ')[0] }

    $work = "$branch-$Tag"
    git checkout --quiet -B $work $Tag
    foreach ($commit in $patches) {
        git cherry-pick $commit
        if ($LASTEXITCODE -ne 0) {
            git cherry-pick --abort
            git checkout --quiet $branch
            git branch --delete --force $work | Out-Null
            throw "A patch no longer applies to Gale $Tag ($(git log -1 --format=%s $commit)). Ask Claude to port it."
        }
    }
    git branch --force $branch $work
    Assert-Ok 'Moving the branch'
    git checkout --quiet $branch
    git branch --delete --force $work | Out-Null
    $new = "$Tag-modpack.1"
} else {
    $new = "$base-modpack.$($build + 1)"
}

Set-AppVersion $new

if ($LocalOnly) {
    $env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText("$env:USERPROFILE\.tauri\gale-modpack-edition.key")
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [IO.File]::ReadAllText("$env:USERPROFILE\.tauri\gale-modpack-edition.key.password")
    pnpm install --frozen-lockfile
    Assert-Ok 'Installing dependencies'
    pnpm tauri build
    $buildFailed = $LASTEXITCODE -ne 0
    git checkout -- $conf # local builds don't change the version for real
    if ($buildFailed) { throw 'Build failed.' }
    $installer = Get-ChildItem src-tauri\target\release\bundle\nsis\*-setup.exe |
        Sort-Object LastWriteTime | Select-Object -Last 1
    "`nBuilt (not published): $($installer.FullName)"
    return
}

git commit --quiet -am "Release $new"
Assert-Ok 'Committing the release'
git tag $new
Assert-Ok 'Tagging'
git push --force-with-lease origin $branch
Assert-Ok 'Pushing the branch'
git push origin $new
Assert-Ok 'Pushing the tag'

$repo = (git remote get-url origin) -replace '^https://github.com/', '' -replace '\.git$', ''
"`nPushed $new. GitHub is building it: https://github.com/$repo/actions"
"When it finishes, the release appears at https://github.com/$repo/releases and installed copies offer the update."

# Redraws every image in this folder from art.html. Needs Edge and ffmpeg.
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$temp = Join-Path ([IO.Path]::GetTempPath()) "wheel-art"
New-Item -ItemType Directory -Force $temp | Out-Null
$page = ([uri]"$PSScriptRoot\art.html").AbsoluteUri

function Save-Art($Out, $Size, $Query) {
    $arguments = '--headless', '--disable-gpu', '--hide-scrollbars', '--allow-file-access-from-files', '--default-background-color=00000000',
        '--virtual-time-budget=3000', "--user-data-dir=`"$temp\profile`"", "--window-size=$Size", "--screenshot=`"$Out`"", "`"${page}?$Query`""
    Start-Process $edge $arguments -Wait -WindowStyle Hidden
    if (-not (Test-Path $Out)) { throw "Edge did not draw $Out" }
}

Save-Art "$PSScriptRoot\logo.png" '512,512' 'view=logo'
Save-Art "$PSScriptRoot\banner.png" '1500,500' 'view=banner'
Save-Art "$PSScriptRoot\social-preview.png" '1280,640' 'view=social'
Save-Art "$PSScriptRoot\gallery-dark.png" '1270,760' 'view=gallery'
Save-Art "$PSScriptRoot\gallery-light.png" '1270,760' 'view=gallery&theme=light&selected=3'
Save-Art "$PSScriptRoot\gallery-settings.png" '1270,760' 'view=settings'

# Each Tab press is a short frame with the key down, then a longer one with it up.
$list = foreach ($i in 1..7) {
    foreach ($tab in '1', '') {
        Save-Art "$temp\$i$tab-.png" '600,640' "view=demo&selected=$i&tab=$tab"
        "file '$i$tab-.png'"; "duration $(if ($tab) { 0.18 } else { 0.55 })"
    }
}
$list | Set-Content "$temp\frames.txt"
ffmpeg -hide_banner -loglevel error -nostdin -y -f concat -i "$temp\frames.txt" -vf "split[a][b];[a]palettegen[p];[b][p]paletteuse=dither=none" "$PSScriptRoot\demo.gif"
Remove-Item -Recurse -Force $temp

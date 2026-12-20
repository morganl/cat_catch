param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Paths
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

$bin     = Join-Path $PSScriptRoot 'bin'
$ffmpeg  = Join-Path $bin 'ffmpeg.exe'
$ffprobe = Join-Path $bin 'ffprobe.exe'

if (-not (Test-Path -LiteralPath $ffmpeg) -or -not (Test-Path -LiteralPath $ffprobe)) {
    Write-Host '找不到 bin\ffmpeg.exe 或 ffprobe.exe，请确认目录完整。' -ForegroundColor Red
    exit 1
}

if (-not $Paths -or $Paths.Count -eq 0) {
    Write-Host '用法：把从猫抓下载的视频文件和音频文件一起拖到本脚本对应的 bat 上。'
    Write-Host '也可以只拖一个文件（自动转封装为 MP4），或拖一个文件夹（自动配对）。'
    exit 1
}

$files = New-Object System.Collections.Generic.List[string]
foreach ($p in $Paths) {
    if (Test-Path -LiteralPath $p -PathType Container) {
        Get-ChildItem -LiteralPath $p -File |
            Where-Object { $_.Extension -in '.m4s', '.mp4', '.m4a', '.webm', '.mkv', '.flv' } |
            Sort-Object Name |
            ForEach-Object { $files.Add($_.FullName) }
    }
    elseif (Test-Path -LiteralPath $p -PathType Leaf) {
        $files.Add((Resolve-Path -LiteralPath $p).Path)
    }
}

if ($files.Count -eq 0) {
    Write-Host '没有找到可处理的媒体文件。' -ForegroundColor Red
    exit 1
}

$video          = $null
$videoHasAudio  = $false
$audio          = $null

foreach ($f in $files) {
    $types = @(& $ffprobe -v error -show_entries stream=codec_type -of csv=p=0 -- $f 2>$null)
    $hasVideo = $types -contains 'video'
    $hasAudio = $types -contains 'audio'

    if ($hasVideo -and -not $video) {
        $video = $f
        $videoHasAudio = $hasAudio
    }
    elseif ($hasAudio -and -not $hasVideo -and -not $audio) {
        $audio = $f
    }
}

if (-not $video) {
    Write-Host '没有在拖入的文件里找到视频轨。' -ForegroundColor Red
    exit 1
}

$out = Join-Path ([System.IO.Path]::GetDirectoryName($video)) ([System.IO.Path]::GetFileNameWithoutExtension($video) + '_合并.mp4')

if ($videoHasAudio -or -not $audio) {
    if (-not $videoHasAudio) {
        Write-Host '警告：视频和音频都没有音轨，将输出无声视频。' -ForegroundColor Yellow
    }
    else {
        Write-Host '检测到视频本身已带音轨，正在转封装为 MP4（不重新编码）...'
    }
    & $ffmpeg -y -hide_banner -i $video -map 0:v:0 -map 0:a? -c copy $out
}
else {
    Write-Host "视频文件：$video"
    Write-Host "音频文件：$audio"
    Write-Host '正在无损合并（不重新编码，通常几秒钟）...'
    & $ffmpeg -y -hide_banner -i $video -i $audio -map 0:v:0 -map 1:a:0 -c copy $out
}

if ($LASTEXITCODE -ne 0) {
    Write-Host '处理失败。请确认音视频文件来自同一次播放，并把上面的报错留下来检查。' -ForegroundColor Red
    exit $LASTEXITCODE
}

$sizeMB = [math]::Round((Get-Item -LiteralPath $out).Length / 1MB, 1)
Write-Host ''
Write-Host "完成：$out" -ForegroundColor Green
Write-Host "大小：$sizeMB MB"
exit 0

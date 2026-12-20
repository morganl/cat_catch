param(
    [string]$Url,
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Rest
)

$ErrorActionPreference = 'Continue'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

$bin   = Join-Path $PSScriptRoot 'bin'
$ytdlp = Join-Path $bin 'yt-dlp.exe'
$out   = Join-Path $PSScriptRoot 'downloads'

if (-not (Test-Path -LiteralPath $ytdlp)) {
    Write-Host '缺少 bin\yt-dlp.exe。' -ForegroundColor Red
    exit 1
}
if (-not (Test-Path -LiteralPath (Join-Path $bin 'ffmpeg.exe'))) {
    Write-Host '缺少 bin\ffmpeg.exe。' -ForegroundColor Red
    exit 1
}
if (-not (Test-Path -LiteralPath $out)) {
    New-Item -ItemType Directory -Path $out | Out-Null
}

if ([string]::IsNullOrWhiteSpace($Url)) {
    Write-Host '把视频链接粘贴到这里，然后按回车：'
    $Url = Read-Host
}
if ([string]::IsNullOrWhiteSpace($Url)) {
    Write-Host '没有输入链接。' -ForegroundColor Red
    exit 1
}

$common = @(
    '--no-playlist'
    '--ffmpeg-location', $bin
    '-P', $out
    '-o', '%(title).120B [%(id)s].%(ext)s'
    '--windows-filenames'
    '-f', 'bv*+ba/b'
    '-S', 'vcodec:h264'
    '--merge-output-format', 'mp4'
)

function Invoke-Ytdlp {
    param([string[]]$Extra)
    & $ytdlp @common @Extra $Url
    $script:lastCode = $LASTEXITCODE
}

Write-Host ''
Write-Host '正在下载并自动合并，完成后文件保存在 downloads 文件夹。'
Write-Host ''

$cookieFile = Join-Path $PSScriptRoot 'cookies.txt'
$code = 1

if (Test-Path -LiteralPath $cookieFile) {
    Invoke-Ytdlp @('--cookies', $cookieFile)
    $code = $script:lastCode
    if ($code -ne 0) {
        Write-Host ''
        Write-Host 'cookies.txt 无效或已过期，尝试读取 Edge 登录信息...' -ForegroundColor Yellow
        Write-Host ''
    }
}

if ($code -ne 0) {
    Invoke-Ytdlp @('--cookies-from-browser', 'edge')
    $code = $script:lastCode
}

if ($code -ne 0) {
    Write-Host ''
    Write-Host '读取 Edge 登录信息失败，改为不登录重试（清晰度可能受限）...' -ForegroundColor Yellow
    Write-Host ''
    Invoke-Ytdlp @()
    $code = $script:lastCode
}

if ($code -ne 0) {
    Write-Host ''
    Write-Host '下载失败。请检查链接是否有效，或把上面的报错留下来检查。' -ForegroundColor Red
    exit $code
}

Write-Host ''
Write-Host '完成，正在打开 downloads 文件夹...' -ForegroundColor Green
Start-Process explorer.exe -ArgumentList $out
exit 0

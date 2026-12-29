# 把已评审的界面打进桌面程序，并注入窗口外壳补丁
param([switch]$FrontendOnly)

$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot

$design   = Join-Path $PSScriptRoot '..\docs\rust-port\ui-prototype-v6.html'
$patch    = Join-Path $PSScriptRoot 'shell-patch.html'
$liveData = Join-Path $PSScriptRoot 'live-data.js'
$personalSkills = Join-Path $PSScriptRoot 'personal-skills.js'
$mapStyles = Join-Path $PSScriptRoot 'map-workbench.css'
$mapPalette = Join-Path $PSScriptRoot 'map-palette.js'
$mapViewport = Join-Path $PSScriptRoot 'map-viewport.js'
$mapObjects = Join-Path $PSScriptRoot 'map-objects.js'
$mapFront = Join-Path $PSScriptRoot 'map-front.js'
$mapSelection = Join-Path $PSScriptRoot 'map-selection.js'
$mapArea = Join-Path $PSScriptRoot 'map-area.js'
$petPlacement = Join-Path $PSScriptRoot 'pet-placement.js'
$playRecord = Join-Path $PSScriptRoot 'play-record.js'
$objectTrial = Join-Path $PSScriptRoot 'object-trial.js'
$objectBatch = Join-Path $PSScriptRoot 'object-batch.js'
$bagWarehouse = Join-Path $PSScriptRoot 'bag-warehouse.js'
$bagStyles = Join-Path $PSScriptRoot 'bag-warehouse.css'
$sphinx = Join-Path $PSScriptRoot 'sphinx.js'
$creaturePicker = Join-Path $PSScriptRoot 'creature-picker.js'
$objectManager = Join-Path $PSScriptRoot 'object-manager.js'
$itemIcons = Join-Path $PSScriptRoot 'item-icons.js'
$playerStyles = Join-Path $PSScriptRoot 'player-ui.css'
$disassemblyList = Join-Path $PSScriptRoot 'disassembly-list.js'
$connectionPanel = Join-Path $PSScriptRoot 'connection-panel.js'
$updateCenter = Join-Path $PSScriptRoot 'update-center.js'
$techBoard = Join-Path $PSScriptRoot 'tech-board.js'
$outfits = Join-Path $PSScriptRoot 'outfits.js'
$dismantle = Join-Path $PSScriptRoot 'inventory-dismantle.js'
$dismantleStyles = Join-Path $PSScriptRoot 'inventory-dismantle.css'
$directorMap = Join-Path $PSScriptRoot 'director-map.js'
$forgePage = Join-Path $PSScriptRoot 'creature-forge.js'
$forgeStyle = Join-Path $PSScriptRoot 'creature-forge.css'
$weatherPage = Join-Path $PSScriptRoot 'weather-control.js'
$weatherStyle = Join-Path $PSScriptRoot 'weather-control.css'
$directorGuide = Join-Path $PSScriptRoot 'director-guide.js'
$structureCleanup = Join-Path $PSScriptRoot 'structure-cleanup.js'
$structurePlacer = Join-Path $PSScriptRoot 'structure-placer.js'
$structureGates = Join-Path $PSScriptRoot 'structure-gates.js'
$structureCleanupStyle = Join-Path $PSScriptRoot 'structure-cleanup.css'
$structurePlacerStyle = Join-Path $PSScriptRoot 'structure-placer.css'
$structureGatesStyle = Join-Path $PSScriptRoot 'structure-gates.css'
$directorStyle = Join-Path $PSScriptRoot 'director-map.css'
$gameStyles = Join-Path $PSScriptRoot 'game-controls.css'
$objectStyles = Join-Path $PSScriptRoot 'object-manager.css'
$sceneReview = Join-Path $PSScriptRoot 'scene-review.js'
$pandoraSaves = Join-Path $PSScriptRoot 'pandora-saves.js'
$copyDigest = Join-Path $PSScriptRoot 'copy-digest.js'
$mapTemplate = Join-Path $PSScriptRoot 'map-template.js'
$mapCopy  = Join-Path $PSScriptRoot 'map-copy.js'
$objectArea = Join-Path $PSScriptRoot 'object-area.js'
$candidateLayers = Join-Path $PSScriptRoot 'candidate-layers.js'
$roomIntersection = Join-Path $PSScriptRoot 'room-intersection.js'
$saveStructures = Join-Path $PSScriptRoot 'save-structures.js'
$inventoryCopy = Join-Path $PSScriptRoot 'inventory-copy.js'
$review   = Join-Path $PSScriptRoot 'snapshot-review.js'
$roomDelta = Join-Path $PSScriptRoot 'room-delta.js'
$roomSurvey = Join-Path $PSScriptRoot 'room-survey.js'
$slotPlacement = Join-Path $PSScriptRoot 'slot-placement.js'
$slotSession = Join-Path $PSScriptRoot 'slot-session.js'
$projectSlot = Join-Path $PSScriptRoot 'project-slot.js'
$roomBoundary = Join-Path $PSScriptRoot 'room-boundary.js'
$saveComparison = Join-Path $PSScriptRoot 'save-comparison.js'
$saveBasics = Join-Path $PSScriptRoot 'save-basics.js'
$saveProject = Join-Path $PSScriptRoot 'save-project.js'
$recipeCopy = Join-Path $PSScriptRoot 'recipe-copy.js'
$shopCopy = Join-Path $PSScriptRoot 'shop-copy.js'
$magicCopy = Join-Path $PSScriptRoot 'magic-copy.js'
$rateCopy = Join-Path $PSScriptRoot 'rate-copy.js'
$waveCopy = Join-Path $PSScriptRoot 'wave-copy.js'
$xmlBundle = Join-Path $PSScriptRoot 'xml-bundle.js'
$objectArchive = Join-Path $PSScriptRoot 'object-archive.js'
$followUp = Join-Path $PSScriptRoot 'room-follow-up.js'
$generation = Join-Path $PSScriptRoot 'room-generation.js'
$questLog = Join-Path $PSScriptRoot 'quest-log.js'
$questComparison = Join-Path $PSScriptRoot 'quest-comparison.js'
$worldFields = Join-Path $PSScriptRoot 'world-fields.js'
$residentPlan = Join-Path $PSScriptRoot 'resident-plan.js'
$savedResidents = Join-Path $PSScriptRoot 'saved-residents.js'
$savedArrivals = Join-Path $PSScriptRoot 'saved-arrivals.js'
$savedHealth = Join-Path $PSScriptRoot 'saved-health.js'
$savedDrops = Join-Path $PSScriptRoot 'saved-drops.js'
$savedChronicle = Join-Path $PSScriptRoot 'saved-chronicle.js'
$savedInhabitants = Join-Path $PSScriptRoot 'saved-inhabitants.js'
$savedTraining = Join-Path $PSScriptRoot 'saved-training.js'
$features = Join-Path $PSScriptRoot 'player-features.json'
$utf8 = New-Object System.Text.UTF8Encoding($false)

foreach ($file in @($design, $patch, $playerStyles, $bagStyles, $dismantleStyles, $mapStyles, $objectStyles, $gameStyles, $directorStyle, $personalSkills, $mapPalette, $mapSelection, $mapViewport, $mapObjects, $mapFront, $mapArea, $objectBatch, $bagWarehouse, $sphinx, $creaturePicker, $objectManager, $itemIcons, $connectionPanel, $updateCenter, $techBoard, $outfits, $disassemblyList, $dismantle, $directorGuide, $directorMap, $weatherPage, $weatherStyle, $forgePage, $forgeStyle, $liveData, $playRecord, $petPlacement, $objectTrial, $sceneReview, $pandoraSaves, $copyDigest, $mapTemplate, $mapCopy, $objectArea, $candidateLayers, $roomIntersection, $saveStructures, $inventoryCopy, $roomDelta, $roomSurvey, $review, $residentPlan, $savedResidents, $savedArrivals, $savedHealth, $savedDrops, $savedChronicle, $savedInhabitants, $savedTraining, $worldFields, $questLog, $questComparison, $objectArchive, $followUp, $generation, $recipeCopy, $shopCopy, $magicCopy, $rateCopy, $waveCopy, $xmlBundle, $roomBoundary, $slotPlacement, $slotSession, $projectSlot, $saveBasics, $saveComparison, $saveProject, $features)) {
    if (-not (Test-Path $file)) {
        Write-Host "缺少文件：$file" -ForegroundColor Red
        exit 1
    }
}

Write-Host '== 1. 同步界面 + 注入外壳补丁 ==' -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path 'dist' | Out-Null
$html  = [System.IO.File]::ReadAllText($design, [System.Text.Encoding]::UTF8)
$launchIndex = [System.IO.File]::ReadAllText($features, [System.Text.Encoding]::UTF8)
$entries = ($launchIndex | ConvertFrom-Json).features
if (!$entries.Count -or ($entries | Group-Object id | Where-Object Count -gt 1)) {
    throw '功能入口不能为空或重复'
}
if (!$html.Contains('/*PLAYER_INDEX*/{"features":[]}')) { throw '找不到功能入口目录' }
$html = $html.Replace('/*PLAYER_INDEX*/{"features":[]}', $launchIndex.Replace('<','\u003c'))
$html = $html.Replace('</head>', ('<style id="map-workbench-style">' + [System.IO.File]::ReadAllText($mapStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="dismantle-style">' + [System.IO.File]::ReadAllText($dismantleStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="object-manager-style">' + [System.IO.File]::ReadAllText($objectStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="game-controls-style">' + [System.IO.File]::ReadAllText($gameStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="structure-cleanup-style">' + [System.IO.File]::ReadAllText($structureCleanupStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="structure-placer-style">' + [System.IO.File]::ReadAllText($structurePlacerStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="structure-gates-style">' + [System.IO.File]::ReadAllText($structureGatesStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="weather-style">' + [System.IO.File]::ReadAllText($weatherStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="creature-forge-style">' + [System.IO.File]::ReadAllText($forgeStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="director-map-style">' + [System.IO.File]::ReadAllText($directorStyle, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="player-ui-style">' + [System.IO.File]::ReadAllText($playerStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$html = $html.Replace('</head>', ('<style id="bag-warehouse-style">' + [System.IO.File]::ReadAllText($bagStyles, [System.Text.Encoding]::UTF8) + '</style></head>'))
$shell = [System.IO.File]::ReadAllText($patch, [System.Text.Encoding]::UTF8)
$live = (@($copyDigest, $mapTemplate, $mapCopy, $objectArea, $candidateLayers, $roomIntersection, $saveStructures, $inventoryCopy, $roomDelta, $roomSurvey, $review, $residentPlan, $savedResidents, $savedArrivals, $savedHealth, $savedDrops, $savedChronicle, $savedInhabitants, $savedTraining, $worldFields, $questLog, $questComparison, $objectArchive, $followUp, $generation, $recipeCopy, $shopCopy, $magicCopy, $rateCopy, $waveCopy, $xmlBundle, $roomBoundary, $slotPlacement, $slotSession, $projectSlot, $saveBasics, $saveComparison, $saveProject, $pandoraSaves, $sceneReview, $objectTrial, $petPlacement, $playRecord, $personalSkills, $mapPalette, $mapSelection, $mapViewport, $mapObjects, $mapFront, $mapArea, $objectBatch, $bagWarehouse, $sphinx, $creaturePicker, $objectManager, $itemIcons, $connectionPanel, $updateCenter, $techBoard, $outfits, $disassemblyList, $dismantle, $directorGuide, $directorMap, $weatherPage, $forgePage, $structureCleanup, $structurePlacer, $structureGates, $liveData) | ForEach-Object {
    [System.IO.File]::ReadAllText($_, [System.Text.Encoding]::UTF8)
}) -join "`n"

if ($html -match '<!-- APP-SHELL-PATCH -->') {
    # 重复构建时先剥掉上一次的补丁，保证幂等
    $html = [regex]::Replace($html, '(?s)<!-- APP-SHELL-PATCH -->.*?<!-- /APP-SHELL-PATCH -->', '')
}

$block = "<!-- APP-SHELL-PATCH -->`n<script>`n" + $live + "`n</script>`n" + $shell + "`n<!-- /APP-SHELL-PATCH -->"
$index = $html.LastIndexOf('</body>')
if ($index -lt 0) { $index = $html.Length }
$html = $html.Substring(0, $index) + $block + "`n" + $html.Substring($index)

# 错误捕获器必须放在最前面：设计稿的脚本如果渲染时就抛异常，
# 后面注入的处理器根本来不及安装，页面只会剩一个空壳。
$early = @'
<script>
window.__CTW_ERRORS = [];
window.showToolError = function (label, message, detail, command) {
  var bar=document.getElementById('shell-error');
  if(!bar){
    bar=document.createElement('aside');
    bar.id='shell-error';bar.setAttribute('role','alert');
    (document.querySelector('body > .app')||document.body||document.documentElement).appendChild(bar);
  }
  bar.dataset.command=command||'';
  bar.dataset.origin=location.search;
  var title=document.createElement('strong'),text=document.createElement('span');
  var close=document.createElement('button');
  title.textContent=label;
  text.textContent=message;
  close.type='button';close.textContent='×';close.setAttribute('aria-label','关闭错误提示');
  close.onclick=function(){bar.remove();};
  bar.replaceChildren(title,text,close);
  if(detail){
    var details=document.createElement('details'),summary=document.createElement('summary'),code=document.createElement('code');
    summary.textContent='查看详情';code.textContent=detail;
    details.append(summary,code);bar.appendChild(details);
  }
};
window.addEventListener('error', function (e) {
  window.__CTW_ERRORS.push(e.message + ' @' + e.lineno + ':' + e.colno);
  try {
    window.showToolError('界面加载出错','请重新进入此页面。若问题持续，请重新打开工具。',e.message+' · '+e.lineno+':'+e.colno);
  } catch (ignored) {}
});
</script>
'@
$bodyIndex = $html.IndexOf('<body')
if ($bodyIndex -ge 0) {
    $tagEnd = $html.IndexOf('>', $bodyIndex)
    if ($tagEnd -ge 0) {
        $html = $html.Substring(0, $tagEnd + 1) + "`n" + $early + $html.Substring($tagEnd + 1)
    }
}

# Refuse a mixed frontend and app version before packaging.
$meta = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'src-tauri\tauri.conf.json'), $utf8) | ConvertFrom-Json
$crate = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'src-tauri\Cargo.toml'), $utf8)
if ($crate -notmatch '(?m)^version\s*=\s*"([^"]+)"' -or $Matches[1] -ne $meta.version -or
    !$html.Contains("__CTW_LIVE_VERSION = '$($meta.version)'") -or
    !$html.Contains("<title>$($meta.productName)</title>") -or
    !$html.Contains("v$($meta.version)</small>")) {
    throw '前端与桌面工程的版本或产品名不一致，请同步后再构建。'
}

[System.IO.File]::WriteAllText((Join-Path $PSScriptRoot 'dist\index.html'), $html, $utf8)
Write-Host ("dist\index.html  {0:N0} chars" -f $html.Length)

Write-Host "`n== 2. 功能清单 -> 编译期内嵌 ==" -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path 'src-tauri\src\data' | Out-Null
Write-Host ("玩家功能入口   {0} 项" -f $entries.Count)

$translations = Join-Path $PSScriptRoot '..\item_translations.txt'
if (Test-Path $translations) {
    Copy-Item $translations 'src-tauri\src\data\item_translations.txt' -Force
    Write-Host ("item_translations.txt   {0:N0} B" -f (Get-Item 'src-tauri\src\data\item_translations.txt').Length)
} else {
    Write-Host "缺少 item_translations.txt，物品将只显示英文 ID" -ForegroundColor Yellow
}

if ($FrontendOnly) { exit 0 }

Write-Host "`n== 3. 构建 Windows x64 桌面版 ==" -ForegroundColor Cyan
Set-Location -LiteralPath (Join-Path $PSScriptRoot 'src-tauri')
$target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $PWD.Path 'target' }
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    # Keep developer account names and absolute source paths out of file!() and panic messages.
    $unit = [char]31
    $flags = @()
    if ($oldFlags) { $flags += $oldFlags.Split($unit) }
    elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS -split '\s+' }
    $project = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
    foreach ($folder in @($HOME, $project)) {
        if (!$folder) { continue }
        $alias = if ($folder -eq $project) { 'ctw' } else { 'build-user' }
        $flags += "--remap-path-prefix=$folder=$alias"
        $flags += "--remap-path-prefix=$($folder.Replace('\','/'))=$alias"
    }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join $unit
    & cargo build --locked --release --features custom-protocol --bin ctw-app
    if ($LASTEXITCODE -ne 0) { throw "Rust 构建失败，未生成新版程序" }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
$exe = Join-Path $target 'release\ctw-app.exe'
$item = Get-Item -LiteralPath $exe
if ($item.VersionInfo.ProductName -ne $meta.productName -or $item.VersionInfo.ProductVersion -ne $meta.version) {
    throw "程序名称或版本与当前源码不符，已停止发布检查"
}
$binaryText = [System.Text.Encoding]::UTF8.GetString([System.IO.File]::ReadAllBytes($exe))
foreach ($folder in @($HOME, $project)) {
    if ($folder -and ($binaryText.Contains($folder) -or $binaryText.Contains($folder.Replace('\','/')))) {
        throw "发行程序中含本机构建目录，请检查 Tauri 发行配置"
    }
}
Write-Host ("产物  {0}" -f $item.FullName) -ForegroundColor Green
Write-Host ("体积  {0:N1} MB" -f ($item.Length / 1MB))
Write-Host ("SHA-256  {0}" -f (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash)

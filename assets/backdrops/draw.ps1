# Draws the background pictures and their thumbnails. Everything is made here
# from code, with the same random numbers each time; no pictures are read.
#   powershell -File draw.ps1 -Out folder [-Only sakura] [-Width 960] [-Passes 8]
# A smaller width or fewer passes give a quick look; leave both out for the real ones.
param([Parameter(Mandatory)][string]$Out, [string]$Only = '', [int]$Width = 1920, [int]$Passes = 0)
$ErrorActionPreference = 'Stop'
[System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = 'BelowNormal'
$options = New-Object System.CodeDom.Compiler.CompilerParameters
$options.CompilerOptions = '/optimize+'
$options.GenerateInMemory = $true
foreach ($name in 'System.dll', 'System.Core.dll', 'System.Drawing.dll', 'System.Numerics.dll') { [void]$options.ReferencedAssemblies.Add($name) }
Add-Type -Path (Get-ChildItem (Join-Path $PSScriptRoot 'draw\*.cs')).FullName -CompilerParameters $options
New-Item -ItemType Directory -Force $Out | Out-Null
$scenes = [ordered]@{ sakura = [Sakura]; sakura_dusk = [SakuraDusk]; palm_beach = [PalmBeach]; ocean_sunset = [OceanSunset]; snowy_mountains = [SnowyMountains]; starry_night = [NightLake+Starry]; aurora = [NightLake+Aurora]; fireflies = [Meadow]; sunset_sky = [Clouds+Evening]; above_clouds = [Clouds+Moonlit]; misty_pines = [MistyPines]; rainy_city = [RainyCity]; }
foreach ($name in $scenes.Keys) {
  if ($Only -and $name -ne $Only) { continue }
  [Kit]::W = $Width; [Kit]::H = [int]($Width * 9 / 16); [Kit]::Passes = $(if ($Passes) { $Passes } else { 24 })
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $scenes[$name]::Draw((Resolve-Path $Out).Path)
  '  {0:0} s' -f $clock.Elapsed.TotalSeconds
}

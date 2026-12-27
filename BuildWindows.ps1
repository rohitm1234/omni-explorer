param([switch]$Setup)
$ErrorActionPreference="Stop"
$version="0.9.4"
$compiler="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$opts=@("/nologo","/target:winexe","/platform:x64","/optimize+","/reference:System.IO.Compression.dll","/reference:System.IO.Compression.FileSystem.dll")
$ico=Get-ChildItem ../../work/target/release/build/omni-explorer/*/out/omni.ico -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if($ico){$opts+="/win32icon:$($ico.FullName)"}
if($Setup){
 $setupPath="../../outputs/Omni-Explorer-$version-Setup.exe"
 $opts+=@("/define:SETUP","/resource:../../outputs/Omni-Explorer-$version-Preview-Windows-x64.zip,payload","/out:$setupPath")
}else{$opts+="/out:OmniTools.exe"}
& $compiler @opts Windows.cs Release.cs
if($LASTEXITCODE){throw "Windows build failed"}

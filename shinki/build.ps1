param(
 [ValidateSet('check','test','build','web','web-check')][string]$Action='check',
 [int]$Attempts=1
)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$env:CARGO_PROFILE_DEV_DEBUG='0'
$kit=(Resolve-Path ./corekit).Path
if ((git -C $kit rev-parse HEAD) -ne '0799e98441e2d7ae71405dd9f212df2a72a4225e'){throw 'Check CoreKit revision'}
$path=Join-Path (Split-Path $PSScriptRoot) 'shinki-new-build.lock'
$lock=$null
for($i=0; $i -lt $Attempts; $i++){
 try{$lock=[IO.File]::Open($path,'OpenOrCreate','ReadWrite','None'); break}
 catch [IO.IOException]{ if($i+1 -lt $Attempts){Start-Sleep -Seconds 4} }
}
if(!$lock){throw 'lock busy'}
try {
 $argsList=@('--locked','--offline','-j2')
 $out="out/vnrevival"
 $target='wasm32-unknown-emscripten'
 if ($Action -eq 'web-check') {
   cargo check @argsList --target $target
 } elseif ($Action -eq 'web'){
   if ($env:EMSDK) { $em=Join-Path $env:EMSDK 'upstream/emscripten' }
   elseif (Get-Command em++ -ErrorAction SilentlyContinue) { $em=Split-Path (Get-Command em++).Source }
   else { $em=Join-Path (Split-Path (Split-Path (Get-Command scoop).Source)) 'apps/emscripten/current/upstream/emscripten' }
   $env:PATH="$em;$em/../bin;$env:PATH"
   $env:EM_LLVM_ROOT=(Resolve-Path "$em/../bin").Path
   $env:EM_BINARYEN_ROOT=(Resolve-Path "$em/..").Path
   $env:EM_CACHE=Join-Path $PSScriptRoot 'target/emcache'
   $env:EMCC_USE_NINJA='1'
   $env:EMCC_CORES='2'
   $env:BINARYEN_CORES='2'
   $bridge="$kit/Source/SDK/shinki-emu-browser"
   $headers="$kit/Source/FamilyApi/shinki-emu-abi/include"
   cargo rustc @argsList --target $target --lib --crate-type staticlib
   if($LASTEXITCODE){throw 'Web compile failed'}
   New-Item -Type Directory -Force "$out/web" | Out-Null
   em++ -O1 -fwasm-exceptions -sSTACK_SIZE=4194304 -std=c++17 "-I$headers" "$bridge/session.cpp" "target/$target/debug/libshinki_emu_vnrevival.a" --no-entry -sMODULARIZE -sEXPORT_NAME=createCore -sENVIRONMENT=worker -sALLOW_MEMORY_GROWTH -sFORCE_FILESYSTEM '-sEXPORTED_FUNCTIONS=_malloc,_free,_shinki_emu_query' '-sEXPORTED_RUNTIME_METHODS=UTF8ToString,HEAPU8,FS' -o "$out/web/core.js"
   if($LASTEXITCODE){throw 'Web link failed'}
   Get-Content "$out/web/core.js","$bridge/bindings.js","$bridge/portable.js" | Set-Content "$out/web/module.mjs" -Encoding utf8NoBOM
   node --check "$out/web/module.mjs"
 } else {
   cargo $Action @argsList
   if($LASTEXITCODE){throw 'native cargo failed'}
   if($Action -eq 'test'){cargo test @argsList --features cooperative}
   if($Action -eq 'build'){
     New-Item -Type Directory -Force "$out/windows-x86_64" | Out-Null
     Copy-Item target/debug/shinki_emu_vnrevival.dll "$out/windows-x86_64/core.dll"
     python verify.py "$out/windows-x86_64/core.dll"
   }
 }
 if($LASTEXITCODE){throw 'verification failed'}
}finally{$lock.Dispose()}
